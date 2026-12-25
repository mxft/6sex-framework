//! The pose hook supplies one projected surface per confirmed impact. The script
//! pump owns the textures. Body Studio reads only a short-lived identity snapshot.
use crate::{
    hand_mask::{LIFETIME, Shape, Stamp, Strike},
    hand_texture::{self, SIZE, Upload},
    live_mesh::{self, HandprintTriangle, MeshStatus},
    math::Vec3,
    rva::{entity_handle, is_ped_live, is_valid_ptr, rd},
    undress,
};
use std::sync::{
    Mutex, RwLock,
    atomic::{AtomicBool, Ordering},
};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HandprintTarget {
    pub ped: usize,
    pub handler: usize,
    pub handle: u32,
    pub mask: u32,
}

impl HandprintTarget {
    fn live(self) -> bool {
        is_ped_live(self.ped) && entity_handle(self.ped) == Some(self.handle)
    }

    fn handler(self) -> Option<usize> {
        if !self.live() {
            return None;
        }
        unsafe { rd::<usize>(self.ped + 0x28) }.filter(|&v| is_valid_ptr(v))
    }

    fn same_actor(self, other: Self) -> bool {
        self.ped == other.ped && self.handle == other.handle
    }

    pub fn connect() {
        CONNECTED.store(true, Ordering::Release);
    }

    pub fn lookup(ped: usize, handler: usize) -> Option<Self> {
        if !pending() || !crate::spank::marks_enabled() {
            return None;
        }
        let t = TARGETS
            .try_read()
            .ok()?
            .iter()
            .find(|e| {
                (ped == 0 || e.target.ped == ped) && (handler == 0 || e.target.handler == handler)
            })?
            .target;
        if handler == 0 && t.mask != 0 && !hand_texture::valid(t.handle, t.mask) {
            return None;
        }
        Some(t)
    }

    pub fn packed(self) {
        if self.mask != 0
            && let Ok(targets) = TARGETS.try_read()
            && let Some(entry) = targets.iter().find(|e| e.target == self)
        {
            entry.packed.store(true, Ordering::Release);
        }
    }
}

struct Published {
    target: HandprintTarget,
    packed: AtomicBool,
}

static CONNECTED: AtomicBool = AtomicBool::new(false);
static TARGETS: RwLock<Vec<Published>> = RwLock::new(Vec::new());
static ACTIVE: AtomicBool = AtomicBool::new(false);
static FADING: AtomicBool = AtomicBool::new(false);
static UPDATES: AtomicBool = AtomicBool::new(false);

pub fn handprint_target() -> Option<HandprintTarget> {
    HandprintTarget::lookup(0, 0)
}

pub(crate) fn tracking_handle(handler: usize) -> Option<u32> {
    HandprintTarget::lookup(0, handler).map(|t| t.handle)
}

pub fn handprint_packed(handle: u32, mask: u32) {
    if let Some(t) =
        handprint_target().filter(|t| t.handle == handle && mask != 0 && t.mask == mask)
    {
        t.packed();
    }
}

fn publish(targets: &[HandprintTarget]) -> bool {
    if TARGETS.try_read().is_ok_and(|entries| {
        entries.len() == targets.len() && entries.iter().all(|e| targets.contains(&e.target))
    }) {
        return true;
    }
    let Ok(mut entries) = TARGETS.try_write() else {
        return false;
    };
    entries.retain(|e| targets.contains(&e.target));
    for &target in targets {
        if !entries.iter().any(|e| e.target == target) {
            entries.push(Published {
                target,
                packed: AtomicBool::new(false),
            });
        }
    }
    ACTIVE.store(!entries.is_empty(), Ordering::Release);
    true
}

pub(crate) fn pending() -> bool {
    ACTIVE.load(Ordering::Acquire) || FADING.load(Ordering::Acquire)
}

struct Patch {
    target: HandprintTarget,
    at: u64,
    shape: Shape,
    faces: Vec<HandprintTriangle>,
}

static PATCH: Mutex<Option<Patch>> = Mutex::new(None);

