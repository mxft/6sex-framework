//! Ported from the Protagonist Swap mod alpha 1.4 (github.com/Sweet-Victory/protagonist-swap-mod, commit 7340045,
//! GPL-3.0-or-later; its hooks from Darner's callhook by TrustNo1 and contributors, GPL-3.0-or-later) for ELEVEN's
//! own character-swap menu (12-07). Reviewed line by line before the port: no network, no processes, no registry.
//! Reads of the game's memory that fail instead of faulting (as in the Vicky mod's playermodel.rs).

#[link(name = "kernel32")]
unsafe extern "system" {
    fn ReadProcessMemory(process: isize, address: *const u8, buffer: *mut u8, size: usize, read: *mut usize) -> i32;
    fn GetCurrentProcess() -> isize;
}

pub fn bytes(address: usize, out: &mut [u8]) -> bool {
    if address < 0x1_0000 {
        return false;
    }
    let mut read = 0;
    // SAFETY: our own process and a buffer of ours of that size; an unreadable address makes
    // the call fail.
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), address as *const u8, out.as_mut_ptr(), out.len(), &mut read)
    };
    ok != 0 && read == out.len()
}

pub fn u8(address: usize) -> Option<u8> {
    let mut b = [0; 1];
    bytes(address, &mut b).then(|| b[0])
}

pub fn u32(address: usize) -> Option<u32> {
    let mut b = [0; 4];
    bytes(address, &mut b).then(|| u32::from_le_bytes(b))
}

pub fn u64(address: usize) -> Option<u64> {
    let mut b = [0; 8];
    bytes(address, &mut b).then(|| u64::from_le_bytes(b))
}
