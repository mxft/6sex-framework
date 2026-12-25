//! A borrowed view of the current native skeleton update. Never retain slots across frames.
use crate::math::{Quat, Vec3, joaat32};
use crate::rva::{bone_index_from_tag, entity_basis_and_pos, is_valid_ptr, rd, wr};

#[derive(Clone, Copy)]
pub(crate) struct Basis {
    right: Vec3,
    forward: Vec3,
    up: Vec3,
    origin: Vec3,
}

impl Basis {
    pub fn axes(self) -> [Vec3; 4] {
        [self.right, self.forward, self.up, self.origin]
    }

    pub fn read(ped: usize) -> Option<Self> {
        let (r, f, u, origin) = entity_basis_and_pos(ped)?;
        (origin.len_sq().is_finite()
            && r.normalize().cross(f.normalize()).dot(u.normalize()) > 0.97)
            .then(|| Self {
                right: r.normalize(),
                forward: f.normalize(),
                up: u.normalize(),
                origin,
            })
    }

    pub fn world(self, p: Vec3) -> Vec3 {
        self.origin.add(self.world_direction(p))
    }

    pub fn world_direction(self, p: Vec3) -> Vec3 {
        self.right
            .scale(p.x)
            .add(self.forward.scale(p.y))
            .add(self.up.scale(p.z))
    }

    pub fn object(self, p: Vec3) -> Vec3 {
        self.direction(p.sub(self.origin))
    }