pub(crate) fn attach(ped: usize, handle: u32, skel: usize, basis: [Vec3; 4], at: u64, hit: Strike) {
    let actor = HandprintTarget {
        ped,
        handle,
        ..Default::default()
    };
    let Some(handler) = actor.handler() else {
        return;
    };
    let Some(target) = HandprintTarget::lookup(ped, handler).filter(|t| t.same_actor(actor)) else {
        return;
    };
    let Some(faces) = live_mesh::handprint_patch(
        ped,
        handle,
        skel,
        basis,
        hit.center,
        hit.normal,
        hit.fingers,
    ) else {
        tracing::warn!("intimacy[handprint] no connected skin patch handle={handle:#x}");
        return;
    };
    if let Ok(mut patch) = PATCH.try_lock() {
        *patch = Some(Patch {
            target,
            at,
            shape: hit.shape,
            faces,
        });
        UPDATES.store(true, Ordering::Release);
    }
}

struct Canvas {
    owner: HandprintTarget,
    stamps: Vec<Stamp>,
    last: Vec<u8>,
    next: u64,
    missing: Option<u64>,
}

impl Canvas {
    fn append(&mut self, stamp: Stamp) {
        self.stamps
            .retain(|s| stamp.at.saturating_sub(s.at) < LIFETIME);
        self.stamps.push(stamp);
        self.next = 0;
    }

    fn update(&mut self, now: u64, image: &mut [u8], enabled: bool) -> bool {
        if !enabled && !self.stamps.is_empty() {
            self.stamps.clear();
            self.next = 0;
        }
        if self.next > now {
            return true;
        }
        if (enabled || self.last.iter().all(|&a| a == 0)) && !self.owner.live() {
            if now.saturating_sub(*self.missing.get_or_insert(now)) >= 2000 {
                return !hand_texture::retire(self.owner.handle);
            }
            self.next = now + 250;
            return true;
        }
        self.missing = None;
        if self.stamps.is_empty() && self.last.iter().all(|&a| a == 0) {
            self.next = now + 1000;
            return true;
        }
        self.stamps.retain(|s| now.saturating_sub(s.at) < LIFETIME);
        let ramp = self
            .stamps
            .last()
            .is_some_and(|s| now.saturating_sub(s.at) < 500);
        self.next = now
            + if ramp {
                33
            } else if self.stamps.is_empty() {
                1000
            } else {
                250
            };
        image.fill(0);
        for stamp in &self.stamps {
            stamp.blend(now, image);
        }
        if self.last != image
            || (self.owner.mask != 0 && !hand_texture::valid(self.owner.handle, self.owner.mask))
        {
            let result = hand_texture::upload(self.owner.handle, image);
            return self.uploaded(now, image, result);
        }
        true
    }

    fn uploaded(&mut self, now: u64, image: &[u8], result: Upload) -> bool {
        match result {
            Upload::Published(mask) => {
                self.last.copy_from_slice(image);
                self.owner.mask = mask;
            }
            Upload::Busy => self.next = 0,
            Upload::Failed => {
                self.owner.mask = 0;
                self.last.fill(0);
                self.next = now + 2000;
                return !self.stamps.is_empty();
            }
        }
        true
    }
}

#[derive(Default)]
struct Paint {
    canvases: Vec<Canvas>,
    image: Vec<u8>,
}

static PAINT: Mutex<Paint> = Mutex::new(Paint {
    canvases: Vec::new(),
    image: Vec::new(),
});

// Called outside the native lock. A blank texture stays reserved while a live
// character could still have a reference to it in a previously built draw packet.
pub(crate) fn update(now: u64) {
    let enabled = crate::spank::marks_enabled();
    if !enabled && pending() {
        publish(&[]);
    }
    if !UPDATES.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut paint) = PAINT.try_lock() else {
        return;
    };
    let Paint { canvases, image } = &mut *paint;
    let patch = PATCH.try_lock().ok().and_then(|mut p| p.take());
    if let Some(p) = patch.filter(|p| {
        enabled
            && now.saturating_sub(p.at) < LIFETIME
            && p.target.handler() == Some(p.target.handler)
    }) {
        let handle = p.target.handle;
        if let Some(stamp) = Stamp::paint(p.at, p.shape, &p.faces) {
            tracing::info!(
                "intimacy[handprint] handle={handle:#x} pixels={}",
                stamp.pixels.len()
            );
            if let Some(canvas) = canvases.iter_mut().find(|c| c.owner.same_actor(p.target)) {
                canvas.append(stamp);
            } else if !canvases.iter().any(|c| c.owner.handle == handle) {
                canvases.push(Canvas {
                    owner: p.target,
                    stamps: vec![stamp],
                    last: vec![0; SIZE * SIZE],
                    next: 0,
                    missing: None,
                });
            }
        } else {
            tracing::warn!("intimacy[handprint] invalid UV footprint handle={handle:#x}");
        }
    }
    image.resize(SIZE * SIZE, 0);
    canvases.retain_mut(|c| c.update(now, image, enabled));
    FADING.store(
        canvases.iter().any(|c| !c.stamps.is_empty()),
        Ordering::Release,
    );
    if canvases.is_empty()
        && let Ok(p) = PATCH.try_lock()
        && p.is_none()
    {
        UPDATES.store(false, Ordering::Release);
    }
}

