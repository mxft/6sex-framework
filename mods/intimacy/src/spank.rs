//! Private dance gesture. The script thread binds live actors, the animation workers exchange
//! only pose samples, and the input thread never queries the game for bones.
use crate::arm_ik::{self, Arm};
use crate::impact_audio;
use crate::math::{Quat, Vec3};
use crate::pose::{Basis, Bone, Pose};
use crate::rva::{entity_handle, entity_skeleton, is_ped_live, local_player_ped};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

const MAX_AGE: u64 = 160;
#[path = "spank_capture.rs"]
pub(crate) mod capture;
#[cfg(test)]
#[path = "spank_lab.rs"]
mod lab;
#[path = "spank_motion.rs"]
mod motion;
#[path = "spank_ripple.rs"]
mod ripple;
use crate::spank_body::{BodyPose, BodyRig};
use crate::spank_detail::DetailRig;
use motion::{END, IMPACT, RELEASE};
const UP: Vec3 = Vec3::new(0., 0., 1.);

#[derive(Clone, Copy, PartialEq, Default)]
struct Actor {
    ped: usize,
    handle: u32,
}
impl Actor {
    fn get(ped: usize) -> Option<Self> {
        if !is_ped_live(ped) {
            return None;
        }
        Some(Self {
            ped,
            handle: entity_handle(ped)?,
        })
    }
}

#[derive(Clone, Copy)]
struct Rig {
    player: usize,
    dancer: usize,
    body: BodyRig,
    detail: DetailRig,
    hand: crate::hand_mask::HandRig,
    arm: [Bone; 4],
    legs: [Bone; 4],
    hips: [Bone; 3],
    cheek: Option<Bone>,
    ripple: ripple::Rig,
}

impl Rig {
    fn resolve(player: usize, dancer: usize) -> Option<Self> {
        let p = |name| Bone::resolve(player, name);
        let d = |name| Bone::resolve(dancer, name);
        Some(Self {
            player,
            dancer,
            body: BodyRig::resolve(player),
            detail: DetailRig::resolve(player),
            hand: crate::hand_mask::HandRig::resolve(player),
            arm: [
                p("SKEL_R_Clavicle")?,
                p("SKEL_R_UpperArm")?,
                p("SKEL_R_Forearm")?,
                p("SKEL_R_Hand")?,
            ],
            legs: [
                p("SKEL_L_Thigh")?,
                p("SKEL_R_Thigh")?,
                p("SKEL_L_Calf")?,
                p("SKEL_R_Calf")?,
            ],
            hips: [d("SKEL_L_Thigh")?, d("SKEL_R_Thigh")?, d("SKEL_Spine3")?],
            ripple: ripple::Rig::resolve(dancer),
            cheek: d("BM_R_Butt").or_else(|| d("MH_R_Butt")),
        })
    }
}

#[derive(Clone, Copy)]
struct Bound {
    at: u64,
    rig: Rig,
    player: Basis,
    dancer: Basis,
}

#[derive(Clone, Copy)]
struct Dancer {
    at: u64,
    left: Vec3,
    right: Vec3,
    chest: Vec3,
    cheek: Option<Vec3>,
}

#[derive(Clone, Copy, Debug)]
struct Contact {
    #[cfg(test)]
    turn: Quat,
    wrist: Vec3,
    normal: Vec3,
    fingers: Vec3,
    lateral: Vec3,
}

#[derive(Default)]
struct Gesture {
    since: Option<u64>,
    last_seen: Option<u64>,
    start: Option<u64>,
    last_contact: Option<Contact>,
    cancelled: Option<u64>,
    last_phase: u64,
    delay: u64,
    arc: f32,
    cooldown: u64,
    best_error: Option<f32>,
    impact: Impact,
    pulse: Option<ripple::Pulse>,
    ripple_frames: u32,
    ripple_bones: u8,
}

#[derive(Default, Debug, PartialEq, Eq)]
enum Impact {
    #[default]
    Waiting,
    Pending(u64),
    Sent,
}

impl Impact {
    fn contact(&mut self, now: u64, phase: u64, error: f32, cancelled: bool) -> bool {
        if *self == Self::Waiting
            && !cancelled
            && (IMPACT..=RELEASE).contains(&phase)
            && error <= 0.045
        {
            *self = Self::Pending(now);
            return true;
        }
        false
    }

    fn take(&mut self, now: u64) -> bool {
        let Self::Pending(at) = *self else {
            return false;
        };
        *self = Self::Sent;
        now.saturating_sub(at) <= MAX_AGE
    }
}

impl Gesture {
    fn visible(&self, now: u64) -> bool {
        self.start.is_none()
            && now >= self.cooldown
            && self.since.is_some_and(|s| now.saturating_sub(s) >= 110)
            && self
                .last_seen
                .is_some_and(|s| now.saturating_sub(s) <= MAX_AGE)
    }

    fn elapsed(&self, now: u64) -> Option<u64> {
        Some(now.saturating_sub(self.start?).saturating_sub(self.delay))
    }

    fn recovering(&self, now: u64) -> bool {
        self.elapsed(now)
            .is_some_and(|t| t > RELEASE && self.impact != Impact::Waiting)
    }

    fn track_pose(
        &mut self,
        now: u64,
        sample_at: Option<u64>,
        target: Option<Contact>,
    ) -> Option<(Contact, u64, f32)> {
        if self.impact == Impact::Waiting
            && self.cancelled.is_none()
            && let Some(t) = self.elapsed(now)
            && t >= IMPACT
        {
            // A hitch can skip the entire hold. Wait for the other actor's new pose
            // before spending one normal contact interval on the reacquired target.
            if t > IMPACT + MAX_AGE || (self.delay != 0 && t > RELEASE) {
                self.cancelled = Some(now);
            } else if target.is_some()
                && sample_at.is_some_and(|at| {
                    now.saturating_sub(at) > RELEASE - IMPACT
                        && self.elapsed(at).is_some_and(|age| age < IMPACT)
                })
            {
                return Some((self.last_contact?, self.last_phase, 1.));
            } else if t > RELEASE && target.is_some() {
                self.delay = t - IMPACT;
                self.cooldown += self.delay;
            }
        }
        self.observe(now, target);
        self.motion(now)
    }

