//! Right-arm motion in the seated actor's frame. All distances scale with the live arm.

use crate::arm_ik::Arm;
use crate::math::Vec3;

pub(super) const LIFT: u64 = 295;
pub(super) const IMPACT: u64 = 435;
pub(super) const RELEASE: u64 = IMPACT + 40;
pub(super) const REBOUND: u64 = 595;
pub(super) const END: u64 = 905;

pub(super) struct Motion {
    pub goal: Vec3,
    pub bend: Vec3,
    pub weight: f32,
    pub hand_weight: f32,
    /// Positive angles tilt the fingers away from the contact surface.
    pub lag: f32,
}

fn fraction(ms: u64, from: u64, to: u64) -> f32 {
    (ms.saturating_sub(from) as f32 / (to - from) as f32).min(1.)
}

fn ease(ms: u64, from: u64, to: u64) -> f32 {
    let t = fraction(ms, from, to);
    t * t * (3. - 2. * t)
}

pub(super) fn clavicle(ms: u64) -> (f32, f32) {
    let shrug = ease(ms, 40, LIFT - 30) - ease(ms, LIFT - 30, IMPACT);
    let reach = ease(ms, LIFT - 110, IMPACT - 20) - ease(ms, RELEASE, END - 90);
    (shrug * 8.5f32.to_radians(), reach)
}

pub(super) fn weight(ms: u64) -> f32 {
    ease(ms, 0, 140) * (1. - ease(ms, 680, END))
}

