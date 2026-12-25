use super::{AtArrI32, AtArrU32, OV_OIL_LOWER, shift_overlay_hdr_for_extra_mode4};
use crate::rva::{self, is_valid_ptr, rd};
use std::cell::Cell;
use std::ptr;
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Target {
    ped: usize,
    handler: usize,
    handle: u32,
    mask: u32,
}

impl Target {
    fn live(self) -> bool {
        self.handle != 0
            && is_valid_ptr(self.handler)
            && rva::is_ped_handle_live(self.ped, self.handle)
            && unsafe { rd::<usize>(self.ped + rva::ENT_DRAW_HANDLER_OFF) } == Some(self.handler)
    }
}

type Query = unsafe extern "C" fn(usize, usize, *mut Target) -> bool;
type Packed = unsafe extern "C" fn(Target);
type Connect = unsafe extern "C" fn();
static BRIDGE: OnceLock<(Query, Packed)> = OnceLock::new();

pub(super) fn connect() -> Option<()> {
    let module = unsafe { GetModuleHandleA(c"sixsex_mods.dll".as_ptr().cast()) };
    if module.is_null() {
        return None;
    }
    unsafe {
        GetProcAddress(module, c"visf_contact_drawable_v1".as_ptr().cast())?;
        let query = GetProcAddress(module, c"visf_handprint_target_v2".as_ptr().cast())?;
        let packed = GetProcAddress(module, c"visf_handprint_packed_v2".as_ptr().cast())?;
        let connect = GetProcAddress(module, c"visf_handprint_connect_v2".as_ptr().cast())?;
        BRIDGE
            .set((
                std::mem::transmute::<_, Query>(query),
                std::mem::transmute::<_, Packed>(packed),
            ))
            .ok()?;
        std::mem::transmute::<_, Connect>(connect)();
    }
    Some(())
}

fn current(ped: usize, handler: usize) -> Option<Target> {
    let (query, _) = BRIDGE.get()?;
    let mut target = Target::default();
    unsafe { query(ped, handler, &mut target) }.then_some(target)
}

pub(super) fn tracks(handler: usize) -> bool {
    current(0, handler).is_some_and(|t| t.handler == handler && t.live())
}

#[derive(Clone, Copy)]
pub(super) struct Owner {
    target: Target,
    zones: usize,
}

// 0x27bb47a writes the pool generation and index before collection. New results
// aren't yet installed in the draw handler, and outfit hashes can be shared.
pub(super) fn owner(result: usize, ped: usize) -> Option<Owner> {
    let target = current(ped, 0)?;
    if target.ped != ped || matches!(target.mask, 0 | u32::MAX) || !is_valid_ptr(result) {
        return None;
    }
    if unsafe { rd::<u32>(result + 0x374) } != Some(target.handle) || !target.live() {
        return None;
    }
    Some(Owner {
        target,
        zones: result + 0x220,
    })
}

thread_local! {
    static OWNER: Cell<Option<Owner>> = const { Cell::new(None) };
    static BUILD: Cell<Option<Target>> = const { Cell::new(None) };
    static RESERVED: Cell<Option<(usize, u32)>> = const { Cell::new(None) };
}

pub(super) fn collect(owner: Option<Owner>, run: impl FnOnce()) {
    let previous = OWNER.replace(owner);
    let active = BUILD.take();
    let pending = RESERVED.take();
    run();
    RESERVED.set(pending);
    BUILD.set(active);
    OWNER.set(previous);
}

pub(super) fn build_owned(zones: usize, run: impl FnOnce()) -> bool {
    let Some(owner) = OWNER.get().filter(|o| o.zones == zones) else {
        return false;
    };
    let previous = BUILD.replace(Some(owner.target));
    run();
    BUILD.set(previous);
    true
}

pub(super) type BuildOverlays = unsafe extern "system" fn(
    *const AtArrU32,
    *const AtArrI32,
    *const AtArrU32,
    *const AtArrI32,
    usize,
    usize,
    usize,
);

// 0x10d5333 skips empty zones before layout. Build just the missing lower
// object with zero oil opacity, preserving any native gloss on populated zones.
pub(super) unsafe fn build_missing_lower(orig: BuildOverlays, a5: usize, a6: usize, out: usize) {
    let lower = out + 2 * size_of::<usize>();
    if unsafe { rd::<usize>(lower) } != Some(0) {
        return;
    }
    let preset = AtArrU32 {
        cap: 1,
        count: 1,
        data: &OV_OIL_LOWER,
    };
    let opacity = AtArrI32 {
        cap: 1,
        count: 1,
        data: &0,
    };
    let mut zones = [0usize; 5];
    unsafe {
        orig(
            ptr::null(),
            ptr::null(),
            &preset,
            &opacity,
            a5,
            a6,
            zones.as_mut_ptr() as usize,
        );
        if is_valid_ptr(zones[2]) {
            (lower as *mut usize).write_unaligned(zones[2]);
        }
    }
}