    fn observe(&mut self, now: u64, contact: Option<Contact>) {
        // Recoil from the last contact, even if the target turns away during recovery.
        let recovering = self.recovering(now);
        if contact.is_some() {
            if self
                .last_seen
                .is_none_or(|t| now.saturating_sub(t) > MAX_AGE)
            {
                self.since = Some(now);
            }
            self.last_seen = Some(now);
            if self.cancelled.is_none() && !recovering {
                self.last_contact = contact;
            }
        } else {
            self.since = None;
            self.last_seen = None;
            if self.start.is_some() && self.impact == Impact::Waiting {
                self.cancelled.get_or_insert(now);
            }
        }
    }

    fn applied(&mut self, now: u64, phase: u64, error: f32) -> bool {
        self.last_phase = phase;
        if self.last_seen != Some(now)
            || self.cancelled.is_some()
            || !(IMPACT..=RELEASE).contains(&phase)
        {
            return false;
        }
        self.best_error = Some(self.best_error.unwrap_or(f32::INFINITY).min(error));
        self.impact.contact(now, phase, error, false)
    }

    fn advance(&mut self, now: u64, pressed: bool) -> bool {
        if self.elapsed(now).is_some_and(|t| t >= END) {
            self.start = None;
            self.cancelled = None;
        }
        let visible = self.visible(now);
        if pressed && visible {
            self.start = Some(now);
            self.delay = 0;
            self.last_phase = 0;
            // A golden-ratio step spreads successive strokes across the available arc.
            self.arc = (self.arc + 5f32.sqrt()).rem_euclid(2.) - 1.;
            self.best_error = None;
            self.impact = Impact::Waiting;
            // The previous pulse may still be settling during the next windup.
            self.ripple_frames = 0;
            self.ripple_bones = 0;
            self.cooldown = now + END + 180;
            return false;
        }
        visible
    }

    fn motion(&self, now: u64) -> Option<(Contact, u64, f32)> {
        let elapsed = self.elapsed(now)?;
        if elapsed >= END {
            return None;
        }
        let (phase, fade) = if let Some(c) = self.cancelled {
            (
                self.last_phase,
                1. - ease(now.saturating_sub(c) as f32 / 160.),
            )
        } else {
            (elapsed, 1.)
        };
        (fade > 0.).then_some((self.last_contact?, phase, fade))
    }
}

#[derive(Default)]
struct Session {
    actors: [Actor; 2],
    metrics: Option<[f32; 6]>,
    recording: capture::Recording,
    applied: u32,
    cancel_metrics: Option<[f32; 6]>,
    last_tick: u64,
    bound: Option<Bound>,
    sample: Option<Dancer>,
    gesture: Gesture,
    xinput_slot: Option<u32>,
    print: Option<(u64, crate::hand_mask::Strike)>,
    audio: Option<impact_audio::Channel>,
    logged_at: u64,
    shown: bool,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static PLAYER: AtomicUsize = AtomicUsize::new(0);
static DANCER: AtomicUsize = AtomicUsize::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);

pub(crate) fn pending() -> bool {
    PENDING.load(Ordering::Acquire)
}
pub(crate) fn marks_enabled() -> bool {
    crate::is_enabled() && crate::strip_club::patron_enabled() && crate::spank_enabled() && crate::spank_marks_enabled()
}
pub(crate) fn tracks(skel: usize) -> bool {
    skel != 0 && (skel == PLAYER.load(Ordering::Acquire) || skel == DANCER.load(Ordering::Acquire))
}

pub(crate) struct Press {
    pub xinput_slot: Option<u32>,
}

pub(crate) fn tick(now: u64, pair: Option<(usize, usize)>, press: Option<Press>) -> bool {
    if pair.is_none() && !pending() {
        return false;
    }
    let actors = pair
        .filter(|_| crate::spank_enabled())
        .and_then(|(p, d)| Some([Actor::get(p)?, Actor::get(d)?]));
    let Ok(mut guard) = SESSION.lock() else {
        return false;
    };
    if actors.is_none()
        || guard
            .as_ref()
            .is_none_or(|s| Some(s.actors) != actors || now.saturating_sub(s.last_tick) > 300)
    {
        PLAYER.store(0, Ordering::Release);
        DANCER.store(0, Ordering::Release);
        *guard = actors.map(|actors| Session {
            actors,
            logged_at: now.saturating_sub(4500),
            ..Session::default()
        });
        PENDING.store(actors.is_some(), Ordering::Release);
    }
    let Some(s) = guard.as_mut() else {
        return false;
    };
    s.last_tick = now;
    let prev = s.gesture.start;
    let cancelled = s.gesture.cancelled;
    let visible = s.gesture.advance(now, press.is_some());
    let changed = s.shown != visible || s.gesture.start != prev;
    if prev.is_none() && s.gesture.start.is_some() {
        s.xinput_slot = press.and_then(|p| p.xinput_slot);
        s.recording.begin();
        s.applied = 0;
        s.cancel_metrics = None;
    }
    s.shown = visible;
    if changed || now.saturating_sub(s.logged_at) > 5000 {
        s.logged_at = now;
        let prepare = (visible || s.gesture.start.is_some())
            && s.audio.as_ref().is_none_or(|a| !a.is_alive());
        let bound = s.bound.is_some();
        let dancer = s.sample.map(|d| now.saturating_sub(d.at));
        let ready = s.gesture.since;
        let start = s.gesture.start;

        let error = s.gesture.best_error;
        let geometry = s.metrics;
        let cancel_pose = s.cancel_metrics;
        let applied = s.applied;
        let ripple_frames = s.gesture.ripple_frames;
        let ripple_bones = s.gesture.ripple_bones;
        let speed = s
            .gesture
            .pulse
            .filter(|_| s.gesture.impact != Impact::Waiting)
            .map(ripple::Pulse::speed);
        let completed = if prev.is_some() && start.is_none() {
            Some(std::mem::take(&mut s.recording))
        } else {
            None
        };
        drop(guard);
        if prepare {
            let tx = impact_audio::prepare(impact_audio::Mode::Dance);
            if let Ok(mut guard) = SESSION.lock()
                && let Some(s) = guard.as_mut().filter(|s| Some(s.actors) == actors)
            {
                s.audio = tx;
            }
        }
        if let Some(recording) = completed {
            recording.save();
        }
        tracing::info!(
            "intimacy[spank] bound={bound} dancer_age_ms={dancer:?} reachable_since={ready:?} prompt={visible} start={start:?} cancelled={cancelled:?} impact_wrist_error_m={error:?} applied={applied} ripple_frames={ripple_frames} ripple_bones={ripple_bones:#05b} incoming_mps={speed:.2?} [knees_forward,hips_forward,alignment,shoulder_to_hip,reach,shoulder_to_marker]={geometry:.3?} cancelled_pose={cancel_pose:.3?}"
        );
    }
    visible
}

