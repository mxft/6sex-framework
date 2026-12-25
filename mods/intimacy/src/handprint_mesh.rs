//! Project a contact once, in the lower body's skin-overlay coordinates.
use super::{CATS, SOURCES, bind_pose, is_valid_ptr, posed_points, ptr, rd, read, u16at, u32at};
use crate::math::Vec3;
use crate::mesh_contact::{Frame, SurfaceId};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub(crate) struct HandprintTriangle {
    pub(crate) uv: [[f32; 2]; 3],
    pub(crate) xy: [[f32; 2]; 3],
}

pub(super) fn overlay_uv(vb: &[u8], count: usize) -> Option<Vec<[f32; 2]>> {
    // The overlay UVs are stream 14 on the retail fr1 body. Stream 3 is
    // albedo and stream 4 has additional islands outside the unit square.
    let stream = u32at(vb, 14 * 4)?;
    let start = (stream >> 8) as usize * 2;
    if stream as u8 != 0x28 || start < 96 {
        return None;
    }
    let bytes = vb.get(start..start.checked_add(count.checked_mul(4)?)?)?;
    bytes
        .chunks_exact(4)
        .map(|p| {
            Some([
                u16at(p, 0)? as i16 as f32 / 8192.,
                u16at(p, 2)? as i16 as f32 / 8192.,
            ])
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MeshStatus {
    Busy,
    Missing,
    Unsupported,
    Ready,
}

pub(crate) fn handprint_status(handler: usize, handle: u32, item: u32) -> MeshStatus {
    let Ok(sources) = SOURCES.try_lock() else {
        return MeshStatus::Busy;
    };
    match sources
        .iter()
        .find(|s| s.part == 2 && s.handler == handler && s.owner == Some(handle) && s.item == item)
    {
        None => MeshStatus::Missing,
        Some(s) if s.overlay_uv.is_some() => MeshStatus::Ready,
        Some(_) => MeshStatus::Unsupported,
    }
}

fn lower_item(handler: usize) -> Option<u32> {
    let components = ptr(handler + 0x150)?;
    let count = u32::from_le_bytes(read(components + 0x1c)?) as usize;
    if !(1..=512).contains(&count) {
        return None;
    }
    let entries = ptr(components + 0x20)?;
    for i in 0..count {
        let entry = read::<16>(entries + i * 0x110 + 0x10)?;
        if u32at(&entry, 12)? == CATS[2] {
            return u32at(&entry, 0);
        }
    }
    None
}

/// Call only during the dancer's fused callback with a valid ped and skeleton.
/// Keep this sample independent of the paired scene's rig and posed caches.
pub(crate) fn handprint_patch(
    ped: usize,
    handle: u32,
    skel: usize,
    mut basis: [Vec3; 4],
    center: Vec3,
    normal: Vec3,
    fingers: Vec3,
) -> Option<Vec<HandprintTriangle>> {
    if !is_valid_ptr(ped) || !is_valid_ptr(skel) {
        return None;
    }
    let handler = ptr(ped + 0x28)?;
    let item = lower_item(handler)?;
    let src = SOURCES
        .try_lock()
        .ok()?
        .iter()
        .find(|s| s.part == 2 && s.handler == handler && s.owner == Some(handle) && s.item == item)
        .cloned()?;
    let uv = src.overlay_uv.as_deref()?;
    let buf = unsafe { rd::<usize>(skel) }?;
    let total = unsafe { rd::<i32>(skel + 0x1d4) }? as usize;
    let slots = unsafe { rd::<i32>(skel + 0x1d8) }? as usize;
    if !is_valid_ptr(buf) || !(1..=8192).contains(&total) || !(1..=total).contains(&slots) {
        return None;
    }
    let mut indices = vec![None; src.palette.len()];
    let bind = bind_pose(skel, total, |index, record| {
        // Full bone tag, stored in the fourth lane of the bind translation.
        if let Some(tag) = unsafe { rd::<u32>(record + 0x1c) }
            && let Ok(i) = src.palette.binary_search(&tag)
        {
            indices[i].get_or_insert(index);
        }
    })?;
    let obj = buf + (slots + 1) * 0x30;
    let remap = obj + slots * 0x30;
    basis[3] = basis[3].sub(center);
    let (points, valid, joints) = posed_points(&src, &indices, &bind, slots, obj, remap, basis);
    let frame = Frame {
        id: SurfaceId {
            actor: ped as u64,
            part: 2,
            drawable: item as u64,
            topology_generation: src.serial,
        },
        points: &points,
        uv,
        triangles: &src.tris,
    };
    let patch = project(&frame, normal, fingers);
    tracing::info!(
        "intimacy[handprint] item={item:#x} joints={joints}/{} vertices={valid}/{} faces={}",
        indices.len(),
        points.len(),
        patch.as_ref().map_or(0, Vec::len)
    );
    patch
}

fn unit(v: Vec3) -> Option<Vec3> {
    let n = v.len_sq();
    (n.is_finite() && n > 1e-12).then(|| v.scale(n.sqrt().recip()))
}

fn project(frame: &Frame<'_>, normal: Vec3, fingers: Vec3) -> Option<Vec<HandprintTriangle>> {
    let n = unit(normal)?;
    let x = unit(fingers.cross(n))?;
    let y = n.cross(x);
    let hit = frame.intersect(n.scale(0.10), n.scale(-0.10))?;
    let (origin, _) = hit.sample(frame)?;
    let [a, b, c] = hit.indices.map(|i| frame.points[i as usize]);
    let face_normal = unit(b.sub(a).cross(c.sub(a)))?;
    let sign = face_normal.dot(n).signum();
    let mut candidates = Vec::new();
    let mut links = HashMap::<[i32; 3], Vec<usize>>::new();
    let mut seed = None;
    for (face, &idx) in frame.triangles.iter().enumerate() {
        let p = idx.map(|i| frame.points[i as usize].sub(origin));
        if p.iter()
            .any(|v| !v.len_sq().is_finite() || v.dot(n).abs() > 0.125)
        {
            continue;
        }
        let cross = p[1].sub(p[0]).cross(p[2].sub(p[0]));
        if cross.dot(n) * sign <= 0. {
            continue;
        }
        let xy = p.map(|v| [v.dot(x), v.dot(y)]);
        if [0.10, 0.16].into_iter().enumerate().any(|(axis, limit)| {
            xy.iter().all(|v| v[axis] < -limit) || xy.iter().all(|v| v[axis] > limit)
        }) {
            continue;
        }
        let uv = idx.map(|i| frame.uv[i as usize]);
        if uv.iter().flatten().any(|t| !(-0.01..=1.01).contains(t)) {
            continue;
        }
        // Meshlets duplicate vertices. Weld by sub-millimetre position to
        // follow surface seams, but never project onto a separate layer.
        let keys = p.map(|v| [v.x, v.y, v.z].map(|a| (a * 10_000.).round() as i32));
        for key in keys {
            links.entry(key).or_default().push(candidates.len());
        }
        if face == hit.face {
            seed = Some(candidates.len());
        }
        candidates.push(Some((HandprintTriangle { uv, xy }, keys)));
    }
    let mut stack = vec![seed?];
    let mut result = Vec::new();
    while let Some(i) = stack.pop() {
        let Some((tri, keys)) = candidates[i].take() else {
            continue;
        };
        result.push(tri);
        for key in keys {
            if let Some(neighbors) = links.remove(&key) {
                stack.extend(neighbors);
            }
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_stream_is_independent_of_albedo_and_other_uvs() {
        let mut vb = [0u8; 144];
        vb[56..60].copy_from_slice(&((64u32 << 8) | 0x28).to_le_bytes());
        vb[128..130].copy_from_slice(&1085i16.to_le_bytes());
        vb[130..132].copy_from_slice(&971i16.to_le_bytes());
        assert_eq!(
            overlay_uv(&vb, 1).unwrap()[0],
            [1085. / 8192., 971. / 8192.]
        );
        assert!(overlay_uv(&vb[..131], 1).is_none());
        vb[56] = 0;
        assert!(overlay_uv(&vb, 1).is_none());
    }
    #[test]
    fn projection_keeps_hand_orientation_and_only_connected_skin() {
        let a = Vec3::new(-0.04, -0.04, 0.);
        let b = Vec3::new(0.06, -0.04, 0.);
        let c = Vec3::new(-0.04, 0.06, 0.);
        let d = Vec3::new(0.06, 0.06, 0.);
        let shift = Vec3::new(0., 0., -0.02);
        let frame = Frame {
            id: SurfaceId {
                actor: 1,
                part: 2,
                drawable: 2,
                topology_generation: 1,
            },
            points: &[a, b, c, b, d, c, a.add(shift), b.add(shift), c.add(shift)],
            uv: &[
                [0.1, 0.1],
                [0.2, 0.1],
                [0.1, 0.2],
                [0.2, 0.1],
                [0.2, 0.2],
                [0.1, 0.2],
                [0.7, 0.7],
                [0.8, 0.7],
                [0.7, 0.8],
            ],
            triangles: &[[0, 1, 2], [3, 4, 5], [6, 7, 8]],
        };
        let n = Vec3::new(0., 0., 1.);
        let patch = project(&frame, n, Vec3::new(0., 1., 0.)).unwrap();
        assert_eq!(patch.len(), 2);
        assert!(patch.iter().flat_map(|t| t.uv.iter()).all(|uv| uv[0] < 0.3));
        let [x, y] = patch[0].xy[1];
        assert!((x - 0.06).abs() < 1e-6 && (y + 0.04).abs() < 1e-6);
        assert!(project(&frame, n, n).is_none());
    }
}