#[derive(Default)]
struct Binding {
    target: HandprintTarget,
    next: u64,
    attempts: u8,
    packed: bool,
}
static BINDINGS: Mutex<Vec<Binding>> = Mutex::new(Vec::new());

fn lower(ped: usize) -> Option<undress::Piece> {
    undress::worn_pieces(ped)
        .into_iter()
        .find(|v| v.slot == 0x4492_5bfd && v.item != 0)
}

fn refresh(t: HandprintTarget, piece: undress::Piece) -> Result<(), u8> {
    if t.handler() != Some(t.handler) || undress::is_outfit_in_use(t.ped) {
        return Err(3);
    }
    // Re-submit the identical item and variant to recompose the native skin layers.
    unsafe { undress::apply_contact_outfit_locked(t.ped, &[], &[piece]) }
}

impl Binding {
    fn bind(&mut self, t: HandprintTarget) {
        if self.target == t {
            return;
        }
        // A refresh can itself recreate the draw handler. Only reset the retry
        // budget after a confirmed pack or when starting a new mask.
        if !self.target.same_actor(t) || self.target.mask != t.mask || self.packed {
            self.attempts = 0;
            self.next = 0;
        }
        self.target = t;
        self.packed = false;
    }

    fn should_refresh(&self, status: MeshStatus, current: bool) -> bool {
        match status {
            MeshStatus::Busy | MeshStatus::Unsupported => false,
            MeshStatus::Missing if current => true,
            _ => self.target.mask != 0 && !self.packed,
        }
    }

    fn pump(&mut self, now: u64, current: bool) {
        let t = self.target;
        if !self.packed
            && t.mask != 0
            && let Ok(entries) = TARGETS.try_read()
            && entries
                .iter()
                .any(|e| e.target == t && e.packed.load(Ordering::Acquire))
        {
            self.packed = true;
            self.attempts = 0;
            tracing::info!(
                "intimacy[handprint] native layer packed handle={:#x} mask={}",
                t.handle,
                t.mask
            );
        }
        if self.next > now || self.attempts >= 3 || (!current && self.packed) {
            return;
        }
        self.next = now + 300;
        let Some(piece) = lower(t.ped) else {
            self.next = now + 1200;
            return;
        };
        let status = live_mesh::handprint_status(t.handler, t.handle, piece.item);
        if !self.should_refresh(status, current) {
            return;
        }
        let result = refresh(t, piece);
        if result != Err(3) {
            self.attempts += 1;
            self.next = now + 1200;
            tracing::info!(
                "intimacy[handprint] recompose item={:#x} mask={} attempt={} result={result:?}",
                piece.item,
                t.mask,
                self.attempts
            );
        }
    }
}

fn targets_for(
    actor: Option<(usize, u32)>,
    fading: impl Iterator<Item = HandprintTarget>,
    mut handler: impl FnMut(HandprintTarget) -> Option<usize>,
) -> Vec<HandprintTarget> {
    let mut targets = Vec::new();
    if let Some((ped, handle)) = actor {
        targets.push(HandprintTarget {
            ped,
            handle,
            ..Default::default()
        });
    }
    for owner in fading {
        if let Some(t) = targets.iter_mut().find(|t| t.same_actor(owner)) {
            t.mask = owner.mask;
        } else {
            targets.push(owner);
        }
    }
    targets.retain_mut(|t| {
        let Some(current) = handler(*t) else {
            return false;
        };
        t.handler = current;
        true
    });
    targets
}

