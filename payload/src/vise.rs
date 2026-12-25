use std::time::{Duration, Instant};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

const WAITING_FOR_IMAGE: i32 = 1;
const ACTIVE: i32 = 2;

// Stable 24-byte prefix of vise_core_status_info_t from vise/core_runtime.h.
#[derive(Default)]
#[repr(C)]
struct CoreStatus {
    size: u32,
    state: i32,
    loaded_plugins: u32,
    failed_plugins: u32,
    matched_image_base: usize,
}

// VISE verifies stock instructions before installing its phone hooks. Our wardrobe
// observer can chain onto those hooks, but installing it first breaks that check.
pub fn wait_for_image(base: usize) {
    let core = unsafe { GetModuleHandleA(c"vise_core.dll".as_ptr().cast()) };
    if core.is_null() {
        return;
    }
    let Some(get) = (unsafe { GetProcAddress(core, c"vise_core_get_status".as_ptr().cast()) })
    else {
        return;
    };
    let get: unsafe extern "C" fn(*mut CoreStatus) -> i32 = unsafe { std::mem::transmute(get) };
    let mut status = CoreStatus {
        size: size_of::<CoreStatus>() as u32,
        ..Default::default()
    };
    let start = Instant::now();
    while unsafe { get(&mut status) } != 0 {
        if status.state == ACTIVE && status.matched_image_base == base {
            tracing::info!(
                "VISE ready after {:?}, plugins loaded={}, failed={}",
                start.elapsed(),
                status.loaded_plugins,
                status.failed_plugins
            );
            return;
        }
        if status.state != WAITING_FOR_IMAGE || start.elapsed() >= Duration::from_secs(10) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    tracing::warn!(
        "VISE did not confirm the title before mod initialization (state={})",
        status.state
    );
}
