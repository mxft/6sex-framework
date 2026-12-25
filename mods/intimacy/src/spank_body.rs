use crate::arm_ik::Arm;
use crate::math::{Quat, Vec3};
use crate::pose::{Bone, Pose};

#[derive(Clone, Copy)]
pub(crate) struct BodyRig {
    spine: [Option<Bone>; 4],
    neck: Option<Bone>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct BodyPose {
    turns: [Quat; 4],
    pub pivots: [Option<Vec3>; 4],
    shift: Vec3,
    pub locals: [Option<(Bone, Quat)>; 5],
}

impl BodyRig {
    pub fn resolve(skel: usize) -> Self {
        let clavicle = Bone::resolve(skel, "SKEL_R_Clavicle");
        let spine = ["SKEL_Spine0", "SKEL_Spine1", "SKEL_Spine2", "SKEL_Spine3"].map(|name| {
            let joint = Bone::resolve(skel, name)?;
            clavicle?.descends_from(skel, joint).then_some(joint)
        });
        let neck = spine.iter().rev().flatten().next().and_then(|&chest| {
            Bone::resolve(skel, "SKEL_Neck0").filter(|neck| neck.descends_from(skel, chest))
        });
        Self { spine, neck }
    }

    pub fn pivots(&self, source: &Pose) -> [Option<Vec3>; 4] {
        self.spine.map(|bone| source.position(bone?))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pose(
        &self,
        source: &Pose,
        right: Vec3,
        up: Vec3,
        elapsed: u64,
        impact: u64,
        end: u64,
        fade: f32,
    ) -> BodyPose {
        let mut pivots = self.pivots(source);
        let rotations = self.spine.map(|bone| {
            let b = bone?;
            Some((b, source.rotation(b)?, source.local_rotation(b)?))
        });
        for (pivot, rotation) in pivots.iter_mut().zip(rotations) {
            if rotation.is_none() {
                *pivot = None;
            }
        }
        let mut out = BodyPose::from_pivots(pivots, right, up, elapsed, impact, end, fade);
        let mut inherited = Quat::IDENTITY;
        for (i, rotation) in rotations.into_iter().enumerate() {
            if let (Some((bone, obj, local)), Some(_)) = (rotation, pivots[i]) {
                out.locals[i] = Some((bone, redirected_local(obj, local, inherited, out.turns[i])));
            }
            inherited = out.turns[i];
        }

        // Compensate most of the turn at the neck to keep the native gaze. Neither
        // the arm nor its clavicle inherits this correction.
        if let Some(neck) = self.neck
            && let (Some(obj), Some(local)) = (source.rotation(neck), source.local_rotation(neck))
        {
            let gaze = Quat::IDENTITY.slerp(inherited, 0.29);
            out.locals[4] = Some((neck, redirected_local(obj, local, inherited, gaze)));
        }
        out
    }
}

// P' = inherited * P, with P = object * local^-1. This also accounts for
// unedited joints between spine channels without walking the rig during a pose.
fn redirected_local(object: Quat, local: Quat, inherited: Quat, desired: Quat) -> Quat {
    let parent_inv = local.mul(inherited.mul(object).conj());
    parent_inv.mul(desired.mul(object)).normalize()
}

impl BodyPose {
    pub fn from_pivots(
        pivots: [Option<Vec3>; 4],
        right: Vec3,
        up: Vec3,
        elapsed: u64,
        impact: u64,
        end: u64,
        fade: f32,
    ) -> Self {
        let deltas = bends(right, up, elapsed, impact, end, fade);
        let mut turn = Quat::IDENTITY;
        let mut shift = Vec3::ZERO;
        let turns = std::array::from_fn(|i| {
            if let Some(pivot) = pivots[i] {
                // A joint rotates about the point already moved by its ancestors.
                let anchor = turn.rotate_vec(pivot).add(shift);
                turn = deltas[i].mul(turn).normalize();
                shift = anchor.sub(turn.rotate_vec(pivot));
            }
            turn
        });
        Self {
            turns,
            shift,
            pivots,
            locals: [None; 5],
        }
    }

