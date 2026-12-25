//! Copy the depth plane while the title still owns its command list. Never
//! retain a game depth resource across Present (it can already be aliased).
use super::*;
use std::sync::Arc;
use windows::Win32::Graphics::Direct3D12 as d;

static LEGACY: AtomicUsize = AtomicUsize::new(0);
static ENHANCED: AtomicUsize = AtomicUsize::new(0);
static EXECUTE: AtomicUsize = AtomicUsize::new(0);
static CAPTURING: AtomicBool = AtomicBool::new(false);
static MIN_SERIAL: AtomicUsize = AtomicUsize::new(1);
static DEVICE: AtomicUsize = AtomicUsize::new(0);
static OUTPUT: AtomicUsize = AtomicUsize::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);
static POOL: Mutex<Vec<Slot>> = Mutex::new(Vec::new());
static SERIAL: AtomicUsize = AtomicUsize::new(1);

pub(super) struct Snapshot {
    image: d::ID3D12Resource,
    width: u32,
    height: u32,
    view: u32,
    device: usize,
}

struct Slot {
    tex: Arc<Snapshot>,
    fence: d::ID3D12Fence,
    value: u64,
    recording: usize,
    queue: usize,
    serial: usize,
    stamp: u64,
}

impl Slot {
    fn complete(&self) -> bool {
        self.recording == 0 && unsafe { self.fence.GetCompletedValue() } >= self.value
    }
}

pub(super) fn latest(queue: &ID3D12CommandQueue) -> Option<Arc<Snapshot>> {
    let now = crate::now_ms();
    let pool = POOL.try_lock().ok()?;
    let eligible = pool.iter().filter(|s| {
        s.tex.device == DEVICE.load(Ordering::Acquire)
            && s.serial >= MIN_SERIAL.load(Ordering::Acquire)
            && s.recording == 0
            && now.saturating_sub(s.stamp) < 150
            && (s.queue == queue.as_raw() as usize || s.complete())
    });
    // Prefer the main pass over later half-resolution reflections.
    let newest = eligible.clone().map(|s| s.stamp).max()?;
    let found = eligible
        .filter(|s| newest.saturating_sub(s.stamp) < 40)
        .max_by_key(|s| (s.tex.width, s.serial))?;
    Some(found.tex.clone())
}

pub(super) fn set_capture(on: bool) {
    if CAPTURING.load(Ordering::Relaxed) != on {
        CAPTURING.store(on, Ordering::Release);
        if !on {
            MIN_SERIAL.store(SERIAL.load(Ordering::Acquire), Ordering::Release);
        }
    }
}

fn active() -> bool {
    CAPTURING.load(Ordering::Relaxed) && DEVICE.load(Ordering::Relaxed) != 0
}

pub(super) fn install(r: &D3D12OcumRenderer) -> Result<(), String> {
    unsafe {
        let cl =
            d::ID3D12GraphicsCommandList::from_raw_borrowed(&r.cmd_list).ok_or("missing list")?;
        let table = *(r.cmd_list as *const *mut usize);
        let queue = *(r.queue.as_raw() as *const *mut usize);
        patch_vtable_slot(queue, 10, submit as *const () as usize, &EXECUTE)?;
        patch_vtable_slot(table, 26, legacy as *const () as usize, &LEGACY)?;
        if let Ok(v7) = cl.cast::<d::ID3D12GraphicsCommandList7>() {
            let extended = *(v7.as_raw() as *const *mut usize);
            let slot = std::mem::offset_of!(d::ID3D12GraphicsCommandList7_Vtbl, Barrier)
                / size_of::<usize>();
            patch_vtable_slot(extended, slot, enhanced as *const () as usize, &ENHANCED)?;
        }
    }
    MIN_SERIAL.store(SERIAL.load(Ordering::Acquire), Ordering::Release);
    OUTPUT.store(
        ((r.width as usize) << 32) | r.height as usize,
        Ordering::Release,
    );
    DEVICE.store(r.device as usize, Ordering::Release);
    Ok(())
}