pub(crate) fn pump_locked(now: u64, actor: Option<(usize, u32)>) {
    if !CONNECTED.load(Ordering::Acquire) || !crate::spank::marks_enabled() {
        return;
    }
    let Ok(paint) = PAINT.try_lock() else { return };
    let targets = targets_for(
        actor,
        paint
            .canvases
            .iter()
            .filter(|c| !c.stamps.is_empty() && c.owner.mask != 0)
            .map(|c| c.owner),
        HandprintTarget::handler,
    );
    drop(paint);
    let Ok(mut bindings) = BINDINGS.try_lock() else {
        return;
    };
    if !publish(&targets) {
        return;
    }
    bindings.retain(|b| targets.iter().any(|t| b.target.same_actor(*t)));
    for t in targets {
        let pos = bindings
            .iter()
            .position(|b| b.target.same_actor(t))
            .unwrap_or_else(|| {
                bindings.push(Binding::default());
                bindings.len() - 1
            });
        let binding = &mut bindings[pos];
        binding.bind(t);
        binding.pump(now, actor == Some((t.ped, t.handle)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: HandprintTarget = HandprintTarget {
        ped: 0x10000,
        handler: 0x20000,
        handle: 0x460005,
        mask: 7,
    };

    #[test]
    fn failed_descriptor_is_unpublished_but_busy_upload_retries_the_blank() {
        let mut c = Canvas {
            owner: A,
            stamps: Vec::new(),
            last: vec![73],
            next: 1000,
            missing: None,
        };
        assert!(c.uploaded(12, &[0], Upload::Busy));
        assert_eq!((c.next, c.owner.mask, c.last[0]), (0, 7, 73));
        assert!(!c.uploaded(15, &[0], Upload::Failed));
        assert_eq!((c.owner.mask, c.last[0]), (0, 0));
        assert!(c.uploaded(2015, &[81], Upload::Published(13)));
        assert_eq!((c.owner.mask, c.last[0]), (13, 81));
    }

    #[test]
    fn fading_targets_survive_another_dance_and_rebind_after_streaming() {
        let b = HandprintTarget {
            ped: 0x30000,
            handler: 0x40000,
            handle: 0x460006,
            mask: 8,
        };
        let active = Some((b.ped, b.handle));
        assert_eq!(
            targets_for(active, [A, b].into_iter(), |t| Some(if t.ped == A.ped {
                0x50000
            } else {
                b.handler
            })),
            [
                b,
                HandprintTarget {
                    handler: 0x50000,
                    ..A
                }
            ]
        );
        assert_eq!(
            targets_for(None, [A, b].into_iter(), |t| (t.handle == b.handle)
                .then_some(t.handler)),
            [b]
        );
        let reused = targets_for(Some((A.ped, 0x860005)), [A].into_iter(), |t| {
            (t.handle != A.handle).then_some(A.handler)
        });
        assert_eq!(reused.len(), 1);
        assert_eq!(reused[0].mask, 0);
    }

    #[test]
    fn acknowledgments_are_scoped_to_the_published_actor_handler_and_mask() {
        assert_eq!(size_of::<HandprintTarget>(), 24);
        assert!(publish(&[A]));
        for stale in [
            HandprintTarget {
                handle: 0x860005,
                ..A
            },
            HandprintTarget {
                handler: 0x30000,
                ..A
            },
            HandprintTarget { mask: 0, ..A },
        ] {
            stale.packed();
        }
        assert!(!TARGETS.read().unwrap()[0].packed.load(Ordering::Acquire));
        A.packed();
        assert!(TARGETS.read().unwrap()[0].packed.load(Ordering::Acquire));
        assert!(publish(&[HandprintTarget {
            handler: 0x50000,
            ..A
        }]));
        A.packed();
        assert!(!TARGETS.read().unwrap()[0].packed.load(Ordering::Acquire));
        assert!(publish(&[]));
    }

    #[test]
    fn only_missing_mesh_or_unpacked_mask_needs_recomposition() {
        let mut b = Binding::default();
        b.bind(HandprintTarget { mask: 0, ..A });
        assert!(b.should_refresh(MeshStatus::Missing, true));
        assert!(!b.should_refresh(MeshStatus::Ready, true));
        b.bind(A);
        assert!(!b.should_refresh(MeshStatus::Busy, true));
        assert!(!b.should_refresh(MeshStatus::Unsupported, true));
        assert!(b.should_refresh(MeshStatus::Ready, false));
        b.packed = true;
        assert!(!b.should_refresh(MeshStatus::Missing, false));
        b.attempts = 3;
        b.bind(HandprintTarget {
            handler: 0x50000,
            ..A
        });
        assert_eq!(b.attempts, 0);
        assert!(b.should_refresh(MeshStatus::Ready, false));
        b.attempts = 3;
        b.bind(A);
        assert_eq!(b.attempts, 3);
    }
}
