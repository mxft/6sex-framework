//! A contact pulse in the dancer's frame, independent of the paired-scene driver.
use super::{Arm, Basis, Bone, Contact, IMPACT, Pose, Vec3, ease, motion, unit};
use crate::pose::Offset;
use crate::skeleton::glute_impulse;

const GAIN: f32 = 2.0;
const SPRING_MS: u64 = 600;
const DURATION_MS: u64 = 900;

#[derive(Clone, Copy)]
pub(super) struct Rig([Option<(Bone, Bone)>; 3]);

impl Rig {
    pub(super) fn resolve(skel: usize) -> Self {
        let pair = |base, driven| Some((Bone::resolve(skel, base)?, Bone::resolve(skel, driven)?));
        Self([
            pair("BM_R_Butt", "MH_R_Butt"),
            pair("BM_Pelvis", "BM_PelvisRear"),
            pair("BM_L_Butt", "MH_L_Butt"),
        ])
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pulse {
    at: u64,
    velocity: Vec3,
}

pub(super) fn incoming(arm: Arm, c: Contact, up: Vec3, arc: f32) -> Vec3 {
    // At contact the IK already holds still. Sample the incoming arc over a
    // fixed interval so a slow frame can't turn a strong hit into a tap.
    let before = motion::sample_arc(IMPACT - 24, arm, c.wrist, c.normal, c.lateral, up, arc);
    c.wrist.sub(before.goal).scale(1. / 0.024)
}

impl Pulse {
    pub(super) fn new(at: u64, incoming: Vec3, player: Basis, dancer: Basis) -> Option<Self> {
        let velocity = dancer.direction(player.world_direction(incoming));
        unit(velocity)?;
        Some(Self { at, velocity })
    }

    pub(super) fn speed(self) -> f32 {
        self.velocity.len_sq().sqrt()
    }

    pub(super) fn strength(self) -> f32 {
        (self.speed() / 4.5).clamp(0.75, 1.2)
    }

    pub(super) fn offsets(self, now: u64, pose: &Pose, rig: Rig) -> [Option<Offset>; 3] {
        let age = now.saturating_sub(self.at);
        if age >= DURATION_MS {
            return [None; 3];
        }
        let mut offsets = [None; 3];
        for (i, pair) in rig.0.into_iter().enumerate() {
            let Some((parent, bone)) = pair else { continue };
            if pose.position(bone).is_none() {
                continue;
            }
            let Some(rotation) = pose.rotation(parent) else {
                continue;
            };
            let local = rotation.conj().rotate_vec(self.velocity);
            if let Some((translation, scale)) = response(age, i, local) {
                offsets[i] = Some(Offset {
                    bone,
                    translation,
                    scale,
                });
            }
        }
        offsets
    }
}

pub(super) fn response(age: u64, index: usize, velocity: Vec3) -> Option<(Vec3, Vec3)> {
    if age >= DURATION_MS {
        return None;
    }
    // Stretch the whole response, including propagation and fade, without changing its peaks.
    let age = age * SPRING_MS / DURATION_MS;
    // Order follows the path from the right contact across the pelvis.
    let (delay, transfer, omega, damping) = [
        (0, 1., 30., 0.245),
        (48, 0.34, 25., 0.32),
        (96, 0.22, 23., 0.32),
    ][index];
    let t = age.checked_sub(delay)?;
    if t == 0 {
        return None;
    }
    let speed = velocity.len_sq().sqrt();
    let impulse = unit(velocity)?.scale((speed * 0.14).min(0.78) * transfer);
    let fade = ease((SPRING_MS - age) as f32 / 120.);
    let d = glute_impulse(impulse, t, omega, damping).scale(GAIN * fade);
    // Compress along the local depth axis and spread across both transverse
    // axes, keeping volume constant. The pelvis only carries translation.
    let squash = if index == 1 {
        0.
    } else {
        (glute_impulse(Vec3::new(0., impulse.len_sq().sqrt(), 0.), t, 48., 0.36).y
            * 8.
            * GAIN
            * fade)
            .clamp(-0.09, 0.16)
    };
    let depth = 1. - squash;
    let spread = depth.sqrt().recip();
    Some((d, Vec3::new(spread, depth, spread)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_windup_preserves_previous_contact() {
        let mut gesture = super::super::Gesture {
            pulse: Some(Pulse {
                at: IMPACT,
                velocity: Vec3::ONE,
            }),
            since: Some(0),
            last_seen: Some(1085),
            cooldown: 1085,
            ..Default::default()
        };
        gesture.advance(1085, true);
        assert_eq!(gesture.start, Some(1085));
        assert_eq!(gesture.pulse.unwrap().at, IMPACT);
    }

    #[test]
    fn contact_strength_has_a_nominal_gain_and_bounded_extremes() {
        let gain = |speed| {
            Pulse {
                at: 0,
                velocity: Vec3::new(speed, 0., 0.),
            }
            .strength()
        };
        assert_eq!(gain(1.), 0.75);
        assert_eq!(gain(4.5), 1.);
        assert_eq!(gain(8.), 1.2);
    }

    #[test]
    fn propagates_then_settles_without_frame_history() {
        let v = Vec3::new(2., 4., -1.);
        assert!(response(40, 0, Vec3::ZERO).is_none());
        assert!(response(72, 1, v).is_none());
        assert!(response(144, 2, v).is_none());
        let peak = response(66, 0, v).unwrap();
        let original = glute_impulse(v.scale(0.14), 44, 30., 0.245);
        assert!(peak.0.dist(original.scale(2.)) < 1e-6);
        assert!(peak.0.y > 0.020 && peak.1.y < 0.92);
        assert!(response(237, 0, v).unwrap().0.y < 0.);
        let rear = response(150, 1, v).unwrap();
        let other = response(225, 2, v).unwrap();
        assert!(peak.0.y > rear.0.y && rear.0.y > other.0.y && other.0.y > 0.);
        assert_eq!(rear.1, Vec3::ONE);
        for side in 0..3 {
            for t in 0..=DURATION_MS {
                if let Some((d, s)) = response(t, side, v.scale(10.)) {
                    assert!(d.len_sq() < 0.05 * 0.05);
                    assert!((s.x * s.y * s.z - 1.).abs() < 1e-5);
                    assert!((0.8..1.2).contains(&s.y));
                }
            }
            assert!(response(720, side, v).unwrap().0.len_sq() > 0.);
            assert!(response(899, side, v).unwrap().0.len_sq() < 1e-10);
            assert!(response(900, side, v).is_none());
        }
        assert_eq!(peak, response(66, 0, v).unwrap());
    }
}
