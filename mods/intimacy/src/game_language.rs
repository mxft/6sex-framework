//! Optional local language override for testing localized HUDs. Leave the saved profile alone.
use crate::{math::joaat32, rva};
use std::sync::OnceLock;

const SET_LANGUAGE: usize = 0x0221_7630;
const READ_LANGUAGE: usize = 0x0221_7510;
const SIGNATURES: &[(usize, &[u8])] = &[
    (SET_LANGUAGE, &[0x56, 0x48, 0x83, 0xec, 0x20, 0x31, 0xc0]),
    (
        READ_LANGUAGE,
        &[0x8b, 0x05, 0x5a, 0x17, 0xfa, 0x04, 0x89, 0x01, 0xc3],
    ),
];
const APPLY: &[(usize, [u8; 5])] = &[
    (0x05b0_37a5, [0xe8, 0x86, 0x3e, 0x71, 0xfc]),
    (0x05bf_9ee0, [0xe8, 0x4b, 0xd7, 0x61, 0xfc]),
];
static OVERRIDE: OnceLock<u32> = OnceLock::new();

pub(super) fn install(base: usize) {
    let Ok(tag) = std::env::var("SIXSEX_GAME_LANGUAGE") else {
        return;
    };
    let tag = tag.trim().to_ascii_lowercase();
    if !matches!(
        tag.as_str(),
        "en" | "fr"
            | "de"
            | "it"
            | "es"
            | "es-mx"
            | "pt"
            | "ru"
            | "pl"
            | "ko"
            | "zh-hans"
            | "zh-hant"
    ) {
        tracing::warn!("game-language: unsupported language tag {tag:?}");
        return;
    }
    if !SIGNATURES
        .iter()
        .all(|(at, bytes)| rva::check_bytes(base + at, bytes))
        || !APPLY
            .iter()
            .all(|(at, call)| rva::check_bytes(base + at, call))
    {
        tracing::warn!("game-language: unsupported game build, keeping profile language");
        return;
    }
    for (at, call) in APPLY {
        if let Err(e) = sixsex_mods::host::call_site(base + at, call, apply as *const () as usize) {
            tracing::warn!("game-language: keeping profile language: {e}");
            return;
        }
    }
    let _ = OVERRIDE.set(joaat32(&tag));
    tracing::info!("game-language: requested {tag}");
}

// Keep the title's own validation and its "changed" return value, which drives UI reload.
unsafe extern "win64" fn apply(saved: u32) -> u8 {
    let base = rva::base();
    let set: unsafe extern "win64" fn(u32) -> u8 =
        unsafe { std::mem::transmute(base + SET_LANGUAGE) };
    let read: unsafe extern "win64" fn(*mut u32) =
        unsafe { std::mem::transmute(base + READ_LANGUAGE) };
    let Some(&requested) = OVERRIDE.get() else {
        return unsafe { set(saved) };
    };
    let changed = unsafe { set(requested) };
    let mut active = 0;
    unsafe { read(&mut active) };
    if active != requested {
        tracing::warn!("game-language: override unavailable, applying saved setting");
        return unsafe { set(saved) };
    }
    tracing::info!("game-language: saved={saved:#010x} active={active:#010x}");
    changed
}

#[test]
#[ignore = "requires installed game executable, read-only"]
fn title_language_functions_match() {
    let path = std::path::PathBuf::from(std::env::var_os("VISF_TEST_GAME").unwrap());
    let file = std::fs::read(path.join("game_scarlett_master.exe")).unwrap();
    let word = |at| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    let pe = word(0x3c);
    let text = pe + 24 + (word(pe + 20) & 0xffff);
    let check = |rva: usize, bytes: &[u8]| {
        let start = rva - word(text + 12) + word(text + 20);
        assert_eq!(&file[start..start + bytes.len()], bytes, "{rva:x}");
    };
    for &(rva, bytes) in SIGNATURES {
        check(rva, bytes);
    }
    for &(rva, call) in APPLY {
        check(rva, &call);
        let delta = i32::from_le_bytes(call[1..].try_into().unwrap());
        assert_eq!((rva + 5).wrapping_add_signed(delta as isize), SET_LANGUAGE);
    }
    assert_eq!(joaat32("en"), 0x0865_9ed8);
    assert_eq!(joaat32("ru"), 0xcf07_9985);
}