    pub fn direction(self, v: Vec3) -> Vec3 {
        Vec3::new(v.dot(self.right), v.dot(self.forward), v.dot(self.up))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Bone(i32);

impl Bone {
    pub fn descends_from(self, skel: usize, ancestor: Bone) -> bool {
        if !is_valid_ptr(skel) {
            return false;
        }
        let Some(count) = (unsafe { rd::<i32>(skel + 0x1D4) }) else {
            return false;
        };
        let Some(split) = (unsafe { rd::<i32>(skel + 0x1D0) }) else {
            return false;
        };
        if !(1..=8192).contains(&count) || !(0..=count).contains(&split) {
            return false;
        }
        let parents = unsafe { rd::<usize>(skel + 0x18) }
            .filter(|&p| is_valid_ptr(p))
            .and_then(|p| unsafe { rd::<usize>(p + 0x40) })
            .unwrap_or(0);
        let extra = unsafe { rd::<usize>(skel + 0x198) }.unwrap_or(0);
        let mut i = self.0;
        for _ in 0..32 {
            if !(0..count).contains(&i) {
                break;
            }
            i = unsafe { crate::skeleton::get_bone_parent(i, split, parents, extra) };
            if i == ancestor.0 && (0..count).contains(&i) {
                return true;
            }
        }
        false
    }

    pub fn resolve(skel: usize, name: &str) -> Option<Self> {
        bone_index_from_tag(skel, joaat32(name)).map(Self)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Offset {
    pub bone: Bone,
    pub translation: Vec3,
    pub scale: Vec3,
}

pub(crate) struct Pose {
    buf: usize,
    n: usize,
    count: i32,
}

impl Pose {
    /// Caller owns the current PoseAndUpdateFused callback for this skeleton.
    pub unsafe fn new(skel: usize) -> Option<Self> {
        let buf = unsafe { rd::<usize>(skel) }?;
        let count = unsafe { rd::<i32>(skel + 0x1D4) }?;
        let n = unsafe { rd::<i32>(skel + 0x1D8) }?;
        (is_valid_ptr(buf) && (1..=8192).contains(&count) && (1..=8192).contains(&n)).then_some(
            Self {
                buf,
                n: n as usize,
                count,
            },
        )
    }

    fn slot(&self, bone: Bone) -> Option<usize> {
        if !(0..self.count).contains(&bone.0) {
            return None;
        }
        let map = self.buf + self.n * 0x60 + 0x30;
        let s = unsafe { rd::<i16>(map + bone.0 as usize * 2) }? as usize;
        (s < self.n).then_some(s)
    }

    fn obj(&self, bone: Bone) -> Option<usize> {
        Some(self.buf + (self.n + 1 + self.slot(bone)?) * 0x30)
    }

    pub fn position(&self, bone: Bone) -> Option<Vec3> {
        let [x, y, z] = unsafe { rd::<[f32; 3]>(self.obj(bone)? + 0x10) }?;
        let p = Vec3::new(x, y, z);
        (p.len_sq() < 100.0).then_some(p)
    }

    pub fn rotation(&self, bone: Bone) -> Option<Quat> {
        self.read_rotation(self.obj(bone)?)
    }

    pub fn local_rotation(&self, bone: Bone) -> Option<Quat> {
        self.read_rotation(self.buf + self.slot(bone)? * 0x30)
    }

    fn read_rotation(&self, address: usize) -> Option<Quat> {
        let [x, y, z, w] = unsafe { rd::<[f32; 4]>(address) }?;
        (0.8..1.2)
            .contains(&(x * x + y * y + z * z + w * w))
            .then(|| Quat::new(x, y, z, w).normalize())
    }

    /// Only the composed matrices keep this displacement. Never feed an offset
    /// back into the next animation sample, even for an unkeyed morph bone.
    pub fn with_offsets<const N: usize>(
        &mut self,
        offsets: [Option<Offset>; N],
        rebuild: impl FnOnce(i32),
    ) -> Option<()> {
        let mut saved = [None; N];
        for (i, offset) in offsets.iter().enumerate() {
            let Some(o) = offset else { continue };
            let addr = self.buf + self.slot(o.bone)? * 0x30;
            if saved[..i].iter().flatten().any(|&(p, _, _)| p == addr)
                || !(0.0..=0.05 * 0.05).contains(&o.translation.len_sq())
                || ![o.scale.x, o.scale.y, o.scale.z]
                    .iter()
                    .all(|v| (0.8..=1.2).contains(v))
            {
                return None;
            }
            let t = unsafe { rd::<[f32; 3]>(addr + 0x10) }?;
            let s = unsafe { rd::<[f32; 3]>(addr + 0x20) }?;
            if !t.iter().all(|x| x.is_finite()) || !s.iter().all(|x| (0.2..=5.).contains(x)) {
                return None;
            }
            saved[i] = Some((addr, t, s));
        }
        if saved.iter().all(Option::is_none) {
            return None;
        }
        for (entry, offset) in saved.iter().zip(offsets) {
            if let (Some((addr, t, s)), Some(o)) = (entry, offset) {
                let d = o.translation;
                unsafe {
                    wr(addr + 0x10, [t[0] + d.x, t[1] + d.y, t[2] + d.z]);
                    wr(
                        addr + 0x20,
                        [s[0] * o.scale.x, s[1] * o.scale.y, s[2] * o.scale.z],
                    );
                }
            }
        }
        rebuild(self.count);
        for (addr, t, s) in saved.into_iter().flatten() {
            unsafe {
                wr(addr + 0x10, t);
                wr(addr + 0x20, s);
            }
        }
        Some(())
    }

    /// Validate the whole chain before writing any joint. Translation and scale remain native.
    pub fn apply<const N: usize>(
        &mut self,
        locals: [Option<(Bone, Quat)>; N],
        optional_from: usize,
    ) -> Option<i32> {
        let mut dst = [usize::MAX; N];
        for (i, entry) in locals.iter().enumerate() {
            let Some((bone, q)) = entry else { continue };
            let slot = self.slot(*bone)?;
            if dst[..i].contains(&slot) {
                if i >= optional_from {
                    continue;
                }
                return None;
            }
            if !(0.99..1.01).contains(&(q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w)) {
                return None;
            }
            dst[i] = slot;
        }
        for (slot, entry) in dst.into_iter().zip(locals) {
            if slot == usize::MAX {
                continue;
            }
            let Some((_, q)) = entry else { continue };
            unsafe { wr(self.buf + slot * 0x30, [q.x, q.y, q.z, q.w]) };
        }
        Some(self.count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_offsets_preserve_morphs_padding_and_unmapped_slots() {
        let mut data = [0f32; 68];
        let buf = data.as_mut_ptr() as usize;
        let mut pose = Pose {
            buf,
            n: 2,
            count: 2,
        };
        data[60] = f32::from_bits(0xffff0001);
        data[16..24].copy_from_slice(&[0.1, 0.2, 0.3, 5., 1.2, 0.9, 1.5, 6.]);
        let before = data.map(f32::to_bits);
        let hit = Offset {
            bone: Bone(0),
            translation: Vec3::new(0.01, 0., 0.),
            scale: Vec3::new(1., 1., 0.95),
        };
        for other in [
            hit,
            Offset {
                bone: Bone(1),
                ..hit
            },
            Offset {
                scale: Vec3::ZERO,
                ..hit
            },
        ] {
            assert!(
                pose.with_offsets([Some(hit), Some(other)], |_| panic!())
                    .is_none()
            );
            assert_eq!(data.map(f32::to_bits), before);
        }
        for _ in 0..100 {
            pose.with_offsets([Some(hit), None], |n| {
                assert_eq!(n, 2);
                assert_eq!(data[16], 0.1 + 0.01);
                assert_eq!(data[22], 1.5 * 0.95);
                assert_eq!((data[19], data[23]), (5., 6.));
            })
            .unwrap();
            assert_eq!(data.map(f32::to_bits), before);
        }
    }

    #[test]
    fn local_override_is_all_or_nothing_and_only_changes_rotations() {
        let mut data = [0u32; 68];
        let buf = data.as_mut_ptr() as usize;
        let mut pose = Pose {
            buf,
            n: 2,
            count: 2,
        };
        let q = Quat::IDENTITY;
        data[60] = 0xffff0001;
        assert!(
            pose.apply([Some((Bone(0), q)), Some((Bone(1), q))], 2)
                .is_none()
        );
        assert_eq!(data[15], 0);
        data[60] = 1;
        data[16] = 1.25f32.to_bits();
        assert_eq!(
            pose.apply(
                [
                    Some((Bone(0), q)),
                    None,
                    Some((Bone(0), Quat::new(1., 0., 0., 0.)))
                ],
                1
            ),
            Some(2)
        );
        assert_eq!(pose.local_rotation(Bone(0)).unwrap().w, 1.);
        assert_eq!(data[15], 1f32.to_bits());
        assert_eq!(data[16], 1.25f32.to_bits());
        assert_eq!(data[3], 0);
    }
}
