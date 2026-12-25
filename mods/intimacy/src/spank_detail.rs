use crate::math::{Quat, Vec3};
use crate::pose::{Bone, Pose};

const X: Vec3 = Vec3::new(1., 0., 0.);
const Z: Vec3 = Vec3::new(0., 0., 1.);
const HELPERS: [&str; 12] = [
    "RB_R_Shoulder01",
    "RB_R_Shoulder02",
    "RB_R_Shoulder03",
    "MH_R_ElbowUpper",
    "MH_R_ElbowCrease",
    "MH_R_ElbowLower",
    "MH_R_OuterElbow",
    "MH_R_InnerElbow",
    "RB_R_Wrist03",
    "RB_R_Wrist02",
    "RB_R_Wrist01",
    "MH_R_Wrist",
];

#[derive(Clone, Copy)]
pub(crate) struct DetailRig([Option<Bone>; 12]);

impl DetailRig {
    pub(crate) fn resolve(skel: usize) -> Self {
        let bone = |name| Bone::resolve(skel, name);
        let (Some(upper), Some(fore), Some(hand)) = (
            bone("SKEL_R_UpperArm"),
            bone("SKEL_R_Forearm"),
            bone("SKEL_R_Hand"),
        ) else {
            return Self([None; 12]);
        };
        let helpers = HELPERS.map(bone);
        Self(std::array::from_fn(|i| {
            let b = helpers[i]?;
            let root = if i < 8 { upper } else { fore };
            if [upper, fore, hand].contains(&b)
                || helpers[..i].contains(&Some(b))
                || helpers[i + 1..].contains(&Some(b))
                || !b.descends_from(skel, root)
                || hand.descends_from(skel, b)
            {
                return None;
            }
            Some(b)
        }))
    }

    pub(crate) fn locals(
        &self,
        pose: &Pose,
        upper_delta: Quat,
        fore_delta: Quat,
        hand_delta: Quat,
    ) -> [Option<(Bone, Quat)>; 12] {
        let deltas = helper_deltas(upper_delta, fore_delta, hand_delta);
        std::array::from_fn(|i| {
            let b = self.0[i]?;
            let d = deltas[i];
            if d.x == 0. && d.y == 0. && d.z == 0. {
                return None;
            }
            Some((b, pose.local_rotation(b)?.mul(d).normalize()))
        })
    }
}

// Fractional twists of the two equivalent quaternion signs diverge at a half turn.
// Fade out only that joint's correction as the shortest arc becomes ambiguous.
fn shortest_delta(q: Quat) -> Quat {
    let norm = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    if !(0.99..1.01).contains(&norm) {
        return Quat::IDENTITY;
    }
    if q.w >= 0.25 {
        return q;
    }
    if q.w <= -0.25 {
        return Quat::new(-q.x, -q.y, -q.z, -q.w);
    }
    let t = q.w.abs() / 0.25;
    Quat::IDENTITY.slerp(q, t * t * (3. - 2. * t))
}

// Match the roll and volume weights in skeleton::apply_limb_helpers, relative to
// the live pose so native helper rotations and all translations survive the blend.
fn helper_deltas(upper: Quat, fore: Quat, hand: Quat) -> [Quat; 12] {
    let upper = shortest_delta(upper);
    let fore = shortest_delta(fore);
    let hand = shortest_delta(hand);
    let roll = (2. * upper.x.atan2(upper.w)).clamp(-2.35, 2.35);
    let twist = Quat::from_axis_angle(X, roll);
    let swing = upper.mul(twist.conj());
    let deltoid = twist
        .conj()
        .mul(Quat::IDENTITY.slerp(swing.conj(), 0.18))
        .mul(twist);
    let elbow = 2. * fore.z.atan2(fore.w);
    let wrist = 2. * hand.x.atan2(hand.w);
    let outer = Quat::from_axis_angle(Z, -0.45 * elbow);
    [
        deltoid.mul(Quat::from_axis_angle(X, -0.75 * roll)),
        Quat::from_axis_angle(X, -0.50 * roll),
        Quat::from_axis_angle(X, -0.25 * roll),
        Quat::from_axis_angle(Z, 0.45 * elbow),
        Quat::from_axis_angle(Z, 0.50 * elbow),
        Quat::from_axis_angle(Z, -0.38 * elbow),
        outer,
        outer,
        Quat::from_axis_angle(X, 0.25 * wrist),
        Quat::from_axis_angle(X, 0.50 * wrist),
        Quat::from_axis_angle(X, 0.75 * wrist),
        Quat::IDENTITY.slerp(hand, 0.50),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Quat, b: Quat) {
        let diff = a.conj().mul(b);
        assert!(
            diff.x.abs() + diff.y.abs() + diff.z.abs() < 1e-5,
            "{a:?} vs {b:?}"
        );
    }

    #[test]
    fn helper_weights_follow_local_twist_and_signed_flexion() {
        let deltas = helper_deltas(
            Quat::from_axis_angle(X, 1.),
            Quat::from_axis_angle(Z, -1.),
            Quat::from_axis_angle(X, 1.),
        );
        let angles = [
            -0.75, -0.50, -0.25, -0.45, -0.50, 0.38, 0.45, 0.45, 0.25, 0.50, 0.75, 0.50,
        ];
        for (i, angle) in angles.into_iter().enumerate() {
            let axis = if (3..8).contains(&i) { Z } else { X };
            near(deltas[i], Quat::from_axis_angle(axis, angle));
        }
    }

    #[test]
    fn pure_swing_only_drives_deltoid_and_wrist_volume() {
        let swing = Quat::from_axis_angle(Z, 1.);
        let mut expected = [Quat::IDENTITY; 12];
        expected[0] = Quat::from_axis_angle(Z, -0.18);
        expected[11] = Quat::from_axis_angle(Z, 0.50);
        for (a, b) in helper_deltas(swing, Quat::IDENTITY, swing)
            .into_iter()
            .zip(expected)
        {
            near(a, b);
        }
    }

    #[test]
    fn sign_flips_and_half_turns_do_not_snap_the_helpers() {
        let q = Quat::from_axis_angle(Vec3::new(1., 2., 3.), 1.3);
        let neg = Quat::new(-q.x, -q.y, -q.z, -q.w);
        for (a, b) in helper_deltas(q, q, q)
            .into_iter()
            .zip(helper_deltas(neg, neg, neg))
        {
            near(a, b);
        }
        for offset in [-0.0001, 0., 0.0001] {
            let turn = Quat::from_axis_angle(X, std::f32::consts::PI + offset);
            for d in helper_deltas(turn, turn, turn) {
                near(d, Quat::IDENTITY);
            }
        }
    }
}