// The presenting queue may be a different queue with frame generation. A
// recorded copy becomes eligible only once submitted, and on another queue
// only after its fence completes. The overlay never waits for a new frame.
unsafe extern "system" fn submit(q: *mut c_void, n: u32, lists: *const *mut c_void) {
    let original: FnExecuteCommandLists =
        unsafe { std::mem::transmute(EXECUTE.load(Ordering::Acquire)) };
    if n == 0 || lists.is_null() || !PENDING.load(Ordering::Acquire) {
        return unsafe { original(q, n, lists) };
    }
    let ids = unsafe { std::slice::from_raw_parts(lists, n as usize) };
    let mut submitted = Vec::new();
    if let Ok(mut pool) = POOL.lock() {
        for &id in ids {
            for s in pool
                .iter_mut()
                .filter(|s| s.recording == id as usize && !id.is_null())
            {
                s.recording = usize::MAX;
                s.value += 1;
                submitted.push((s.fence.clone(), s.value));
            }
        }
        PENDING.store(
            pool.iter()
                .any(|s| s.recording != 0 && s.recording != usize::MAX),
            Ordering::Release,
        );
    }
    unsafe { original(q, n, lists) };
    for (fence, value) in submitted {
        if unsafe { queue_signal(q, fence.as_raw(), value) } >= 0
            && let Ok(mut pool) = POOL.lock()
            && let Some(s) = pool.iter_mut().find(|s| s.fence == fence)
        {
            s.queue = q as usize;
            s.stamp = crate::now_ms();
            s.serial = SERIAL.fetch_add(1, Ordering::Relaxed);
            s.recording = 0;
        }
    }
}

type Barrier = unsafe extern "system" fn(*mut c_void, u32, *const D3D12ResourceBarrier);
type Barrier7 = unsafe extern "system" fn(*mut c_void, u32, *const d::D3D12_BARRIER_GROUP);

unsafe extern "system" fn legacy(cl: *mut c_void, n: u32, barriers: *const D3D12ResourceBarrier) {
    let original: Barrier = unsafe { std::mem::transmute(LEGACY.load(Ordering::Acquire)) };
    if active() && !barriers.is_null() {
        let all = unsafe { std::slice::from_raw_parts(barriers, n as usize) };
        for (i, b) in all.iter().enumerate() {
            if b.ty != 0 || b.flags != 0 {
                continue;
            }
            let t = b.transition;
            if t.state_before == D3D12_RESOURCE_STATE_DEPTH_WRITE
                && matches!(t.subresource, 0 | u32::MAX)
                && t.state_after & 0xe0 != 0
                && !all[..i]
                    .iter()
                    .any(|p| p.ty == 0 && p.transition.resource == t.resource)
                && let Some(src) = unsafe { d::ID3D12Resource::from_raw_borrowed(&t.resource) }
            {
                unsafe { capture(cl, src, false) };
            }
        }
    }
    unsafe { original(cl, n, barriers) };
}

unsafe extern "system" fn enhanced(cl: *mut c_void, n: u32, groups: *const d::D3D12_BARRIER_GROUP) {
    let original: Barrier7 = unsafe { std::mem::transmute(ENHANCED.load(Ordering::Acquire)) };
    if active() && !groups.is_null() {
        for group in unsafe { std::slice::from_raw_parts(groups, n as usize) } {
            if group.Type != d::D3D12_BARRIER_TYPE_TEXTURE || group.NumBarriers == 0 {
                continue;
            }
            let all = unsafe {
                std::slice::from_raw_parts(
                    group.Anonymous.pTextureBarriers,
                    group.NumBarriers as usize,
                )
            };
            for (i, b) in all.iter().enumerate() {
                let sub = b.Subresources;
                if b.LayoutBefore == d::D3D12_BARRIER_LAYOUT_DEPTH_STENCIL_WRITE
                    && b.LayoutAfter != b.LayoutBefore
                    && b.LayoutAfter != d::D3D12_BARRIER_LAYOUT_UNDEFINED
                    && b.SyncBefore != d::D3D12_BARRIER_SYNC_SPLIT
                    && b.SyncAfter != d::D3D12_BARRIER_SYNC_SPLIT
                    && b.Flags == d::D3D12_TEXTURE_BARRIER_FLAG_NONE
                    && matches!(sub.IndexOrFirstMipLevel, 0 | u32::MAX)
                    && sub.FirstPlane == 0
                    && let Some(src) = b.pResource.as_ref()
                    && !all[..i].iter().any(|p| p.pResource.as_ref() == Some(src))
                {
                    unsafe { capture(cl, src, true) };
                }
            }
        }
    }
    unsafe { original(cl, n, groups) };
}

