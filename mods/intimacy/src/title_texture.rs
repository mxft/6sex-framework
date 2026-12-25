//! Single-channel textures for the title's shader-visible descriptor heap.
//! Resolve the Xbox graphics interfaces on the script thread. Runner builds can
//! move every implementation function without changing the title's call sites.
use crate::rva;
use std::{ffi::c_void, ptr};
use windows_sys::Win32::System::{
    Diagnostics::Debug::ReadProcessMemory,
    Memory::{
        MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_GUARD,
        PAGE_READONLY, PAGE_READWRITE, PAGE_WRITECOPY, VirtualQuery,
    },
    Threading::GetCurrentProcess,
};

const STRIDE: usize = 32;
const ALLOCATE: usize = 0x055A_C240;
const VIEW_TAG: u32 = u32::from_le_bytes(*b"vVIE");

pub(crate) type ResultOf<T> = Result<T, &'static str>;

fn read<const N: usize>(address: usize) -> ResultOf<[u8; N]> {
    if !rva::is_valid_ptr(address) || !rva::is_valid_ptr(address.saturating_add(N)) {
        return Err("invalid address");
    }
    let mut bytes = [0; N];
    let mut got = 0;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as _,
            bytes.as_mut_ptr().cast(),
            N,
            &mut got,
        )
    };
    (ok != 0 && got == N)
        .then_some(bytes)
        .ok_or("unreadable runtime data")
}

fn word(address: usize) -> ResultOf<u32> {
    Ok(u32::from_le_bytes(read(address)?))
}

fn pointer(address: usize) -> ResultOf<usize> {
    let a = usize::from_le_bytes(read(address)?);
    (rva::is_valid_ptr(a) && a % 8 == 0)
        .then_some(a)
        .ok_or("invalid runtime pointer")
}

