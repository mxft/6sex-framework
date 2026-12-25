use crate::{camera, math::Vec3, rva};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::{
    Foundation::RECT,
    System::LibraryLoader::{GetModuleHandleExA, GetProcAddress},
    UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow},
};

#[derive(Clone, Copy)]
struct Sample {
    head: Vec3,
    at: u64,
}

// Only the script barrier reads the actor and queries physics. The camera gets
// a copied world point, never a ped pointer or the native lock.
static SAMPLE: Mutex<Option<Sample>> = Mutex::new(None);

pub(super) fn clear() {
    if let Ok(mut sample) = SAMPLE.lock() {
        *sample = None;
    }
}

pub(super) fn update(ped: usize, now: u64) {
    let point = visible_head(ped);
    if let Ok(mut sample) = SAMPLE.lock() {
        *sample = point.map(|head| Sample { head, at: now });
    }
}

fn visible_head(ped: usize) -> Option<Vec3> {
    let cam = camera::live_camera()?;
    if !rva::entity_is_visible(ped) || rva::is_game_paused() {
        return None;
    }
    let head = rva::entity_bone_world_pos(ped, camera::SKEL_HEAD)?;
    if !(0.0..=2.0).contains(&head.dist(rva::entity_world_pos(ped)?))
        || cam.fwd.dot(head.sub(cam.pos)) <= cam.near_clip
    {
        return None;
    }
    // Ignore passing pedestrians so the marker stays useful on a busy floor.
    if rva::probe_world_ray(cam.pos, head, rva::WORLD_PROBE_FLAGS_MAP_AND_PROPS)
        .is_some_and(|hit| hit.dist(head) > 0.06)
    {
        return None;
    }
    Some(head)
}

fn placement(cam: &camera::LiveCamera, head: Vec3, w: f32, h: f32) -> Option<[f32; 4]> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let aspect = 16.0 / 9.0;
    let (x, y, depth) = cam.project_world_ndc(head.add(Vec3::new(0.0, 0.0, 0.24)), aspect)?;
    let height = h.min(w / aspect);
    let width = height * aspect;
    let size = (height * (0.038 - depth * 0.001).clamp(0.023, 0.035)).max(15.0);
    // ViceHook covers the entire client, including LARP's letterboxing.
    if !(x.abs() + size / width <= 1.0 && y.abs() <= 1.0 && y + 2.0 * size / height <= 1.0) {
        return None;
    }
    Some([
        0.5 + (x * width - size) / (2.0 * w),
        0.5 - (y * height * 0.5 + size) / h,
        size / w,
        size / h,
    ])
}

const SIDE: usize = 64;

fn pixels() -> [u32; SIDE * SIDE] {
    std::array::from_fn(|i| {
        let u = (i % SIDE) as f32 + 0.5;
        let v = (i / SIDE) as f32 + 0.5;
        let x = (u - 32.0).abs();
        let y = v - 21.5;
        // Two semicircles meet the straight sides at their common tangents.
        let d = if y > x - 11.0 {
            (x + y - 11.0) * std::f32::consts::FRAC_1_SQRT_2 - 15.0
        } else {
            (x - 11.0).hypot(y) - 15.0
        };
        let fill = (0.5 - d).clamp(0.0, 1.0);
        let alpha = (4.0 - d).clamp(0.0, 1.0);
        let channel =
            |edge: f32, color: f32| ((edge + fill * (color - edge)) * alpha).round() as u32;
        let t = (v / 54.0).min(1.0);
        ((255.0 * alpha).round() as u32) << 24
            | channel(42.0, 255.0) << 16
            | channel(13.0, 140.0 - 92.0 * t) << 8
            | channel(36.0, 193.0 - 63.0 * t)
    })
}

type DrawImage = unsafe extern "system" fn(i32, f32, f32, f32, f32, f32);

struct Heart {
    texture: i32,
    draw: DrawImage,
}

fn load() -> Option<Heart> {
    // Hold a reference to the already loaded ViceHook for the lifetime of the cached drawing API.
    unsafe {
        let mut module = std::ptr::null_mut();
        if GetModuleHandleExA(0, c"ViceHook.dll".as_ptr().cast(), &mut module) == 0 {
            return None;
        }
        let create: unsafe extern "system" fn(*const u32, i32, i32) -> i32 = std::mem::transmute(
            GetProcAddress(module, c"createTextureFromPixels".as_ptr().cast())?,
        );
        let draw: DrawImage =
            std::mem::transmute(GetProcAddress(module, c"drawImage".as_ptr().cast())?);
        let texture = create(pixels().as_ptr(), SIDE as i32, SIDE as i32);
        (texture >= 0).then_some(Heart { texture, draw })
    }
}

fn opacity(age: u64) -> f32 {
    // Walk-away and expiry stop refreshing the sample. Focus clears it immediately.
    (1.0 - age.saturating_sub(75) as f32 / 220.0).max(0.0)
}

pub(super) fn draw() {
    let Some(sample) = SAMPLE.try_lock().ok().and_then(|s| *s) else {
        return;
    };
    let alpha = opacity(crate::now_ms().saturating_sub(sample.at));
    if alpha == 0.0
        || !crate::game_is_foreground()
        || rva::is_game_paused()
        || crate::is_scene_active()
    {
        return;
    }
    let Some(cam) = camera::live_camera() else {
        return;
    };
    let mut rect = RECT::default();
    if unsafe { GetClientRect(GetForegroundWindow(), &mut rect) } == 0 {
        return;
    }
    let Some([x, y, w, h]) = placement(&cam, sample.head, rect.right as f32, rect.bottom as f32)
    else {
        return;
    };
    static HEART: OnceLock<Option<Heart>> = OnceLock::new();
    if let Some(icon) = HEART.get_or_init(|| {
        let icon = load();
        tracing::info!(
            "intimacy/ambient: ViceHook heart available={}",
            icon.is_some()
        );
        icon
    }) {
        unsafe { (icon.draw)(icon.texture, x, y, w, h, alpha) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heart_tracks_the_picture_and_expires() {
        let cam = camera::LiveCamera {
            pos: Vec3::ZERO,
            fwd: Vec3::new(0., 1., 0.),
            right: Vec3::new(1., 0., 0.),
            up: Vec3::new(0., 0., 1.),
            fov_deg: 60.,
            near_clip: 0.08,
            valid: true,
        };
        for (w, h) in [(1280., 720.), (1024., 768.), (2560., 1080.)] {
            let [x, y, dx, dy] = placement(&cam, Vec3::new(0., 3., 0.), w, h).unwrap();
            assert!((x + dx / 2.0 - 0.5).abs() < 1e-5 && y + dy < 0.5);
            assert!((dx * w - dy * h).abs() < 1e-4);
            for p in [
                Vec3::new(0., -3., 0.),
                Vec3::new(5., 1., 0.),
                Vec3::new(f32::NAN, 1., 0.),
            ] {
                assert!(placement(&cam, p, w, h).is_none());
            }
        }
        assert!(opacity(20) == 1.0 && opacity(145) > opacity(245) && opacity(300) == 0.0);
    }
}