    #[cfg(test)]
    pub(crate) fn posed_pivots(&self) -> [Option<Vec3>; 4] {
        let mut previous = Vec3::ZERO;
        let mut moved = Vec3::ZERO;
        let mut inherited = Quat::IDENTITY;
        std::array::from_fn(|i| {
            let pivot = self.pivots[i]?;
            moved = moved.add(inherited.rotate_vec(pivot.sub(previous)));
            previous = pivot;
            inherited = self.turns[i];
            Some(moved)
        })
    }

    pub fn point(&self, native: Vec3) -> Vec3 {
        self.turns[3].rotate_vec(native).add(self.shift)
    }

    pub fn rotation(&self, native: Quat) -> Quat {
        self.turns[3].mul(native).normalize()
    }

    pub fn arm(&self, native: Arm) -> Arm {
        Arm {
            shoulder: self.point(native.shoulder),
            elbow: self.point(native.elbow),
            wrist: self.point(native.wrist),
            clavicle_obj: self.rotation(native.clavicle_obj),
            upper_obj: self.rotation(native.upper_obj),
            fore_obj: self.rotation(native.fore_obj),
        }
    }

    #[cfg(test)]
    pub(crate) fn seated(
        hip: Vec3,
        right: Vec3,
        up: Vec3,
        elapsed: u64,
        impact: u64,
        end: u64,
        fade: f32,
    ) -> Self {
        let back = right.cross(up);
        let pivots = std::array::from_fn(|i| {
            let height = 0.07 + 0.092 * i as f32;
            Some(hip.add(up.scale(height)).add(back.scale(0.35 * height)))
        });
        Self::from_pivots(pivots, right, up, elapsed, impact, end, fade)
    }
}

fn smooth(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * x * (10. + x * (6. * x - 15.))
}

fn bends(right: Vec3, up: Vec3, elapsed: u64, impact: u64, end: u64, fade: f32) -> [Quat; 4] {
    if impact == 0 || impact >= end || elapsed >= end || !fade.is_finite() || fade <= 0. {
        return [Quat::IDENTITY; 4];
    }
    let forward = up.cross(right);
    if !(0.9..=1.1).contains(&forward.len_sq()) {
        return [Quat::IDENTITY; 4];
    }

    // Keys before impact are fractions of the windup, keys after it fractions
    // of the return. Evaluate in real time so velocity stays continuous at impact.
    let key = |k: f32| {
        if k <= 1. {
            k * impact as f32
        } else {
            impact as f32 + (k - 1.) * (end - impact) as f32
        }
    };
    let t = elapsed as f32;
    let pulse = |start, peak, finish| {
        let (a, b, c) = (key(start), key(peak), key(finish));
        if t < b {
            smooth((t - a) / (b - a))
        } else {
            smooth((c - t) / (c - b))
        }
    };

    // Lumbar flexion starts the drive. The upper ribs carry more of the twist,
    // pass through impact and settle after the forearm has already recoiled.
    let weights = [(0.38, 0.12), (0.30, 0.21), (0.20, 0.31), (0.12, 0.36)];
    std::array::from_fn(|i| {
        let (bend, twist) = weights[i];
        let lag = i as f32 * 0.047;
        let load = pulse(lag, 0.39 + lag, 0.84 + lag);
        let drive = pulse(0.36 + lag, 0.96 + lag, 1.81 + lag);
        let press = pulse(0.57 + lag, 1.04 + lag, 1.83 + lag);
        let settle = pulse(1.26 + lag, 1.62 + lag, 2.);
        let lean = bend * (-2.8 * load + 10.8 * drive - 1.0 * settle);
        let yaw = twist * (-7.5 * load + 10.0 * drive - 1.6 * settle);
        let roll = bend * (-2.5 * load + 3.9 * press - 0.55 * settle);
        let axis = up
            .scale(yaw)
            .add(forward.scale(roll))
            .sub(right.scale(lean));
        let angle = axis.len_sq().sqrt().to_radians() * fade.min(1.);
        Quat::from_axis_angle(axis, angle)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Vec3 = Vec3::new(1., 0., 0.);
    const UP: Vec3 = Vec3::new(0., 0., 1.);
    const SHOULDER: Vec3 = Vec3::new(0.18, -0.09, 0.53);

    fn sample(t: u64) -> BodyPose {
        BodyPose::seated(Vec3::ZERO, RIGHT, UP, t, 435, 905, 1.)
    }

    #[test]
    fn shoulder_loads_drives_then_settles_without_a_snap() {
        let path = |t| sample(t).point(SHOULDER).sub(SHOULDER);
        assert_eq!(path(0), Vec3::ZERO);
        assert!(path(200).y < -0.025);
        assert!((0.07..0.12).contains(&path(435).y));
        assert!(path(475).y > 0.07);
        assert!(path(625).y > 0.02);
        assert!(path(825).y < 0.);
        assert_eq!(path(905), Vec3::ZERO);
        for t in 0..905 {
            assert!(path(t).dist(path(t + 1)) < 0.0015, "jump at {t} ms");
        }
    }

    #[test]
    fn applied_locals_place_arm_exactly_where_ik_expects() {
        let body = sample(435);
        let mut parent = Quat::from_axis_angle(RIGHT, 0.38);
        let mut moved_parent = parent;
        let mut inherited = Quat::IDENTITY;
        let mut next = body.pivots[0].unwrap();
        let mut moved = next;
        let spine = body.posed_pivots();
        for (i, turn) in body.turns.into_iter().enumerate() {
            assert!(spine[i].unwrap().dist(moved) < 1e-6);
            let local = Quat::from_axis_angle(Vec3::new(1., 0.5, 0.2), 0.24 - i as f32 * 0.15);
            let obj = parent.mul(local);
            let adjusted = redirected_local(obj, local, inherited, turn);
            moved_parent = moved_parent.mul(adjusted);
            let start = next;
            next = body
                .pivots
                .get(i + 1)
                .copied()
                .flatten()
                .unwrap_or(SHOULDER);
            let segment = obj.conj().rotate_vec(next.sub(start));
            moved = moved.add(moved_parent.rotate_vec(segment));
            inherited = turn;
            parent = obj;
        }
        let arm = Arm {
            shoulder: SHOULDER,
            elbow: Vec3::new(0.34, 0.08, 0.31),
            wrist: Vec3::new(0.20, 0.32, 0.39),
            clavicle_obj: parent,
            upper_obj: Quat::IDENTITY,
            fore_obj: Quat::IDENTITY,
        };
        let posed = body.arm(arm);
        assert!(posed.shoulder.dist(moved) < 1e-6);
        assert!(
            posed
                .clavicle_obj
                .rotate_vec(UP)
                .dist(moved_parent.rotate_vec(UP))
                < 1e-6
        );
        assert!((posed.wrist.dist(posed.elbow) - arm.wrist.dist(arm.elbow)).abs() < 1e-6);
    }

    #[test]
    fn replay_uses_recorded_pivots_and_handles_missing_channels() {
        let mut pivots = sample(320).pivots;
        pivots[2] = None;
        let turn = Quat::from_axis_angle(Vec3::new(0.4, -0.3, 0.8), 1.3);
        let transform = |p| turn.rotate_vec(p).add(Vec3::new(0.2, 0.1, -0.8));
        let base = BodyPose::from_pivots(pivots, RIGHT, UP, 320, 435, 905, 1.);
        let replay = BodyPose::from_pivots(
            pivots.map(|p| p.map(transform)),
            turn.rotate_vec(RIGHT),
            turn.rotate_vec(UP),
            320,
            435,
            905,
            1.,
        );
        assert!(
            replay
                .point(transform(SHOULDER))
                .dist(transform(base.point(SHOULDER)))
                < 1e-6
        );
        for (p, fade) in [([None; 4], 1.), (pivots, 0.)] {
            let body = BodyPose::from_pivots(p, RIGHT, UP, 320, 435, 905, fade);
            assert_eq!(body.point(SHOULDER), SHOULDER);
        }
    }
}
