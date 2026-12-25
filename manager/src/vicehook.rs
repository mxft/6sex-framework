use super::{App, Layout, UniversalPackage, file_hash, sha256_file, temp_sibling};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const DLL: &str = "mods/ViceHook.dll";
const RELEASES: &str = include_str!("../vicehook-releases.txt");

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Missing,
    Vise,
    Bundled,
    Older,
    External,
    Disabled,
}

fn disabled(path: &Path) -> bool {
    [".off", ".disabled"]
        .iter()
        .any(|suffix| temp_sibling(path, suffix).exists())
}

fn classify(hash: &str) -> State {
    let mut releases = RELEASES
        .lines()
        .rev()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(' '));
    if releases.next().is_some_and(|(current, _)| hash == current) {
        State::Bundled
    } else if releases.any(|(older, _)| hash == older) {
        State::Older
    } else {
        State::External
    }
}

pub fn inspect(layout: &Layout, app: Option<&App>) -> State {
    let dll = layout.home.join(DLL);
    if dll.is_file() {
        let hash = match app {
            Some(app) => file_hash(app, &dll),
            None => sha256_file(&dll).ok(),
        };
        return hash.as_deref().map_or(State::External, classify);
    }
    let alternate = layout.dir.join(DLL);
    if alternate.is_file() {
        return State::External;
    }
    if disabled(&dll) || disabled(&alternate) {
        return State::Disabled;
    }
    if layout.vise_proxy() && layout.dir.join("ViceHook.dll").is_file() {
        return State::Vise;
    }
    State::Missing
}

pub fn current(app: &App, layout: &Layout, package: Option<&UniversalPackage>) -> bool {
    match inspect(layout, Some(app)) {
        State::External | State::Disabled | State::Vise => true,
        State::Older | State::Missing => false,
        State::Bundled => package.is_none_or(|u| {
            u.hook_files.iter().all(|(rel, want)| {
                if !shared(Path::new(rel)) {
                    return false;
                }
                let path = layout.home.join(rel);
                if rel.ends_with(".asi") {
                    return path.is_file() || disabled(&path);
                }
                file_hash(app, &path).is_some_and(|got| got.eq_ignore_ascii_case(want))
            })
        }),
    }
}

fn shared(rel: &Path) -> bool {
    [
        DLL,
        "mods/ViceLua.asi",
        "mods/ViceLuau.asi",
        "mods/ViceHook-licenses/LICENSE",
        "mods/ViceHook-licenses/NOTICE.md",
    ]
    .iter()
    .any(|name| rel == Path::new(name))
}

// ViceHook is shared by other mods. Keep it outside Restore and write the DLL last.
pub fn prepare(layout: &Layout, plan: &mut Vec<(usize, PathBuf, bool)>) {
    let state = inspect(layout, None);
    plan.retain_mut(|(_, rel, track)| {
        if !shared(rel) {
            return true;
        }
        if matches!(state, State::External | State::Disabled | State::Vise) {
            return false;
        }
        *track = false;
        if rel == Path::new(DLL) {
            return state != State::Bundled;
        }
        let dest = layout.home.join(&*rel);
        if rel.extension().is_some_and(|x| x == "asi") {
            return !dest.exists() && !disabled(&dest);
        }
        true
    });
    plan.sort_by_key(|(_, rel, _)| rel == Path::new(DLL));
}