fn region(address: usize, len: usize) -> ResultOf<MEMORY_BASIC_INFORMATION> {
    let mut m = MEMORY_BASIC_INFORMATION::default();
    if !rva::is_valid_ptr(address)
        || len == 0
        || unsafe { VirtualQuery(address as _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0
        || m.State != MEM_COMMIT
        || m.Protect & PAGE_GUARD != 0
        || address.saturating_add(len) > (m.BaseAddress as usize).saturating_add(m.RegionSize)
    {
        return Err("invalid graphics memory range");
    }
    Ok(m)
}

fn writable(address: usize, len: usize) -> bool {
    region(address, len).is_ok_and(|m| matches!(m.Protect & 0xff, PAGE_READWRITE | PAGE_WRITECOPY))
}

// The runner may implement the graphics interfaces in a DLL. Establish
// provenance from the device table itself instead of the process filename.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Interface<const N: usize> {
    image: usize,
    table: usize,
    methods: [usize; N],
}

impl<const N: usize> Interface<N> {
    fn resolve(table: usize, slots: [usize; N]) -> ResultOf<Self> {
        let bytes = (slots.iter().max().ok_or("missing interface slots")? + 1) * 8;
        let section = region(table, bytes)?;
        if table % 8 != 0 || section.Type != MEM_IMAGE || section.Protect & 0xff != PAGE_READONLY {
            return Err("unexpected graphics vtable storage");
        }
        let image = section.AllocationBase as usize;
        let mut methods = [0; N];
        for (i, slot) in slots.into_iter().enumerate() {
            let address = usize::from_le_bytes(read(table + slot * 8)?);
            let code = region(address, 1)?;
            if code.Type != MEM_IMAGE
                || code.AllocationBase as usize != image
                || code.Protect & 0xff != PAGE_EXECUTE_READ
            {
                return Err("graphics method outside renderer code");
            }
            methods[i] = address;
        }
        Ok(Self {
            image,
            table,
            methods,
        })
    }

    fn check(&self, object: usize, slots: [usize; N]) -> ResultOf<()> {
        if pointer(object)? != self.table || Self::resolve(self.table, slots)? != *self {
            return Err("graphics interface changed");
        }
        Ok(())
    }
}

const DEVICE_METHODS: [usize; 3] = [15, 18, 27]; // Descriptor stride, CreateShaderResourceView, CreateCommittedResource
const HEAP_METHODS: [usize; 3] = [8, 9, 10]; // GetDesc, CPU start, GPU start
const RESOURCE_METHODS: [usize; 4] = [2, 8, 9, 10]; // Release, Map, Unmap, GetDesc

fn distinct<const N: usize>(entries: [usize; N]) -> bool {
    entries
        .iter()
        .enumerate()
        .all(|(i, v)| !entries[..i].contains(v))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Device {
    game: usize,
    device: usize,
    heap: usize,
    api: Interface<3>,
    heap_api: Interface<3>,
    start: usize,
    capacity: u32,
    arena: usize,
    pool: usize,
    count: u32,
}

fn check_heap(start: usize, capacity: u32, pool: usize, count: u32, stride: usize) -> ResultOf<()> {
    if stride != STRIDE
        || count == 0
        || pool < start
        || (pool - start) % STRIDE != 0
        || (pool - start) / STRIDE + count as usize > capacity as usize
    {
        return Err("incompatible shader-visible texture heap");
    }
    Ok(())
}

impl Device {
    pub(crate) fn inspect() -> ResultOf<Self> {
        let game = rva::base();
        if !rva::is_valid_ptr(game) {
            return Err("renderer unavailable");
        }
        // Check the title's SRV call, Mode 4 handle conversion and complete
        // lock-free descriptor pop before invoking any game or runner method.
        if read::<19>(game + 0x0016_4EEE)? != *b"\x48\x8b\x0d\x0b\x4e\x5f\x08\x49\x89\xf1\x48\x8b\x01\xff\x90\x90\x00\x00\x00"
            || read::<19>(game + 0x04F4_C68E)? != *b"\x48\x8b\x40\x28\x48\x8b\x40\x18\x48\x2b\x05\x0b\x74\x9f\x05\x48\xc1\xe8\x05"
            || read::<104>(game + ALLOCATE)? != *b"\x56\x57\x53\x48\x8b\x05\x96\xb2\x03\x02\x4c\x8b\x0d\x97\xb2\x03\x02\x45\x31\xc0\
                \x41\xbb\xff\xff\xff\xff\x48\xbe\x00\x00\x00\x00\xff\xff\xff\xff\x4c\x8b\x50\x30\
                \x48\x8b\x15\x81\xb2\x03\x02\x89\xd7\x4c\x39\xdf\x74\x2b\x49\x0f\xaf\xfa\x48\x89\
                \xd3\x48\x21\xf3\x42\x8b\x04\x0f\x48\x09\xc3\x48\x89\xd0\xf0\x48\x0f\xb1\x1d\x5d\
                \xb2\x03\x02\x48\x39\xc2\x48\x89\xc2\x75\xd4\x4c\x01\xcf\x49\x89\xf8\x4c\x89\x01\x5b\x5f\x5e\xc3"
        {
            return Err("unsupported game renderer");
        }
        let device = pointer(game + 0x0875_9D00)?;
        let heap = pointer(game + 0x075E_7390)?;
        let api = Interface::resolve(pointer(device)?, DEVICE_METHODS)?;
        let heap_api = Interface::resolve(pointer(heap)?, HEAP_METHODS)?;
        let [stride, _, _] = api.methods;
        let [desc, cpu, gpu] = heap_api.methods;
        // CPU and GPU start can share the same implementation in a unified heap.
        if api.image != heap_api.image
            || api.table == heap_api.table
            || !distinct(api.methods)
            || desc == cpu
            || desc == gpu
        {
            return Err("incompatible title graphics interfaces");
        }
        let start = pointer(game + 0x0A94_3AA8)?;
        let pool = pointer(game + 0x075E_74E8)?;
        let count = descriptor_count(game)?;
        let arena = descriptor_arena(game)?;

        // Query the public heap interface rather than assuming offsets within
        // the runner's Rust objects. The title uses the same address for both handles.
        let increment: unsafe extern "system" fn(usize, u32) -> u32 =
            unsafe { std::mem::transmute(stride) };
        let get_desc: unsafe extern "system" fn(usize, *mut [u32; 4]) =
            unsafe { std::mem::transmute(desc) };
        let cpu_start: unsafe extern "system" fn(usize) -> usize =
            unsafe { std::mem::transmute(cpu) };
        let gpu_start: unsafe extern "system" fn(usize) -> usize =
            unsafe { std::mem::transmute(gpu) };
        let mut info = [0; 4];
        unsafe { get_desc(heap, &mut info) };
        let [kind, capacity, flags, _] = info;
        if kind != 0
            || flags & 1 == 0
            || unsafe { cpu_start(heap) } != start
            || unsafe { gpu_start(heap) } != start
        {
            return Err("incompatible title descriptor handles");
        }
        check_heap(
            start,
            capacity,
            pool,
            count,
            unsafe { increment(device, kind) } as usize,
        )?;
        Ok(Self {
            game,
            device,
            heap,
            api,
            heap_api,
            start,
            capacity,
            arena,
            pool,
            count,
        })
    }

    fn check(&self) -> ResultOf<()> {
        if rva::base() != self.game
            || pointer(self.game + 0x0875_9D00)? != self.device
            || pointer(self.game + 0x075E_7390)? != self.heap
            || pointer(self.game + 0x0A94_3AA8)? != self.start
            || descriptor_arena(self.game)? != self.arena
            || pointer(self.game + 0x075E_74E8)? != self.pool
            || descriptor_count(self.game)? != self.count
        {
            return Err("game device or descriptor heap changed");
        }
        self.api.check(self.device, DEVICE_METHODS)?;
        self.heap_api.check(self.heap, HEAP_METHODS)
    }

    fn allocate(self) -> ResultOf<(usize, u32)> {
        self.check()?;
        let head = word(self.game + 0x075E_74F0)?;
        if head >= self.count {
            return Err("no native texture descriptors available");
        }
        let mut handle = 0usize;
        let pop: unsafe extern "system" fn(*mut usize) =
            unsafe { std::mem::transmute(self.game + ALLOCATE) };
        unsafe { pop(&mut handle) };
        let index = slot_index(handle, self.pool, self.count, self.start, self.capacity)
            .ok_or("native descriptor outside the texture pool")?;
        Ok((handle, index))
    }
}

fn descriptor_arena(game: usize) -> ResultOf<usize> {
    let arena = pointer(game + 0x075E_74E0)?;
    if arena != pointer(game + 0x075E_7378)? || usize::from_le_bytes(read(arena + 0x30)?) != STRIDE
    {
        return Err("incompatible title descriptor allocator");
    }
    Ok(arena)
}

fn descriptor_count(game: usize) -> ResultOf<u32> {
    word(game + 0x0A94_393C)?
        .checked_add(word(game + 0x0A94_3940)?)
        .ok_or("bad descriptor count")
}

fn slot_index(handle: usize, pool: usize, count: u32, start: usize, capacity: u32) -> Option<u32> {
    let local = handle.checked_sub(pool)?;
    let delta = handle.checked_sub(start)?;
    if local % STRIDE != 0 || delta % STRIDE != 0 || local / STRIDE >= count as usize {
        return None;
    }
    let index = u32::try_from(delta / STRIDE).ok()?;
    (index != 0 && index < capacity).then_some(index)
}

// The Xbox interface uses the same legacy resource description as D3D12,
// but its own vtables, title memory, view handles and creation semantics.
#[repr(C)]
#[derive(Default, PartialEq, Eq)]
struct ResourceDesc {
    dimension: u32,
    alignment: u64,
    width: u64,
    height: u32,
    depth: u16,
    mips: u16,
    format: u32,
    samples: u32,
    quality: u32,
    layout: u32,
    flags: u32,
}

const _: () = assert!(size_of::<ResourceDesc>() == 56);
const R8_UNORM: u32 = 61;

fn r8_desc(side: usize, bytes: usize) -> ResultOf<ResourceDesc> {
    if side == 0 || side > 16384 || side % 256 != 0 || side * side != bytes {
        return Err("invalid linear R8 dimensions");
    }
    Ok(ResourceDesc {
        dimension: 3,
        width: side as u64,
        height: side as u32,
        depth: 1,
        mips: 1,
        format: R8_UNORM,
        samples: 1,
        layout: 1,
        ..Default::default()
    })
}

type CreateResource = unsafe extern "system" fn(
    usize,
    *const [u32; 5],
    u32,
    *const ResourceDesc,
    u32,
    *const c_void,
    *const [u32; 4],
    *mut usize,
) -> i32;

struct Texture {
    api: Interface<4>,
    object: usize,
}

impl Texture {
    fn new(rt: Device, desc: &ResourceDesc) -> ResultOf<Self> {
        const DEFAULT_HEAP: [u32; 5] = [1, 0, 0, 1, 1];
        const IID_RESOURCE: [u32; 4] = [0x6964_42be, 0x4059_a72e, 0x5c5b_79bc, 0xad0f_0498];
        const SHADER_RESOURCE: u32 = 0xc0;
        let create: CreateResource = unsafe { std::mem::transmute(rt.api.methods[2]) };
        let mut object = 0;
        let hr = unsafe {
            create(
                rt.device,
                &DEFAULT_HEAP,
                0,
                desc,
                SHADER_RESOURCE,
                ptr::null(),
                &IID_RESOURCE,
                &mut object,
            )
        };
        if hr < 0 || !rva::is_valid_ptr(object) {
            return Err("R8 texture creation failed");
        }
        let api = Interface::resolve(pointer(object)?, RESOURCE_METHODS)?;
        if api.image != rt.api.image
            || api.table == rt.api.table
            || api.table == rt.heap_api.table
            || !distinct(api.methods)
        {
            return Err("unexpected texture resource interface");
        }
        let texture = Self { api, object };
        let get_desc: unsafe extern "system" fn(usize, *mut ResourceDesc) =
            unsafe { std::mem::transmute(api.methods[3]) };
        let mut actual = ResourceDesc::default();
        unsafe { get_desc(object, &mut actual) };
        if actual != *desc {
            return Err("unexpected R8 texture layout");
        }
        Ok(texture)
    }

    fn write(&self, mask: &[u8]) -> ResultOf<()> {
        self.api.check(self.object, RESOURCE_METHODS)?;
        let map: unsafe extern "system" fn(usize, u32, *const [usize; 2], *mut *mut u8) -> i32 =
            unsafe { std::mem::transmute(self.api.methods[1]) };
        let unmap: unsafe extern "system" fn(usize, u32, *const c_void) =
            unsafe { std::mem::transmute(self.api.methods[2]) };
        let mut mapped = ptr::null_mut();
        if unsafe { map(self.object, 0, &[0, 0], &mut mapped) } < 0 {
            return Err("R8 texture Map failed");
        }
        // Unmap publishes the update to the host copy. A permanently mapped
        // write would leave a previously rendered mark unchanged.
        let valid = writable(mapped as usize, mask.len());
        if valid {
            unsafe { ptr::copy_nonoverlapping(mask.as_ptr(), mapped, mask.len()) };
        }
        unsafe { unmap(self.object, 0, ptr::null()) };
        valid.then_some(()).ok_or("invalid R8 texture mapping")
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        if self.api.check(self.object, RESOURCE_METHODS).is_err() {
            return;
        }
        let release: unsafe extern "system" fn(usize) -> u32 =
            unsafe { std::mem::transmute(self.api.methods[0]) };
        unsafe { release(self.object) };
    }
}

pub(crate) struct R8Texture {
    device: Device,
    texture: Texture,
    bytes: usize,
    handle: usize,
    index: u32,
    record: [u8; 12],
}

impl R8Texture {
    pub(crate) fn publish(rt: Device, side: usize, mask: &[u8]) -> ResultOf<Self> {
        rt.check()?;
        let texture = Texture::new(rt, &r8_desc(side, mask.len())?)?;
        texture.write(mask)?;
        let (handle, index) = rt.allocate()?;
        if !writable(handle, STRIDE) {
            return Err("unwritable title descriptor");
        }
        let create_srv: unsafe extern "system" fn(usize, usize, *const [u32; 10], usize) =
            unsafe { std::mem::transmute(rt.api.methods[1]) };
        const SRV_2D: [u32; 10] = [R8_UNORM, 4, 0x1688, 0, 0, 1, 0, 0, 0, 0];
        unsafe { create_srv(rt.device, texture.object, &SRV_2D, handle) };
        let record = read::<12>(handle)?;
        if record[..4] != VIEW_TAG.to_le_bytes() || record[11] & 0xc0 != 0 {
            return Err("renderer did not publish an SRV record");
        }
        tracing::info!(index, side, "intimacy: published title R8 texture");
        Ok(Self {
            device: rt,
            texture,
            bytes: mask.len(),
            handle,
            index,
            record,
        })
    }

    pub(crate) fn index(&self) -> u32 {
        self.index
    }

    pub(crate) fn validate(&self) -> ResultOf<()> {
        self.device.check()?;
        if read::<12>(self.handle)? != self.record {
            return Err("private descriptor changed owner");
        }
        Ok(())
    }

    pub(crate) fn update(&self, mask: &[u8]) -> ResultOf<()> {
        if mask.len() != self.bytes {
            return Err("R8 update size changed");
        }
        self.validate()?;
        self.texture.write(mask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each TSV row contains an executable path, three table RVAs and the ten
    // expected method RVAs, in the slot order above. No runner code is invoked.
    #[test]
    #[ignore = "requires SIXSEX_TEXTURE_TABLES from offline PE inspection"]
    fn resolve_archived_renderer_tables() {
        use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
        use windows_sys::Win32::{
            Foundation::FreeLibrary,
            System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW},
        };
        let manifest =
            std::fs::read_to_string(std::env::var_os("SIXSEX_TEXTURE_TABLES").unwrap()).unwrap();
        assert!(!manifest.trim().is_empty());
        for line in manifest.lines() {
            let (path, values) = line.split_once('\t').unwrap();
            let name: Vec<_> = OsStr::new(path).encode_wide().chain([0]).collect();
            let image = unsafe {
                LoadLibraryExW(name.as_ptr(), ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES)
            };
            assert!(!image.is_null(), "{path}");
            let addr: Vec<_> = values
                .split('\t')
                .map(|s| image as usize + s.parse::<usize>().unwrap())
                .collect();
            assert_eq!(addr.len(), 13);
            let d = Interface::resolve(addr[0], DEVICE_METHODS).unwrap();
            let h = Interface::resolve(addr[1], HEAP_METHODS).unwrap();
            let t = Interface::resolve(addr[2], RESOURCE_METHODS).unwrap();
            assert_eq!([d.image, h.image, t.image], [image as usize; 3]);
            assert_eq!(d.methods, addr[3..6]);
            assert_eq!(h.methods, addr[6..9]);
            assert_eq!(t.methods, addr[9..13]);
            assert!(distinct(d.methods) && distinct(t.methods));
            assert_ne!(h.methods[0], h.methods[1]);
            assert_ne!(h.methods[0], h.methods[2]);
            assert!(Interface::resolve(d.methods[0], DEVICE_METHODS).is_err());
            assert_ne!(unsafe { FreeLibrary(image) }, 0);
            eprintln!("Verified renderer tables in {path}");
        }
    }

    #[test]
    fn linear_r8_requires_exact_size_and_pitch() {
        assert!(r8_desc(512, 512 * 512).is_ok());
        assert!(r8_desc(256, 256 * 256).is_ok());
        assert!(r8_desc(512, 512 * 512 - 1).is_err());
        assert!(r8_desc(300, 300 * 300).is_err());
        assert!(r8_desc(usize::MAX, 1).is_err());
        assert!(r8_desc(0, 0).is_err());
    }

    #[test]
    fn descriptor_pool_must_fit_the_title_heap() {
        assert!(check_heap(0x1000, 8, 0x1080, 4, 32).is_ok());
        assert!(check_heap(0x1000, 8, 0x1080, 4, 16).is_err());
        assert!(check_heap(0x1000, 8, 0x1080, 5, 32).is_err());
        assert!(check_heap(0x1000, 8, 0x1081, 1, 32).is_err());
        assert!(check_heap(0x1000, 8, 0x0fe0, 1, 32).is_err());
        assert!(check_heap(0x1000, 8, 0x1000, 0, 32).is_err());
    }

    #[test]
    fn reject_invalid_or_writable_dispatch_tables() {
        assert!(Interface::resolve(0, DEVICE_METHODS).is_err());
        let data = [0usize; 32];
        assert!(Interface::resolve(data.as_ptr() as usize, DEVICE_METHODS).is_err());
        assert!(!writable(0, 512 * 512));
        assert!(!writable(usize::MAX - 4, 8));
    }

    #[test]
    fn index_is_relative_to_the_full_heap() {
        assert_eq!(slot_index(0x10a0, 0x1080, 2, 0x1000, 8), Some(5));
        assert_eq!(slot_index(0x10c0, 0x1080, 2, 0x1000, 8), None);
        assert_eq!(slot_index(0x1060, 0x1080, 2, 0x1000, 8), None);
        assert_eq!(slot_index(0x10a0, 0x1080, 2, 0x1000, 5), None);
        assert_eq!(slot_index(0x1081, 0x1080, 2, 0x1000, 8), None);
        assert_eq!(slot_index(0x1000, 0x1000, 2, 0x1000, 8), None);
        assert_eq!(slot_index(0, 0x1080, 2, 0x1000, 8), None);
    }
}