unsafe fn source_transition(
    cl: *mut c_void,
    src: &d::ID3D12Resource,
    enhanced: bool,
    restore: bool,
) {
    if enhanced {
        let mut b = d::D3D12_TEXTURE_BARRIER {
            SyncBefore: d::D3D12_BARRIER_SYNC_ALL,
            SyncAfter: d::D3D12_BARRIER_SYNC_COPY,
            AccessBefore: d::D3D12_BARRIER_ACCESS_DEPTH_STENCIL_WRITE,
            AccessAfter: d::D3D12_BARRIER_ACCESS_COPY_SOURCE,
            LayoutBefore: d::D3D12_BARRIER_LAYOUT_DEPTH_STENCIL_WRITE,
            LayoutAfter: d::D3D12_BARRIER_LAYOUT_COPY_SOURCE,
            ..Default::default()
        };
        if restore {
            std::mem::swap(&mut b.LayoutBefore, &mut b.LayoutAfter);
            std::mem::swap(&mut b.AccessBefore, &mut b.AccessAfter);
            std::mem::swap(&mut b.SyncBefore, &mut b.SyncAfter);
        }
        *b.pResource = Some(src.clone());
        let group = d::D3D12_BARRIER_GROUP {
            Type: d::D3D12_BARRIER_TYPE_TEXTURE,
            NumBarriers: 1,
            Anonymous: d::D3D12_BARRIER_GROUP_0 {
                pTextureBarriers: &b,
            },
        };
        let original: Barrier7 = unsafe { std::mem::transmute(ENHANCED.load(Ordering::Acquire)) };
        unsafe { original(cl, 1, &group) };
        unsafe { std::mem::ManuallyDrop::drop(&mut b.pResource) };
    } else {
        let mut t = D3D12ResourceTransitionBarrier {
            resource: src.as_raw(),
            subresource: 0,
            state_before: D3D12_RESOURCE_STATE_DEPTH_WRITE,
            state_after: d::D3D12_RESOURCE_STATE_COPY_SOURCE.0 as u32,
        };
        if restore {
            std::mem::swap(&mut t.state_before, &mut t.state_after);
        }
        let original: Barrier = unsafe { std::mem::transmute(LEGACY.load(Ordering::Acquire)) };
        unsafe {
            original(
                cl,
                1,
                &D3D12ResourceBarrier {
                    ty: 0,
                    flags: 0,
                    transition: t,
                },
            )
        };
    }
}