pub(crate) fn dancer_target(now: u64) -> Option<(usize, u32)> {
    let guard = SESSION.lock().ok()?;
    let s = guard.as_ref()?;
    let dancer = s.actors[1];
    let reachable = s
        .gesture
        .last_seen
        .is_some_and(|at| now.saturating_sub(at) <= MAX_AGE);
    (marks_enabled()
        && (reachable || s.gesture.start.is_some())
        && s.bound.is_some()
        && now.saturating_sub(s.last_tick) <= 300)
        .then_some((dancer.ped, dancer.handle))
}

// Never call into RAGE while holding SESSION. The native lock is already owned by the script pump.
pub(crate) fn bind_actors(now: u64) {
    let Some((actors, old)) = SESSION.lock().ok().and_then(|g| {
        let s = g.as_ref()?;
        Some((s.actors, s.bound))
    }) else {
        return;
    };
    let [p, d] = actors;
    let resolved = (|| {
        if local_player_ped() != Some(p.ped)
            || Actor::get(p.ped) != Some(p)
            || Actor::get(d.ped) != Some(d)
        {
            return None;
        }
        let player = entity_skeleton(p.ped)?;
        let dancer = entity_skeleton(d.ped)?;
        if player == dancer {
            return None;
        }
        let rig = old
            .map(|b| b.rig)
            .filter(|r| r.player == player && r.dancer == dancer)
            .or_else(|| Rig::resolve(player, dancer))?;
        Some(Bound {
            at: now,
            rig,
            player: Basis::read(p.ped)?,
            dancer: Basis::read(d.ped)?,
        })
    })();
    let Ok(mut guard) = SESSION.lock() else {
        return;
    };
    let Some(s) = guard.as_mut().filter(|s| s.actors == actors) else {
        return;
    };
    let bound = resolved.filter(|_| now.saturating_sub(s.last_tick) <= 300);
    let ids = |b: Bound| (b.rig.player, b.rig.dancer);
    if s.bound.map(ids) != bound.map(ids) {
        s.sample = None;
        s.metrics = None;
        s.gesture = Gesture::default();
        s.print = None;
        let (p, d) = bound.map(ids).unwrap_or_default();
        PLAYER.store(p, Ordering::Release);
        DANCER.store(d, Ordering::Release);
    }
    s.bound = bound;
}

fn rumble(slot: Option<u32>, gain: f32) {
    let level = crate::RUMBLE_CHOICE.load(Ordering::Acquire);
    let intensity = crate::compute_rumble_intensity(level, 220. * gain) as u8;
    if intensity == 0 {
        return;
    }
    let duration = std::time::Duration::from_millis(110);
    if slot.is_some_and(|id| crate::gamepad::impact_rumble(id, intensity, duration)) {
        return;
    }
    let native = crate::trigger_pad_rumble_fallback(85, 140. * gain);
    tracing::info!("intimacy[spank] rumble native slot={slot:?} intensity={native}");
}

// Script thread only, after both the native lock and the pose lock have been released.
pub(crate) fn pump_touch() {
    let now = crate::now_ms();
    let pair = SESSION.lock().ok().and_then(|mut guard| {
        let s = guard.as_mut()?;
        s.bound?;
        let hit = s.gesture.impact.take(now);
        if !hit && !crate::audio::touch_active() {
            return None;
        }
        Some((s.actors, hit, s.audio.clone(), s.gesture.pulse, s.xinput_slot))
    });
    let target = pair
        .as_ref()
        .and_then(|&([player, dancer], hit, _, pulse, slot)| {
            if !crate::spank_enabled()
                || Actor::get(player.ped) != Some(player)
                || Actor::get(dancer.ped) != Some(dancer)
            {
                return None;
            }
            if hit {
                let gain = pulse.map_or(1., ripple::Pulse::strength);
                crate::haptics::trigger_accent_pulse(0.65 * gain);
                rumble(slot, gain);
            }
            Some(((dancer.ped, dancer.handle), hit))
        });
    crate::audio::update_touch(now, target, |choice| {
        pair.and_then(|(_, _, audio, _, _)| audio)
            .and_then(|audio| match choice {
                Some((voice, wave)) => audio.touch(now, voice, wave),
                None => audio.unresolved(now),
            })
    });
}