fn extra_record(header: &mut [u32; 10], total: u32) -> Option<u32> {
    let mode4 = header[3];
    let start = mode4 & 0xffff;
    let count = mode4 >> 28;
    let end = start + count * 32;
    if start < 40 || (mode4 >> 16) & 0xfff != 32 || end != header[4] & 0xffff || end > total {
        return None;
    }
    let size = shift_overlay_hdr_for_extra_mode4(header, total)?;
    // 0xad1040 builds the mode flags before our reservation. The skin shader
    // skips the count at +0x0c entirely when bit 4 at +0x20 is clear.
    header[8] |= 1 << 4;
    Some(size)
}

pub(super) unsafe fn reserve(builder: usize, header: *mut [u32; 10], total: u32) -> Option<u32> {
    BUILD.get()?;
    if !is_valid_ptr(builder) || header.is_null() || unsafe { rd::<u8>(builder + 0xf3c) } != Some(2)
    {
        return None;
    }
    let mut hdr = unsafe { header.read_unaligned() };
    let flags = hdr[8] as u16;
    let size = extra_record(&mut hdr, total)?;
    unsafe { header.write_unaligned(hdr) };
    tracing::info!(
        "vi_body [handprint] lower overlay flags={flags:#05x}->{:#05x} mode4_count={}",
        hdr[8] as u16,
        hdr[3] >> 28,
    );
    RESERVED.set(Some((builder, hdr[3])));
    Some(size)
}

// Layout and packing use the same validity predicate (0xad1120, 0xad13eb).
// The engine zero-fills all reserved bytes before calling any packer.
pub(super) unsafe fn pack(builder: usize, buf: *mut u8, packed: u32) -> bool {
    let Some(t) = BUILD.get() else { return false };
    if RESERVED.take() != Some((builder, packed)) || buf.is_null() {
        return true;
    }
    if current(t.ped, 0) != Some(t) || !t.live() {
        return true;
    }
    let start = (packed & 0xffff) as usize;
    let native_count = (packed >> 28) as usize - 1;
    let entry = unsafe { buf.add(start + native_count * 32).cast::<[u32; 8]>() };
    if unsafe { entry.read_unaligned() } != [0; 8] {
        return true;
    }
    let record = [
        t.mask,
        0,
        0,
        0.48f32.to_bits(),
        1f32.to_bits(),
        1f32.to_bits(),
        0,
        0,
    ];
    unsafe { entry.write_unaligned(record) };
    if let Some((_, notify)) = BRIDGE.get() {
        unsafe { notify(t) };
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_collector_cannot_use_another_peds_reservation() {
        let target = Target {
            handle: 10,
            mask: 12,
            ..Target::default()
        };
        collect(
            Some(Owner {
                target,
                zones: 0x220,
            }),
            || {
                assert!(!build_owned(0x320, || panic!("wrong owner")));
                assert!(build_owned(0x220, || {
                    RESERVED.set(Some((11, 12)));
                    collect(None, || {
                        assert!(BUILD.get().is_none());
                        assert!(RESERVED.get().is_none());
                        assert!(!build_owned(0x220, || panic!("nested owner")));
                    });
                    assert!(BUILD.get() == Some(target));
                    assert_eq!(RESERVED.get(), Some((11, 12)));
                }));
            },
        );
        assert!(OWNER.get().is_none());
        assert!(BUILD.get().is_none());
        assert!(RESERVED.get().is_none());
    }

    #[test]
    fn reserve_appends_without_touching_existing_lower_layers() {
        for count in 0..=14 {
            let mut hdr = [0u32; 10];
            hdr[3] = 0x0020_0028 | (count << 28);
            hdr[4] = 40 + count * 32;
            let total = hdr[4] + 48;
            assert_eq!(extra_record(&mut hdr, total), Some(total + 32));
            assert_eq!(hdr[3] >> 28, count + 1);
            assert_eq!(hdr[3] & 0xffff, 40);
            assert_eq!(hdr[4], total + 32 - 48);
        }
    }

    #[test]
    fn first_handprint_enables_shader_branch_and_preserves_other_modes() {
        for flags in 0..=0x1ffu32 {
            let count = u32::from(flags & 0x10 != 0);
            let mut hdr = [0u32; 10];
            hdr[3] = 0x0020_0028 | (count << 28);
            hdr[4] = 40 + count * 32;
            hdr[8] = (hdr[4] << 16) | flags;
            let total = hdr[4] + 48;
            assert_eq!(extra_record(&mut hdr, total), Some(total + 32));
            assert_ne!(hdr[8] & 0x10, 0);
            assert_eq!(hdr[8] & 0xffef, flags & 0xffef);
            assert_eq!(hdr[8] >> 16, 40 + (count + 1) * 32);
            assert_eq!(hdr[3] >> 28, count + 1);
        }
    }

    #[test]
    fn reject_invalid_or_full_layouts_without_mutation() {
        for (m4, m5) in [
            (0x0020_0020, 32),
            (0x0030_0028, 40),
            (0x1020_0028, 40),
            (0xf020_0028, 520),
        ] {
            let mut header = [0; 10];
            header[3] = m4;
            header[4] = m5;
            let before = header;
            assert_eq!(extra_record(&mut header, 520), None);
            assert_eq!(header, before);
        }
    }
}