fn cubic(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> Vec3 {
    let s = 1. - t;
    a.scale(s * s * s)
        .add(b.scale(3. * s * s * t))
        .add(c.scale(3. * s * t * t))
        .add(d.scale(t * t * t))
}

#[cfg(test)]
pub(super) fn sample(
    ms: u64,
    arm: Arm,
    target: Vec3,
    normal: Vec3,
    lateral: Vec3,
    up: Vec3,
) -> Motion {
    sample_arc(ms, arm, target, normal, lateral, up, 0.)
}

pub(super) fn sample_arc(
    ms: u64,
    arm: Arm,
    target: Vec3,
    normal: Vec3,
    lateral: Vec3,
    up: Vec3,
    arc: f32,
) -> Motion {
    let reach = arm.shoulder.dist(arm.elbow) + arm.elbow.dist(arm.wrist);
    let back = lateral.cross(up);
    let offset = |out: f32, rise: f32, pull: f32| {
        lateral
            .scale(out)
            .add(up.scale(rise))
            .add(back.scale(pull))
            .scale(reach)
    };
    // A Bézier stays inside the convex hull of its controls. Bound free-flight
    // controls instead of clipping the wrist at full extension mid-stroke.
    let limit = reach * 0.975;
    let inside = |point: Vec3| {
        let v = point.sub(arm.shoulder);
        let d = v.len_sq().sqrt();
        if d > limit {
            arm.shoulder.add(v.scale(limit / d))
        } else {
            point
        }
    };
    // Intersect the shared tangent with the reach sphere. Scaling both handles
    // together preserves wrist velocity when the apex is near full extension.
    let handles = |point: Vec3, incoming: Vec3, ratio: f32| {
        let v = point.sub(arm.shoulder);
        let len = incoming.len_sq().sqrt();
        let axis = incoming.normalize();
        let along = v.dot(axis);
        let half = (along * along + limit * limit - v.len_sq()).max(0.).sqrt();
        let span = len.min(half - along).min((half + along) / ratio).max(0.);
        let offset = axis.scale(span);
        (point.add(offset), point.sub(offset.scale(ratio)))
    };
    let rest = inside(arm.wrist);
    let goal = if ms < IMPACT {
        let pull = arm.shoulder.sub(target);
        let flat = pull.sub(up.scale(pull.dot(up)));
        let top = inside(target.add(flat.scale(0.34)).add(offset(
            0.24 - 0.025 * arc,
            0.39 + 0.035 * arc,
            0.,
        )));
        let ratio = (IMPACT - LIFT) as f32 / LIFT as f32;
        let (gather, lead) = handles(top, offset(0.09, 0., 0.12), ratio);
        if ms < LIFT {
            let t = fraction(ms, 0, LIFT);
            let peel = inside(
                rest.add(offset(0.22, 0.06, 0.09))
                    .add(normal.scale(0.08 * reach)),
            );
            cubic(rest, peel, gather, top, t * t * (2. - t))
        } else {
            let strike = normal
                .scale(0.57)
                .add(up.scale(0.5))
                .add(lateral.scale(0.10));
            let approach =
                inside(target.add(strike.normalize().scale((0.235 + 0.03 * arc) * reach)));
            let t = fraction(ms, LIFT, IMPACT);
            // Preserve the incoming tangent at the apex. The last third drives
            // the hand to 2.2 times the unwarped curve's terminal speed.
            let drive = t - (0.62 + 0.58 * t) * t * t * (1. - t);
            cubic(top, lead, approach, target, drive)
        }
    } else if ms <= RELEASE {
        target
    } else {
        let bounce = inside(
            target
                .add(normal.scale((0.125 + 0.015 * arc) * reach))
                .add(offset(0.105, 0.09, 0.04)),
        );
        let ratio = (END - REBOUND) as f32 / (REBOUND - RELEASE) as f32;
        let (away, follow) = handles(bounce, offset(-0.037, 0., -0.028), ratio);
        if ms < REBOUND {
            cubic(target, target, away, bounce, fraction(ms, RELEASE, REBOUND))
        } else {
            let tuck = inside(rest.add(offset(0.10, 0.035, 0.055)));
            let t = fraction(ms, REBOUND, END);
            cubic(bounce, follow, tuck, rest, t + t * t * (1. - t))
        }
    };

    let open = ease(ms, 0, 220) - ease(ms, 235, IMPACT + 25);
    let recoil = ease(ms, RELEASE, REBOUND + 20) - ease(ms, REBOUND + 20, END);
    let bend = lateral
        .scale(0.70 + (0.49 + 0.045 * arc) * open + (0.22 - 0.025 * arc) * recoil)
        .sub(up.scale(0.95 - 0.69 * open - 0.16 * recoil))
        .add(back.scale(0.22 * open - 0.08 * recoil));
    let lag = -12. * ease(ms, 0, 155) + 32. * ease(ms, 155, 340)
        - 20. * ease(ms, 340, IMPACT)
        - 9. * ease(ms, RELEASE, 565)
        + 9. * ease(ms, 565, 770);
    Motion {
        goal,
        bend,
        weight: weight(ms),
        hand_weight: ease(ms, 40, 300) * (1. - ease(ms, 540, 845)),
        lag: (lag * (1. + 0.1 * arc)).to_radians(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Quat;

    const UP: Vec3 = Vec3::new(0., 0., 1.);
    const RIGHT: Vec3 = Vec3::new(1., 0., 0.);
    const TARGET: Vec3 = Vec3::new(0.10, 0.39, 0.28);
    const NORMAL: Vec3 = Vec3::new(0., -0.6, 0.8);

    fn arm() -> Arm {
        Arm {
            shoulder: Vec3::new(0.18, -0.05, 0.53),
            elbow: Vec3::new(0.33, 0.04, 0.29),
            wrist: Vec3::new(0.20, 0.27, 0.26),
            clavicle_obj: Quat::IDENTITY,
            upper_obj: Quat::IDENTITY,
            fore_obj: Quat::IDENTITY,
        }
    }

    fn at(t: u64) -> Motion {
        sample(t, arm(), TARGET, NORMAL, RIGHT, UP)
    }

    #[test]
    fn variation_changes_elbow_and_wrist_but_settles_at_contact() {
        let sample = |t, arc| sample_arc(t, arm(), TARGET, NORMAL, RIGHT, UP, arc);
        for t in [LIFT, REBOUND] {
            let (low, high) = (sample(t, -1.), sample(t, 1.));
            assert!(low.bend.dist(high.bend) > 0.01);
            assert!((low.lag - high.lag).abs() > 0.01);
        }
        for t in [IMPACT, RELEASE] {
            for arc in [-1., 1.] {
                let pose = sample(t, arc);
                assert!(pose.goal.dist(TARGET) < 1e-6);
                assert!(pose.lag.abs() < 1e-6);
            }
        }
    }

    #[test]
    fn downswing_accelerates_into_contact_without_overshooting() {
        let travel = |start: u64| at(start).goal.dist(at(start + 20).goal);
        let last = travel(IMPACT - 20);
        let previous = travel(IMPACT - 40);
        assert!(last > 1.4 * previous, "last {last}, previous {previous}");
        for t in (LIFT + 1)..=IMPACT {
            assert!(at(t).goal.dist(TARGET) < at(t - 1).goal.dist(TARGET));
        }
        assert_eq!(at(IMPACT).goal, TARGET);
    }

    #[test]
    fn curved_drive_and_separate_return_have_continuous_free_flight() {
        for t in [LIFT, RELEASE, REBOUND] {
            let v_in = at(t).goal.sub(at(t - 1).goal).scale(1000.);
            let v_out = at(t + 1).goal.sub(at(t).goal).scale(1000.);
            assert!(
                v_in.dist(v_out) < 0.05,
                "t={t} v_in={v_in:?} v_out={v_out:?}"
            );
        }
        let top = at(LIFT);
        let mid = at((IMPACT + LIFT) / 2);
        let chord = TARGET.sub(top.goal).normalize();
        assert!(mid.goal.sub(top.goal).cross(chord).len_sq().sqrt() > 0.012);
        assert!(mid.goal.dist(TARGET) > mid.goal.dist(top.goal));
        assert!(top.goal.z - TARGET.z > 0.16);
        assert!(top.bend.normalize().z > at(IMPACT).bend.normalize().z + 0.3);
        assert!(at(155).lag < 0. && mid.lag > 0. && at(REBOUND).lag < 0.);
        assert!(at(REBOUND).goal.sub(TARGET).dot(NORMAL) > 0.04);
        assert!(at(REBOUND + 40).goal.x > at(REBOUND).goal.x);
        assert_eq!(at(0).weight, 0.);
        assert_eq!(at(END).weight, 0.);
        assert_eq!(at(END).hand_weight, 0.);
    }

    #[test]
    fn steep_targets_keep_velocity_continuous_at_reach_limit() {
        let a = arm();
        let goal = a.shoulder.add(Vec3::new(0.23, 0.28, 0.34));
        let p = |t| sample(t, a, goal, NORMAL, RIGHT, UP).goal;
        for t in [LIFT, REBOUND] {
            let dv = p(t - 1).add(p(t + 1)).sub(p(t).scale(2.)).len_sq().sqrt() * 1000.;
            assert!(dv < 0.05, "{t} {dv}");
        }
    }

    #[test]
    fn moving_target_is_exact_at_contact_and_flight_preserves_elbow_bend() {
        let a = arm();
        let limit = (a.shoulder.dist(a.elbow) + a.elbow.dist(a.wrist)) * 0.975;
        for t in 0..=END {
            let phase = (t as f32 * 0.01).sin();
            let target = TARGET.add(RIGHT.scale(phase * 0.06));
            let m = sample(t, a, target, NORMAL, RIGHT, UP);
            assert!(a.shoulder.dist(m.goal) <= limit + 1e-5);
            if (IMPACT..=RELEASE).contains(&t) {
                assert_eq!(m.goal, target);
                assert_eq!(m.weight, 1.);
                assert_eq!(m.hand_weight, 1.);
                assert_eq!(m.lag, 0.);
            }
        }
    }

    #[test]
    fn motion_follows_actor_orientation_and_limb_length() {
        let turn = Quat::from_axis_angle(Vec3::new(1., 2., 3.), 1.4);
        let rotate = |v| turn.rotate_vec(v);
        let transform = |p| rotate(p).scale(1.15).add(Vec3::new(0.7, 0.4, -0.2));
        let a = arm();
        let moved = Arm {
            shoulder: transform(a.shoulder),
            elbow: transform(a.elbow),
            wrist: transform(a.wrist),
            ..a
        };
        for t in (0..=END).step_by(7) {
            let m = sample(
                t,
                moved,
                transform(TARGET),
                rotate(NORMAL),
                rotate(RIGHT),
                rotate(UP),
            );
            assert!(m.goal.dist(transform(at(t).goal)) < 1e-5);
            assert!(m.bend.dist(rotate(at(t).bend)) < 1e-5);
        }
    }
}
