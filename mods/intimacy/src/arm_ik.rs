//! Two-bone reach in skeleton object space. Local rotations are relative to the live parent.

use crate::math::{Quat, Vec3};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Arm {
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
    pub clavicle_obj: Quat,
    pub upper_obj: Quat,
    pub fore_obj: Quat,
}

impl Arm {
    /// Rotate about the sternoclavicular joint only as far as the reach deficit requires.
    pub fn shoulder_turn(self, pivot: Vec3, target: Vec3, radius: f32, max_turn: f32) -> Quat {
        let bone = self.shoulder.sub(pivot);
        let to = target.sub(pivot);
        let len = bone.len_sq().sqrt();
        let dist = to.len_sq().sqrt();
        let axis = bone.cross(to);
        if !(0.04..=0.32).contains(&len) || dist < 1e-4 || axis.len_sq() < 1e-10
            || self.shoulder.dist(target) <= radius
        {
            return Quat::IDENTITY;
        }
        let current = (bone.dot(to) / (len * dist)).clamp(-1., 1.).acos();
        let limit = ((len * len + dist * dist - radius * radius) / (2. * len * dist))
            .clamp(-1., 1.).acos();
        Quat::from_axis_angle(axis.normalize(), (current - limit).clamp(0., max_turn))
    }