fn ease(v: f32) -> f32 {
    let t = v.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn unit(v: Vec3) -> Option<Vec3> {
    (v.len_sq().is_finite() && v.len_sq() > 1e-6).then(|| v.normalize())
}

#[derive(Clone, Copy)]
struct Seat {
    left: Vec3,
    right: Vec3,
    knees: Vec3,
    up: Vec3,
}

#[cfg(test)]
fn contact(seat: Seat, d: Dancer, arm: Arm, palm: Option<Vec3>, tracking: bool) -> Option<Contact> {
    plan_contact(seat, d, arm, arm.shoulder, palm, tracking)
}

fn reachable_center(shoulder: Vec3, marker: Vec3, near: Vec3, radius: f32) -> Vec3 {
    let a = shoulder.dist(marker);
    let b = shoulder.dist(near);
    if a <= radius || b >= a {
        return marker;
    }
    // Distance along a segment is convex, so interpolating the endpoint
    // distances gives a conservative bound without iterating in the pose hook.
    marker.lerp(near, ((a - radius) / (a - b)).min(1.))
}

fn plan_contact(
    seat: Seat,
    d: Dancer,
    arm: Arm,
    pivot: Vec3,
    palm: Option<Vec3>,
    tracking: bool,
) -> Option<Contact> {
    let center = seat.left.lerp(seat.right, 0.5);
    let knees = seat.knees.sub(center);
    let flat = |v: Vec3| v.sub(seat.up.scale(v.dot(seat.up)));
    let forward = unit(flat(knees))?;
    let lateral = forward.cross(seat.up);
    // A seated player has both knees ahead of the pelvis. This also excludes standing nearby.
    if flat(knees).len_sq() < 0.20 * 0.20
        || knees.dot(seat.up).abs() > 0.26
        || lateral.dot(unit(seat.right.sub(seat.left))?) < 0.55
    {
        return None;
    }
    let hips = d.left.lerp(d.right, 0.5);
    let toward = hips.sub(center);
    let side = unit(d.right.sub(d.left))?;
    let torso = unit(d.chest.sub(hips))?;
    if side.dot(lateral) < 0.66
        || toward.dot(forward) < 0.075
        || toward.dot(lateral).abs() > 0.40
        || torso.dot(forward) < -0.32
        || toward.dot(seat.up) < -0.09
    {
        return None;
    }
    // Hip separation remains meaningful when the torso folds past horizontal.
    let rear = unit(side.cross(seat.up))?;
    let normal = unit(
        rear.scale(0.58)
            .add(side.cross(torso).scale(0.68))
            .add(seat.up.scale(0.32))
            .add(lateral.scale(0.45)),
    )?;
    let near = d.right.add(rear.scale(0.10));
    let marker = d.cheek.filter(|c| c.dist(d.right) < 0.23).unwrap_or(near);
    let across = forward.scale(0.72).sub(lateral.scale(0.70));
    let fingers = unit(across.sub(normal.scale(across.dot(normal))))?;
    let palm_length = palm
        .map(|p| arm.wrist.dist(p))
        .filter(|l| (0.035..=0.105).contains(l))
        .unwrap_or(0.065);
    let reach = arm.shoulder.dist(arm.elbow) + arm.elbow.dist(arm.wrist);
    if !(0.35..0.92).contains(&reach) {
        return None;
    }

    // Rotate the whole contact frame toward the shoulder on the estimated surface.
    // The wrist traces a sphere about the same center, so the two reach spheres
    // give the maximum angle without stretching the elbow or sliding the palm off.
    let offset = normal.scale(0.078 + 0.018).sub(fingers.scale(palm_length));
    let r = offset.len_sq().sqrt();
    let limit = reach * 0.975;
    let clavicle_turn = arm.shoulder_turn(pivot, marker, limit + r * 0.85, 24f32.to_radians());
    let moved = arm.pivoted(pivot, clavicle_turn);
    // A cloth/secondary-motion marker can swing beyond the arm even when the
    // near side of the hip is still within reach. Shift along that span only.
    let center = reachable_center(moved.shoulder, marker, near, limit + r);
    let shoulder = moved.shoulder.sub(center);
    let d = shoulder.len_sq().sqrt();
    if d < 0.10 || d - r > reach + if tracking { 0.025 } else { 0.005 } {
        return None;
    }
    let allowed = ((d * d + r * r - limit * limit) / (2. * d * r))
        .clamp(-1., 1.)
        .acos();
    let toward = shoulder.normalize();
    let angle = offset.normalize().dot(toward).clamp(-1., 1.).acos();
    let turn = if angle > allowed {
        Quat::from_axis_angle(unit(offset.cross(toward))?, angle - allowed)
    } else {
        Quat::IDENTITY
    };
    let wrist = center.add(turn.rotate_vec(offset));
    if moved.shoulder.dist(wrist) < 0.17 {
        return None;
    }
    Some(Contact {
        #[cfg(test)]
        turn: clavicle_turn,
        wrist,
        normal: turn.rotate_vec(normal),
        fingers: turn.rotate_vec(fingers),
        lateral,
    })
}

#[derive(Clone, Copy)]
struct Stroke {
    arm: Arm,
    pivot: Vec3,
    hand: Quat,
    knuckles: Option<(Vec3, Vec3)>,
    seat: Seat,
    contact: Contact,
    t: u64,
    fade: f32,
    arc: f32,
}

struct Solved {
    moved: Arm,
    ik: arm_ik::Solution,
    wrist_local: Quat,
}

impl Stroke {
    fn solve(self, body: BodyPose) -> Option<Solved> {
        let Self {
            arm,
            pivot,
            hand,
            knuckles,
            seat,
            contact: c,
            t,
            fade,
            arc,
        } = self;
        let a = body.arm(arm);
        let pivot = body.point(pivot);
        let reach = a.shoulder.dist(a.elbow) + a.elbow.dist(a.wrist);
        // Re-evaluate the residual reach once the spine has carried the shoulder forward.
        let protract = a.shoulder_turn(pivot, c.wrist, reach * 0.94, 24f32.to_radians());
        let (elevation, extension) = motion::clavicle(t);
        let shrug = Quat::from_axis_angle(c.lateral.cross(seat.up), elevation * fade);
        let turn = Quat::IDENTITY
            .slerp(protract, extension * fade)
            .mul(shrug)
            .normalize();
        let moved = a.pivoted(pivot, turn);
        let m = motion::sample_arc(t, moved, c.wrist, c.normal, c.lateral, seat.up, arc);
        let ik = arm_ik::solve(moved, m.goal, m.bend, m.weight * fade)?;
        let lag = Quat::from_axis_angle(c.fingers.cross(c.normal).normalize(), m.lag);
        let target = Contact {
            normal: lag.rotate_vec(c.normal),
            fingers: lag.rotate_vec(c.fingers),
            ..c
        };
        let wrist_local = hand_rotation(
            arm,
            hand,
            knuckles,
            ik.fore_obj,
            target,
            m.hand_weight * fade,
        );
        Some(Solved {
            moved,
            ik,
            wrist_local,
        })
    }
}

fn hand_rotation(
    arm: Arm,
    hand: Quat,
    knuckles: Option<(Vec3, Vec3)>,
    fore: Quat,
    target: Contact,
    weight: f32,
) -> Quat {
    let native = arm.fore_obj.conj().mul(hand);
    let Some((index, pinky)) = knuckles else {
        return native;
    };
    let across = index.sub(pinky);
    let along = index.lerp(pinky, 0.5).sub(arm.wrist);
    let (Some(across), Some(along)) = (unit(across), unit(along)) else {
        return native;
    };
    // Test angular separation. The live metacarpal cross product is under 0.001 m².
    let Some(palm) = unit(across.cross(along)) else {
        return native;
    };
    let aim = arm_ik::swing(along, target.fingers, palm);
    let adjusted = aim.rotate_vec(palm);
    let desired = target.normal.scale(-1.);
    let roll = target
        .fingers
        .dot(adjusted.cross(desired))
        .atan2(adjusted.dot(desired));
    let goal = Quat::from_axis_angle(target.fingers, roll)
        .mul(aim)
        .mul(hand);
    let local = fore.conj().mul(goal).normalize();
    native.slerp(local, weight).normalize()
}

fn dancer_pose(pose: &Pose, b: Bound, now: u64) -> Option<Dancer> {
    let [l, r, chest] = b.rig.hips;
    let world = |bone| pose.position(bone).map(|p| b.dancer.world(p));
    Some(Dancer {
        at: now,
        left: world(l)?,
        right: world(r)?,
        chest: world(chest)?,
        cheek: b.rig.cheek.and_then(world),
    })
}

/// Called only after the original fused update, with exclusive access to this pose.
pub(crate) unsafe fn on_pose(skel: usize, rebuild: impl FnOnce(i32)) -> Option<()> {
    if !crate::spank_enabled() {
        return None;
    }
    let now = crate::now_ms();
    let mut guard = SESSION.lock().ok()?;
    let s = guard.as_mut()?;
    let b = s.bound.filter(|b| {
        now.saturating_sub(b.at) <= MAX_AGE && now.saturating_sub(s.last_tick) <= MAX_AGE
    })?;
    if !s
        .actors
        .iter()
        .all(|actor| Actor::get(actor.ped) == Some(*actor))
    {
        return None;
    }
    let mut pose = unsafe { Pose::new(skel) }?;
    if skel == b.rig.dancer {
        s.sample = dancer_pose(&pose, b, now);
        let dancer = s.actors[1];
        let print = s
            .print
            .take()
            .filter(|(at, _)| marks_enabled() && now.saturating_sub(*at) <= MAX_AGE);
        let offsets = s
            .gesture
            .pulse
            .map(|p| p.offsets(now, &pose, b.rig.ripple))
            .unwrap_or([None; 3]);
        let changed = pose.with_offsets(offsets, |count| {
            if let Some(s) = guard
                .as_mut()
                .filter(|s| s.gesture.impact != Impact::Waiting)
            {
                s.gesture.ripple_frames += 1;
                for (i, o) in offsets.iter().enumerate() {
                    if o.is_some() {
                        s.gesture.ripple_bones |= 1 << i;
                    }
                }
            }
            drop(guard);
            rebuild(count);
        });
        if let Some((at, hit)) = print {
            crate::handprint::attach(dancer.ped, dancer.handle, skel, b.dancer.axes(), at, hit);
        }
        return changed;
    }
    if skel != b.rig.player {
        return None;
    }
    let [clav, upper, fore, hand] = b.rig.arm;
    let pivot = pose.position(clav)?;
    let arm = Arm {
        shoulder: pose.position(upper)?,
        elbow: pose.position(fore)?,
        wrist: pose.position(hand)?,
        clavicle_obj: pose.rotation(clav)?,
        upper_obj: pose.rotation(upper)?,
        fore_obj: pose.rotation(fore)?,
    };
    let hand_obj = pose.rotation(hand)?;
    let fingers = b.rig.hand.knuckles(&pose);
    let palm = fingers.map(|(i, p)| crate::hand_mask::palm_center(arm.wrist, i, p));
    let [l, r, lk, rk] = b.rig.legs;
    let up = b.player.direction(UP);
    let seat = Seat {
        left: pose.position(l)?,
        right: pose.position(r)?,
        knees: pose.position(lk)?.lerp(pose.position(rk)?, 0.5),
        up,
    };
    s.metrics = None;
    let target = s
        .sample
        .filter(|d| now.saturating_sub(d.at) <= MAX_AGE)
        .and_then(|d| {
            let obj = |v| b.player.object(v);
            let local = Dancer {
                at: d.at,
                left: obj(d.left),
                right: obj(d.right),
                chest: obj(d.chest),
                cheek: d.cheek.map(obj),
            };
            let center = seat.left.lerp(seat.right, 0.5);
            let knees = seat.knees.sub(center);
            let flat = knees.sub(seat.up.scale(knees.dot(seat.up)));
            let ahead = flat.normalize();
            s.metrics = Some([
                flat.len_sq().sqrt(),
                local.left.lerp(local.right, 0.5).sub(center).dot(ahead),
                local.right.sub(local.left).normalize().dot(ahead.cross(up)),
                arm.shoulder.dist(local.right),
                arm.shoulder.dist(arm.elbow) + arm.elbow.dist(arm.wrist),
                local
                    .cheek
                    .map_or(f32::NAN, |marker| arm.shoulder.dist(marker)),
            ]);
            plan_contact(
                seat,
                local,
                arm,
                pivot,
                palm,
                s.gesture
                    .last_seen
                    .is_some_and(|t| now.saturating_sub(t) <= MAX_AGE),
            )
        });
    let g = &mut s.gesture;
    if target.is_none() && g.start.is_some() && !g.recovering(now) && g.cancelled.is_none() {
        s.cancel_metrics = s.metrics;
    }
    let (c, t, fade) = g.track_pose(now, s.sample.map(|d| d.at), target)?;
    let stroke = Stroke {
        arm,
        pivot,
        hand: hand_obj,
        knuckles: fingers,
        seat,
        contact: c,
        t,
        fade,
        arc: g.arc,
    };
    let body = b.rig.body.pose(&pose, c.lateral, up, t, IMPACT, END, fade);
    let Solved {
        moved,
        ik: result,
        wrist_local: wrist,
    } = stroke.solve(body)?;
    let parent_inv = pose
        .local_rotation(clav)?
        .mul(body.rotation(arm.clavicle_obj).conj());
    let mut locals = [None; 21];
    locals[..4].copy_from_slice(&[
        Some((clav, parent_inv.mul(moved.clavicle_obj).normalize())),
        Some((upper, result.upper_local)),
        Some((fore, result.fore_local)),
        Some((hand, wrist)),
    ]);
    locals[4..9].copy_from_slice(&body.locals);
    let delta = |bone, goal| {
        pose.local_rotation(bone)
            .map(|q| q.conj().mul(goal).normalize())
    };
    let detail = b.rig.detail.locals(
        &pose,
        delta(upper, result.upper_local)?,
        delta(fore, result.fore_local)?,
        delta(hand, wrist)?,
    );
    locals[9..].copy_from_slice(&detail);
    let count = pose.apply(locals, 9)?;
    if let Some(start) = g.start {
        s.recording
            .push(now.saturating_sub(start), stroke, body.pivots);
    }
    s.applied += 1;
    let impact = g.applied(now, t, result.wrist.dist(c.wrist));
    let audio = if impact {
        g.pulse = ripple::Pulse::new(
            now,
            ripple::incoming(moved, c, up, stroke.arc),
            b.player,
            b.dancer,
        );
        let strength = g.pulse.map_or(1., ripple::Pulse::strength);
        s.print = marks_enabled()
            .then(|| {
                b.rig.hand.strike(
                    &pose,
                    b.player,
                    arm.wrist,
                    result.fore_obj.mul(wrist).mul(hand_obj.conj()).normalize(),
                    result.wrist,
                    c.normal,
                    c.fingers,
                    strength,
                )
            })
            .flatten()
            .map(|hit| (now, hit));
        s.audio.clone().map(|channel| (channel, strength))
    } else {
        None
    };
    let missing_hand = impact && marks_enabled() && s.print.is_none();
    drop(guard);
    if missing_hand {
        tracing::warn!("intimacy[handprint] no valid right hand pose at contact");
    }
    if let Some((tx, strength)) = audio {
        tx.impact(now, strength);
    }
    rebuild(count);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_metacarpal_offsets_still_rotate_the_palm_at_impact() {
        let right = Vec3::new(1., 0., 0.);
        let forward = Vec3::new(0., 1., 0.);
        let arm = Arm {
            shoulder: UP,
            elbow: UP.scale(0.5),
            wrist: UP.scale(0.),
            clavicle_obj: Quat::IDENTITY,
            upper_obj: Quat::IDENTITY,
            fore_obj: Quat::IDENTITY,
        };
        let c = Contact {
            normal: forward.scale(-1.),
            fingers: UP,
            lateral: right,
            wrist: arm.wrist,
            turn: Quat::IDENTITY,
        };
        let base = forward.scale(0.019);
        let edge = right.scale(0.0225);
        let q = hand_rotation(
            arm,
            Quat::IDENTITY,
            Some((base.add(edge), base.sub(edge))),
            Quat::IDENTITY,
            c,
            1.,
        );
        assert!(q.rotate_vec(forward).dot(c.fingers) > 0.999);
        assert!(q.rotate_vec(UP).dot(c.normal) < -0.999);
    }

    #[test]
    fn impact_requires_a_live_applied_contact_and_consumes_once() {
        let mut hit = Impact::default();
        assert!(!hit.contact(1000, IMPACT - 1, 0., false));
        assert!(!hit.contact(1001, IMPACT, 0., true));
        assert!(!hit.contact(1002, IMPACT, 0.2, false));
        assert!(!hit.contact(1003, motion::REBOUND, 0., false));
        assert!(!hit.take(1004));
        assert!(hit.contact(1005, IMPACT, 0.005, false));
        assert!(!hit.contact(1005, IMPACT, 0.005, false));
        assert!(hit.take(1021));
        assert!(!hit.take(1022));
        assert!(!hit.contact(1030, RELEASE, 0., false));
        let mut late = Impact::default();
        assert!(!late.contact(2000, RELEASE + 12, 0.01, false));
        assert!(late.contact(2000, RELEASE, 0.01, false));
        assert!(!late.take(2000 + MAX_AGE + 1));
    }

    #[test]
    fn one_impact_and_one_reaction_per_gesture_across_frame_rates() {
        let (s, d, a) = example();
        let c = contact(s, d, a, None, false);
        for fps in [15, 24, 30, 45, 60, 90, 120, 144] {
            let mut g = Gesture::default();
            g.observe(0, c);
            for start in [120, 1220] {
                g.observe(start, c);
                g.advance(start, true);
                let mut hits = 0;
                let mut reactions = 0;
                for frame in 1..=fps {
                    let now = start + frame * 1000 / fps;
                    g.observe(now, c);
                    g.advance(now, false);
                    if let Some((_, phase, _)) = g.motion(now) {
                        if g.impact.contact(now, phase, 0.002, false) {
                            hits += 1;
                        }
                        if g.impact.take(now + 16) {
                            reactions += 1;
                        }
                    }
                }
                assert_eq!((hits, reactions), (1, 1), "fps={fps}, start={start}");
            }
        }
    }

    fn example() -> (Seat, Dancer, Arm) {
        let seat = Seat {
            left: Vec3::new(-0.09, 0., 0.),
            right: Vec3::new(0.09, 0., 0.),
            knees: Vec3::new(0., 0.40, 0.02),
            up: UP,
        };
        let dancer = Dancer {
            at: 0,
            left: Vec3::new(-0.1, 0.42, 0.28),
            right: Vec3::new(0.1, 0.42, 0.28),
            chest: Vec3::new(0., 0.78, 0.13),
            cheek: Some(Vec3::new(0.1, 0.38, 0.35)),
        };
        let arm = Arm {
            shoulder: Vec3::new(0.18, -0.09, 0.53),
            elbow: Vec3::new(0.34, 0.08, 0.31),
            wrist: Vec3::new(0.20, 0.32, 0.39),
            clavicle_obj: Quat::IDENTITY,
            upper_obj: Quat::IDENTITY,
            fore_obj: Quat::IDENTITY,
        };
        (seat, dancer, arm)
    }

    #[test]
    fn only_a_seated_reachable_rear_pose_gets_a_prompt() {
        let (s, d, a) = example();
        assert!(contact(s, d, a, None, false).is_some());
        assert!(contact(s, Dancer { cheek: None, ..d }, a, None, false).is_some());
        assert!(
            contact(
                Seat {
                    knees: Vec3::new(0., 0.04, -0.4),
                    ..s
                },
                d,
                a,
                None,
                false
            )
            .is_none()
        );
        assert!(
            contact(
                s,
                Dancer {
                    left: d.right,
                    right: d.left,
                    ..d
                },
                a,
                None,
                false
            )
            .is_none()
        );
        let off = Vec3::new(0., 0.7, 0.);
        assert!(
            contact(
                s,
                Dancer {
                    left: d.left.add(off),
                    right: d.right.add(off),
                    chest: d.chest.add(off),
                    ..d
                },
                a,
                None,
                false
            )
            .is_none()
        );
        assert!(contact(s, Dancer { left: d.right, ..d }, a, None, false).is_none());
    }

    #[test]
    fn hand_lifts_then_reaches_moving_contact_and_blends_out_at_game_frame_rates() {
        let (s, d, a) = example();
        for fps in [24, 25, 30, 60, 120] {
            let mut height = 0f32;
            let mut miss = f32::INFINITY;
            for frame in 0..=fps {
                let t = frame * 1000 / fps;
                let drift = Vec3::new(0.05 * (t as f32 / 160.).sin(), 0., 0.);
                let moved = Dancer {
                    left: d.left.add(drift),
                    right: d.right.add(drift),
                    chest: d.chest.add(drift),
                    cheek: d.cheek.map(|v| v.add(drift)),
                    ..d
                };
                let c = contact(s, moved, a, None, false).unwrap();
                let motion::Motion {
                    goal, weight: w, ..
                } = motion::sample(t, a, c.wrist, c.normal, c.lateral, UP);
                let ik = arm_ik::solve(a, goal, c.lateral.sub(UP), w).unwrap();
                if t < IMPACT {
                    height = height.max(ik.wrist.z - c.wrist.z);
                }
                if (IMPACT..=RELEASE).contains(&t) {
                    miss = miss.min(ik.wrist.dist(c.wrist));
                }
                if t >= END || t == 0 {
                    assert!(ik.wrist.dist(a.wrist) < 1e-5);
                }
            }
            assert!(
                height > 0.15 && miss < 0.005,
                "{fps} fps lift {height} miss {miss}"
            );
        }
    }

    #[test]
    fn delights_sway_keeps_the_palm_reachable_through_both_cancel_times() {
        let (seat, mut dancer, mut arm) = example();
        // Reconstruct the measured reach and shoulder-to-hip distances, not the unrecorded joint angles.
        arm.shoulder = Vec3::new(0.18, -0.27, 0.53);
        arm.elbow = arm.shoulder.add(Vec3::new(0., 0., -0.30));
        arm.wrist = arm.elbow.add(Vec3::new(0., 0.258, 0.));
        let knuckles = (
            arm.wrist.add(Vec3::new(-0.032, 0.09, 0.)),
            arm.wrist.add(Vec3::new(0.032, 0.09, 0.)),
        );
        let palm = arm.wrist.lerp(knuckles.0.lerp(knuckles.1, 0.5), 0.72);
        for (initial, far, cancel) in [(0.580, 0.645, 303), (0.569, 0.639, 252)] {
            let mut gesture = Gesture::default();
            for frame in 0u64..=50 {
                let t = frame * 1000 / 60;
                let elapsed = t.saturating_sub(150u64);
                let dist = initial + (far - initial) * ease(elapsed as f32 / cancel as f32);
                let y = arm.shoulder.y + (dist * dist - 0.08f32.powi(2) - 0.25f32.powi(2)).sqrt();
                dancer.right.y = y;
                dancer.left.y = y;
                dancer.chest.y = y + 0.36;
                dancer.cheek = Some(dancer.right);
                let c =
                    contact(seat, dancer, arm, Some(palm), gesture.last_seen.is_some()).unwrap();
                gesture.observe(t, Some(c));
                if frame == 9 {
                    assert!(gesture.visible(t));
                    gesture.advance(t, true);
                }
                if elapsed >= IMPACT && elapsed <= IMPACT + 40 {
                    let (target, phase, fade) = gesture.motion(t).unwrap();
                    assert_eq!(fade, 1.);
                    let motion::Motion {
                        goal, weight: w, ..
                    } = motion::sample(phase, arm, target.wrist, target.normal, target.lateral, UP);
                    let ik = arm_ik::solve(arm, goal, c.lateral.sub(UP), w).unwrap();
                    let hand =
                        hand_rotation(arm, Quat::IDENTITY, Some(knuckles), ik.fore_obj, c, w);
                    let actual = ik
                        .wrist
                        .add(ik.fore_obj.mul(hand).rotate_vec(palm.sub(arm.wrist)));
                    assert!(actual.dist(dancer.right.add(c.normal.scale(0.096))) < 0.001);
                    assert!(ik.wrist.dist(arm.shoulder) < 0.558);
                }
                assert_eq!(gesture.cancelled, None);
            }
        }
    }

    #[test]
    fn shoulder_follows_the_longer_delights_sway_without_extending_either_segment() {
        let (seat, mut dancer, mut arm) = example();
        arm.shoulder = Vec3::new(0.18, -0.27, 0.53);
        arm.elbow = arm.shoulder.sub(UP.scale(0.30));
        arm.wrist = arm.elbow.add(Vec3::new(0., 0.258, 0.));
        let pivot = arm.shoulder.sub(Vec3::new(0.15, 0., 0.));
        // Measured shoulder-to-hip distances and cancellation times. The probe did
        // not record marker depth, so exercise multiple offsets from the thigh.
        for (start, end, cancel_ms) in [
            (0.605, 0.670, 385),
            (0.598, 0.662, 318),
            (0.606, 0.680, 252),
            (0.611, 0.649, 266),
        ] {
            for depth in [0., 0.04, 0.08] {
                let mut g = Gesture::default();
                for t in (0u64..=900).step_by(10) {
                    let elapsed = t.saturating_sub(150);
                    let dist =
                        start + (end - start) * ease((elapsed as f32 / cancel_ms as f32).min(1.));
                    let y =
                        arm.shoulder.y + (dist * dist - 0.08f32.powi(2) - 0.25f32.powi(2)).sqrt();
                    dancer.left.y = y;
                    dancer.right.y = y;
                    dancer.chest.y = y + 0.35;
                    dancer.cheek = Some(dancer.right.add(Vec3::new(0., depth, 0.06)));
                    let c = plan_contact(seat, dancer, arm, pivot, None, t != 0).unwrap();
                    g.observe(t, Some(c));
                    g.advance(t, t == 150);
                    if (IMPACT..IMPACT + 40).contains(&elapsed) {
                        let (contact, phase, fade) = g.motion(t).unwrap();
                        let moved = arm.pivoted(pivot, contact.turn);
                        let motion::Motion {
                            goal, weight: w, ..
                        } = motion::sample(
                            phase,
                            moved,
                            contact.wrist,
                            contact.normal,
                            contact.lateral,
                            UP,
                        );
                        let solved =
                            arm_ik::solve(moved, goal, c.lateral.sub(UP), w * fade).unwrap();
                        assert!((moved.shoulder.dist(pivot) - 0.15).abs() < 1e-5);
                        assert!((moved.shoulder.dist(moved.elbow) - 0.30).abs() < 1e-5);
                        assert!((moved.elbow.dist(moved.wrist) - 0.258).abs() < 1e-5);
                        assert!(
                            solved.wrist.dist(c.wrist) < 0.005,
                            "dist={dist}, depth={depth}"
                        );
                    }
                    assert!(g.cancelled.is_none());
                }
            }
        }
        dancer.left.y += 0.7;
        dancer.right.y += 0.7;
        dancer.chest.y += 0.7;
        assert!(plan_contact(seat, dancer, arm, pivot, None, true).is_none());
    }

    #[test]
    fn long_sway_keeps_the_accepted_tap_through_impact() {
        let (seat, mut dancer, mut arm) = example();
        arm.shoulder = Vec3::new(0.18, -0.31, 0.53);
        arm.elbow = arm.shoulder.sub(UP.scale(0.30));
        arm.wrist = arm.elbow.add(Vec3::new(0., 0.258, 0.));
        let pivot = arm.shoulder.sub(Vec3::new(0.15, 0., 0.));
        // The recorded hip distances span 0.687 to 0.758 m. The secondary
        // marker was not recorded, so exercise multiple positions and no marker.
        for marker in [None, Some(-0.04), Some(0.), Some(0.09)] {
            for fps in [25u64, 30, 60, 120] {
                let mut g = Gesture::default();
                let mut applied = 0;
                let mut impact = false;
                for frame in 0..=fps {
                    let t = frame * 1000 / fps;
                    let elapsed = t.saturating_sub(200u64);
                    let dist = if t < 200 {
                        0.687 + 0.014 * t as f32 / 200.
                    } else {
                        0.701 + 0.057 * (elapsed as f32 / 380.).min(1.)
                    };
                    let y =
                        arm.shoulder.y + (dist * dist - 0.08f32.powi(2) - 0.25f32.powi(2)).sqrt();
                    dancer.left.y = y;
                    dancer.right.y = y;
                    dancer.chest.y = y + 0.36;
                    dancer.cheek = marker.map(|dy| dancer.right.add(Vec3::new(0., dy, 0.02)));
                    let c = plan_contact(seat, dancer, arm, pivot, None, frame != 0);
                    g.observe(t, c);
                    if t == 200 {
                        assert!(g.visible(t));
                    }
                    g.advance(t, t == 200);
                    assert!(g.cancelled.is_none(), "fps={fps} t={t} marker={marker:?}");
                    let Some((c, phase, fade)) = g.motion(t) else {
                        continue;
                    };
                    let motion::Motion {
                        goal, weight: w, ..
                    } = motion::sample(phase, arm, c.wrist, c.normal, c.lateral, UP);
                    let moved = arm.pivoted(pivot, Quat::IDENTITY.slerp(c.turn, w * fade));
                    let ik = arm_ik::solve(moved, goal, c.lateral.sub(UP), w * fade).unwrap();
                    if w > 0.5 {
                        applied += 1;
                    }
                    if (IMPACT..IMPACT + 40).contains(&phase) {
                        assert!(ik.wrist.dist(c.wrist) < 0.005);
                        impact = true;
                    }
                }
                assert!(applied > 5 && impact);
            }
        }
    }

    #[test]
    fn tracking_margin_still_rejects_a_turn_or_retreat() {
        let (s, mut d, a) = example();
        std::mem::swap(&mut d.left, &mut d.right);
        assert!(contact(s, d, a, None, true).is_none());
        std::mem::swap(&mut d.left, &mut d.right);
        d.left.y += 0.7;
        d.right.y += 0.7;
        d.chest.y += 0.7;
        assert!(contact(s, d, a, None, true).is_none());
    }

    #[test]
    fn follow_through_releases_the_target_and_allows_the_next_gesture() {
        let (s, d, a) = example();
        let c = contact(s, d, a, None, false).unwrap();
        let mut g = Gesture::default();
        g.observe(0, Some(c));
        g.observe(120, Some(c));
        g.advance(120, true);
        assert!(g.impact.contact(120 + IMPACT, IMPACT, 0., false));
        let shifted = Contact {
            wrist: c.wrist.add(UP.scale(0.13)),
            ..c
        };
        g.observe(120 + RELEASE + 1, Some(shifted));
        g.observe(120 + RELEASE + 50, None);
        let (active, phase, fade) = g.motion(120 + RELEASE + 90).unwrap();
        assert_eq!(active.wrist, c.wrist);
        assert_eq!((phase, fade), (RELEASE + 90, 1.));
        g.advance(120 + END, false);
        g.observe(120 + END + 110, Some(shifted));
        g.observe(120 + END + 230, Some(shifted));
        g.advance(120 + END + 230, true);
        assert_eq!(g.motion(120 + END + 230).unwrap().0.wrist, shifted.wrist);
    }

    #[test]
    fn stale_or_interrupted_windows_never_queue_a_second_action() {
        let (s, d, a) = example();
        let c = contact(s, d, a, None, false);
        let mut g = Gesture::default();
        g.observe(0, c);
        assert!(!g.advance(60, true));
        assert!(g.start.is_none());
        assert!(!g.advance(200, true));
        g.observe(240, c);
        g.observe(360, c);
        assert!(g.advance(360, false));
        assert!(!g.advance(380, true));
        g.last_phase = 145;
        g.observe(540, None);
        g.observe(600, c);
        let (_, t, w) = g.motion(620).unwrap();
        assert_eq!(t, 145);
        assert!((w - 0.5).abs() < 0.001);
        assert!(g.motion(710).is_none());
        assert!(!g.advance(380 + END, true));
        assert!(g.start.is_none());
        g.observe(1440, c);
        g.observe(1560, c);
        assert!(g.advance(1560, false));
    }
}