unsafe fn capture(cl: *mut c_void, src: &d::ID3D12Resource, enhanced: bool) {
    let desc = unsafe { src.GetDesc() };
    let (width, height) = (desc.Width as u32, desc.Height);
    let output = OUTPUT.load(Ordering::Acquire);
    let (w, h) = ((output >> 32) as u32, output as u32);
    if desc.Dimension != d::D3D12_RESOURCE_DIMENSION_TEXTURE2D
        || desc.DepthOrArraySize != 1
        || desc.MipLevels != 1
        || desc.SampleDesc.Count != 1
        || width < 480
        || height < 270
        || width > w + 32
        || height > h + 32
        || width < w / 4
        || height < h / 4
        || ((width as f32 / height as f32 - 16.0 / 9.0).abs() > 0.06
            && (width as f32 / height as f32 - w as f32 / h as f32).abs() > 0.06)
        || !desc
            .Flags
            .contains(d::D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)
    {
        return;
    }
    // Resource, plane-zero SRV. Skip shadow arrays, MSAA and unknown formats.
    let (format, view) = match desc.Format.0 {
        39 | 40 => (39, 41),
        44 | 45 => (44, 46),
        19 | 20 => (19, 21),
        53 | 55 => (53, 56),
        _ => return,
    };
    let Some(list) = (unsafe { d::ID3D12GraphicsCommandList::from_raw_borrowed(&cl) }) else {
        return;
    };
    if unsafe { list.GetType() } != d::D3D12_COMMAND_LIST_TYPE_DIRECT {
        return;
    }
    let mut owner: Option<d::ID3D12Device> = None;
    if unsafe { src.GetDevice(&mut owner) }.is_err() {
        return;
    }
    let Some(device) = owner else { return };
    let dev = device.as_raw();
    if dev as usize != DEVICE.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut pool) = POOL.try_lock() else {
        return;
    };
    let matches = |s: &Slot| {
        s.tex.width == width
            && s.tex.height == height
            && s.tex.view == view
            && s.tex.device == dev as usize
    };
    let in_list = pool
        .iter()
        .position(|s| s.recording == cl as usize && matches(s));
    let now = crate::now_ms();
    if pool.iter().any(|s| {
        s.tex.device == dev as usize
            && s.tex.width > width
            && s.serial >= MIN_SERIAL.load(Ordering::Acquire)
            && now.saturating_sub(s.stamp) < 40
    }) {
        return;
    }
    // Keep a finished copy available for a separate frame-generation queue.
    let keep = pool
        .iter()
        .filter(|s| matches(s) && s.complete())
        .map(|s| s.serial)
        .max();
    let reusable =
        |s: &Slot| Some(s.serial) != keep && Arc::strong_count(&s.tex) == 1 && s.complete();
    let idle = pool
        .iter()
        .enumerate()
        .filter(|(_, s)| matches(s) && reusable(s))
        .min_by_key(|(_, s)| s.serial)
        .map(|(i, _)| i);
    let index = if let Some(i) = in_list.or(idle) {
        i
    } else {
        if pool.len() >= MAX_BACKBUFFERS + 3 {
            let Some(i) = pool.iter().position(reusable) else {
                return;
            };
            pool.swap_remove(i);
        }
        let Ok(raw) = create_texture_2d(dev, width, height, format, 1) else {
            return;
        };
        let image = unsafe { d::ID3D12Resource::from_raw(raw) };
        let Ok(f) = create_fence(dev) else { return };
        let fence = unsafe { d::ID3D12Fence::from_raw(f) };
        tracing::info!(
            "intimacy/depth: capture {width}x{height} format={} enhanced={enhanced}",
            desc.Format.0
        );
        pool.push(Slot {
            tex: Arc::new(Snapshot {
                image,
                width,
                height,
                view,
                device: dev as usize,
            }),
            fence,
            value: 0,
            recording: 0,
            queue: 0,
            serial: 0,
            stamp: 0,
        });
        pool.len() - 1
    };
    let slot = &mut pool[index];
    let reused = slot.serial != 0 || in_list.is_some();
    slot.recording = cl as usize;
    let dst = slot.tex.image.as_raw();
    PENDING.store(true, Ordering::Release);
    drop(pool);
    let location = |resource| D3D12TextureCopyLocation {
        resource,
        ty: 0,
        _pad: 0,
        u: D3D12TextureCopyUnion {
            subresource_index: 0,
        },
    };
    let copy: unsafe extern "system" fn(
        *mut c_void,
        *const D3D12TextureCopyLocation,
        u32,
        u32,
        u32,
        *const D3D12TextureCopyLocation,
        *const c_void,
    ) = unsafe { std::mem::transmute(vtbl_slot(cl, 16)) };
    if reused {
        cmd_barrier(
            cl,
            dst,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_COPY_DEST,
        );
    }
    unsafe {
        source_transition(cl, src, enhanced, false);
        copy(cl, &location(dst), 0, 0, 0, &location(src.as_raw()), null());
        source_transition(cl, src, enhanced, true);
    }
    cmd_barrier(
        cl,
        dst,
        D3D12_RESOURCE_STATE_COPY_DEST,
        D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
    );
}

pub(super) fn bind(r: &D3D12OcumRenderer, index: usize, tex: Option<&Snapshot>) {
    let srv = D3D12ShaderResourceViewDesc {
        format: tex.map_or(41, |s| s.view),
        view_dimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        shader_4_component_mapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        _pad: 0,
        tex2d: D3D12Tex2dSrv {
            most_detailed_mip: 0,
            mip_levels: 1,
            plane_slice: 0,
            resource_min_lod_clamp: 0.0,
            _pad: [0; 2],
        },
    };
    let mut handle = unsafe { heap_cpu_start(r.srv_heap) };
    handle.ptr += (index * 4 + 3) * r.srv_inc as usize;
    let create: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const D3D12ShaderResourceViewDesc,
        D3D12CpuDescriptorHandle,
    ) = unsafe { std::mem::transmute(vtbl_slot(r.device, 18)) };
    unsafe {
        create(
            r.device,
            tex.map_or(null_mut(), |s| s.image.as_raw()),
            &srv,
            handle,
        )
    };
}