    pub fn pivoted(self, pivot: Vec3, turn: Quat) -> Self {
        let point = |p: Vec3| pivot.add(turn.rotate_vec(p.sub(pivot)));
        Self {
            shoulder: point(self.shoulder),
            elbow: point(self.elbow),
            wrist: point(self.wrist),
            clavicle_obj: turn.mul(self.clavicle_obj).normalize(),
            upper_obj: turn.mul(self.upper_obj).normalize(),
            fore_obj: turn.mul(self.fore_obj).normalize(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Solution {
    pub upper_local: Quat,
    pub fore_local: Quat,
    #[cfg(test)]
    pub elbow: Vec3,
    pub fore_obj: Quat,
    pub wrist: Vec3,
}

fn unit_rotation(q: Quat) -> Option<Quat> {
    let n2 = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    (n2.is_finite() && n2 > 1e-8).then(|| q.normalize())
}

fn perpendicular(dir: Vec3, hint: Vec3) -> Vec3 {
    let projected = hint.sub(dir.scale(dir.dot(hint)));
    if projected.len_sq() > 1e-8 {
        return projected.normalize();
    }
    let axis = if dir.x.abs() < 0.8 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    dir.cross(axis).normalize()
}

pub(crate) fn swing(from: Vec3, to: Vec3, half_turn_axis: Vec3) -> Quat {
    let axis = from.cross(to);
    let dot = from.dot(to);
    if axis.len_sq() < 1e-12 {
        return if dot < 0.0 {
            Quat::from_axis_angle(half_turn_axis, std::f32::consts::PI)
        } else {
            Quat::IDENTITY
        };
    }
    Quat::from_axis_angle(axis, axis.len_sq().sqrt().atan2(dot))
}

/// The bend hint points toward the elbow. The wrist follows the nearest reachable point,
/// with weight applied to joint rotations so neither segment changes length.
pub(crate) fn solve(arm: Arm, wrist_target: Vec3, bend_hint: Vec3, weight: f32) -> Option<Solution> {
    let clavicle = unit_rotation(arm.clavicle_obj)?;
    let upper = unit_rotation(arm.upper_obj)?;
    let fore = unit_rotation(arm.fore_obj)?;
    let a = arm.elbow.sub(arm.shoulder);
    let b = arm.wrist.sub(arm.elbow);
    let l1 = a.len_sq().sqrt();
    let l2 = b.len_sq().sqrt();
    let reach = wrist_target.sub(arm.shoulder);
    let distance = reach.len_sq().sqrt();
    if !(0.08..=0.70).contains(&l1)
        || !(0.08..=0.70).contains(&l2)
        || !distance.is_finite()
        || !bend_hint.len_sq().is_finite()
        || !weight.is_finite()
    {
        return None;
    }

    let a_dir = a.scale(1.0 / l1);
    let b_dir = b.scale(1.0 / l2);
    let dir = if distance > 1e-6 { reach.normalize() } else { a_dir };
    let d = distance.clamp((l1 - l2).abs().max(1e-5), l1 + l2);
    let along = if d >= l1 + l2 {
        l1
    } else {
        ((d * d + (l1 - l2) * (l1 + l2)) / (2.0 * d)).clamp(-l1, l1)
    };
    let height = ((l1 - along) * (l1 + along)).sqrt();

    // Near extension the measured plane can flip with submillimetre motion.
    // Orient it along the rig's +Z hinge and ease back to that hinge as the arm straightens.
    let hinge = perpendicular(a_dir, fore.rotate_vec(Vec3::new(0.0, 0.0, 1.0)));
    let mut plane = a_dir.cross(b_dir);
    if plane.dot(hinge) < 0.0 {
        plane = plane.scale(-1.0);
    }
    let old_axis = plane
        .add(hinge.scale((0.1 - plane.len_sq().sqrt()).max(0.0)))
        .normalize();
    let pole = if bend_hint.cross(dir).len_sq() > 1e-8 {
        perpendicular(dir, bend_hint)
    } else {
        perpendicular(dir, dir.cross(old_axis))
    };
    let new_axis = pole.cross(dir).normalize();
    let desired_a = dir.scale(along).add(pole.scale(height));
    let desired_b = dir.scale(d).sub(desired_a);
    let new_a_dir = desired_a.normalize();

    // Roll the upper arm along with the elbow plane, keeping flexion at the elbow.
    let aim = swing(a_dir, new_a_dir, old_axis);
    let aimed_axis = aim.rotate_vec(old_axis);
    let roll = new_a_dir
        .dot(aimed_axis.cross(new_axis))
        .atan2(aimed_axis.dot(new_axis));
    let shoulder_delta = Quat::from_axis_angle(new_a_dir, roll).mul(aim).normalize();
    let elbow_delta = swing(shoulder_delta.rotate_vec(b_dir), desired_b.normalize(), new_axis);
    let upper_goal = shoulder_delta.mul(upper);
    let fore_goal = elbow_delta.mul(shoulder_delta).mul(fore);

    let w = weight.clamp(0.0, 1.0);
    let upper_local = clavicle
        .conj()
        .mul(upper)
        .slerp(clavicle.conj().mul(upper_goal), w);
    let fore_local = upper.conj().mul(fore).slerp(upper_goal.conj().mul(fore_goal), w);
    let upper_obj = clavicle.mul(upper_local).normalize();
    let fore_obj = upper_obj.mul(fore_local).normalize();
    let elbow = arm.shoulder.add(upper_obj.rotate_vec(upper.conj().rotate_vec(a)));
    let wrist = elbow.add(fore_obj.rotate_vec(fore.conj().rotate_vec(b)));
    Some(Solution {
        #[cfg(test)]
        elbow,
        upper_local,
        fore_local,
        fore_obj,
        wrist,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    fn arm() -> Arm {
        let shoulder = Vec3::new(0.2, 0.0, 0.5);
        let elbow = shoulder.add(X.scale(0.30));
        Arm {
            shoulder,
            elbow,
            wrist: elbow.add(Y.scale(0.25)),
            clavicle_obj: Quat::from_axis_angle(X, 0.5),
            upper_obj: Quat::IDENTITY,
            fore_obj: Quat::from_axis_angle(Z, FRAC_PI_2),
        }
    }

    #[test]
    fn reaches_target_with_selected_bend_and_hinge() {
        let a = arm();
        let target = a.shoulder.add(Z.scale(0.36));
        for pole in [Y, Y.scale(-1.0)] {
            let s = solve(a, target, pole, 1.0).unwrap();
            let upper = a.clavicle_obj.mul(s.upper_local);
            assert!(upper.rotate_vec(X).dot(pole) > 0.0);
            assert!(s.fore_local.rotate_vec(Z).dist(Z) < 1e-5);
            assert!(s.wrist.dist(target) < 1e-5);
        }
    }

    #[test]
    fn blended_wrist_matches_forward_kinematics_and_zero_preserves_pose() {
        let a = arm();
        let target = a.shoulder.add(Vec3::new(-0.15, 0.3, 0.25));
        for w in [0.0, 0.3, 0.7, 1.0] {
            let s = solve(a, target, X, w).unwrap();
            let upper = a.clavicle_obj.mul(s.upper_local);
            let fore = upper.mul(s.fore_local);
            let elbow = a.shoulder.add(upper.rotate_vec(X.scale(0.30)));
            let wrist = elbow.add(fore.rotate_vec(X.scale(0.25)));
            assert!(wrist.dist(s.wrist) < 1e-5);
            assert!(s.fore_obj.rotate_vec(Y).dist(fore.rotate_vec(Y)) < 1e-5);
            if w == 0.0 {
                assert!(elbow.dist(a.elbow) < 1e-5 && wrist.dist(a.wrist) < 1e-5);
            } else if w == 1.0 {
                assert!(wrist.dist(target) < 1e-5);
            }
        }
    }

    #[test]
    fn straight_arm_handles_collinear_hints_reversal_and_reach_limits() {
        let mut a = arm();
        a.wrist = a.elbow.add(X.scale(0.25));
        a.fore_obj = Quat::IDENTITY;
        for dir in [X, X.scale(-1.0), Z] {
            let s = solve(a, a.shoulder.add(dir), dir, 1.0).unwrap();
            assert!(s.wrist.dist(a.shoulder.add(dir.scale(0.55))) < 1e-5);
        }
        let close = solve(a, a.shoulder, Vec3::ZERO, 1.0).unwrap();
        assert!((close.wrist.dist(a.shoulder) - 0.05).abs() < 1e-5);
    }

    #[test]
    fn crossing_elbow_extension_does_not_flip_the_shoulder() {
        let mut a = arm();
        let target = a.shoulder.add(Z.scale(0.48));
        for flex in [-0.01, 0.0, 0.01] {
            a.fore_obj = Quat::from_axis_angle(Z, flex);
            a.wrist = a.elbow.add(a.fore_obj.rotate_vec(X.scale(0.25)));
            let s = solve(a, target, Y, 1.0).unwrap();
            let upper = a.clavicle_obj.mul(s.upper_local);
            assert!(upper.rotate_vec(Z).dist(X) < 1e-5);
            assert!(s.wrist.dist(target) < 1e-5);
        }
    }

    #[test]
    fn rejects_invalid_runtime_samples() {
        let mut a = arm();
        assert!(solve(a, X.scale(f32::NAN), Y, 1.0).is_none());
        assert!(solve(a, X, Y, f32::NAN).is_none());
        a.wrist = a.elbow;
        assert!(solve(a, X, Y, 1.0).is_none());
    }
}
