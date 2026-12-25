//! File-only personality diagnostics using the shared NPC focus hook.
//! Only the script thread resolves entity handles. The writer receives owned snapshots.
use crate::{
    flirt, focus,
    math::{Vec3, joaat32},
    rva,
    vip_probe::read,
};
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};

const RANGE: f32 = 25.0;
const OFF: u8 = 0;
const WALK: u8 = 1;
const LT: u8 = 2;
const MOUSE: u8 = 3;
const KEY: u8 = 4;

fn mode_for_input(active: bool, lt: bool, aim: Option<i32>) -> u8 {
    if !active {
        OFF
    } else if lt {
        LT
    } else {
        match aim {
            Some(crate::keybinds::VK_RBUTTON) => MOUSE,
            Some(_) => KEY,
            None => WALK,
        }
    }
}
pub(super) fn poll(now: u64, active: bool, lt: bool, aim: Option<i32>) {
    frame(now, mode_for_input(active, lt, aim));
}
pub fn stop(now: u64) {
    frame(now, OFF)
}

static LAST_FRAME: AtomicU64 = AtomicU64::new(0);
static LAST_UPDATE: AtomicU64 = AtomicU64::new(0);
static STAGE: AtomicU8 = AtomicU8::new(0);

#[repr(u8)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Stage {
    OutsidePump,
    WaitingForNatives,
    Tasks,
    Flirt,
    Personality,
    Unlocking,
}

pub(crate) fn stage(stage: Stage) {
    STAGE.store(stage as u8, Ordering::Release);
}

// The frame hook and the native unlock callback can stall independently of UpdateAll.
// The log writer must never take a game lock to inspect either of them.
macro_rules! activity_marker {
    ($name:ident, $slot:ident, $set:ident, $read:ident, $($step:ident),+) => {
        #[repr(u8)]
        pub(crate) enum $name { Outside, $($step),+ }

        static $slot: AtomicU8 = AtomicU8::new($name::Outside as u8);

        pub(crate) fn $set(step: $name) {
            $slot.store(step as u8, Ordering::Release);
        }

        fn $read() -> &'static str {
            const NAMES: &[&str] = &["Outside", $(stringify!($step)),+];
            NAMES[$slot.load(Ordering::Acquire) as usize]
        }
    };
}

activity_marker!(FrameStep, FRAME_STEP, frame_step, read_frame_step,
    Input, Focus, Prompts, Companion, VipInput, Club, Escort, Flirt, Scene, Camera, GameCamera);
activity_marker!(UnlockStep, UNLOCK_STEP, unlock_step, read_unlock_step,
    Clothing, Companion, Fappages, Pester, Escort, Club, Strangers);

pub(crate) fn update_started() {
    LAST_UPDATE.store(crate::now_ms(), Ordering::Release);
}

fn stall(now: u64, frame: u64, update: u64) -> bool {
    frame != 0 && update != 0 && now.saturating_sub(frame.min(update)) >= 1200
}

static INPUT: AtomicU8 = AtomicU8::new(OFF);
static NEXT: AtomicU64 = AtomicU64::new(0);
static REQUEST: AtomicU8 = AtomicU8::new(0);
static STATE: OnceLock<Mutex<Probe>> = OnceLock::new();

pub fn install(base: usize) {
    for (offset, bytes) in LOG_SIGNATURES {
        if !rva::check_bytes(base + offset, bytes) {
            tracing::warn!(
                "npc-probe: personality layout mismatch at {offset:x}, disabling file logging"
            );
            return;
        }
    }
    let (tx, rx) = mpsc::sync_channel(512);
    if let Err(e) = std::thread::Builder::new()
        .name("npc-probe".into())
        .spawn(move || write_log(rx))
    {
        tracing::error!("npc-probe: writer failed: {e}");
        return;
    }
    let _ = STATE.set(Mutex::new(Probe {
        tx,
        queue: Vec::new(),
        scan_at: 0,
        club: None,
        focused: None,
        lost: 0,
        last_mode: OFF,
    }));
}

fn frame(now: u64, mode: u8) {
    if STATE.get().is_none() {
        return;
    }
    let changed = INPUT.swap(mode, Ordering::AcqRel) != mode;
    LAST_FRAME.store(if mode == OFF { 0 } else { now }, Ordering::Release);
    if changed || (mode != OFF && now >= NEXT.load(Ordering::Relaxed)) {
        NEXT.store(now + if mode >= LT { 80 } else { 130 }, Ordering::Relaxed);
        REQUEST.store(1, Ordering::Release);
    }
}
pub fn pending() -> bool {
    REQUEST.load(Ordering::Acquire) != 0
}

pub fn pump(now: u64, target: Option<&focus::Target>) {
    let Some(state) = STATE.get() else { return };
    let Ok(mut probe) = state.try_lock() else {
        return;
    };
    if REQUEST.swap(0, Ordering::AcqRel) != 0 {
        probe.step(now, INPUT.load(Ordering::Relaxed), target);
    }
}

fn ptr(addr: usize) -> Option<usize> {
    let p = usize::from_le_bytes(read(addr)?);
    rva::is_valid_ptr(p).then_some(p)
}
fn word(addr: usize) -> Option<u32> {
    Some(u32::from_le_bytes(read(addr)?))
}
fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

// Mirror the checked game accessors. Avoid invoking unverified native functions or
// retaining component pointers past this pump. All directory reads use ReadProcessMemory.
struct Directory {
    stride: usize,
    indices: usize,
    pools: usize,
}
impl Directory {
    fn load(base: usize) -> Option<Self> {
        let stride = word(base + 0xabbeecc)? as usize;
        if !(0x34..=4096).contains(&stride) {
            return None;
        }
        Some(Self {
            stride,
            indices: ptr(base + 0xabbeed8)?,
            pools: ptr(base + 0xabbeee8)?,
        })
    }
    fn get(&self, handle: u32, slot: usize) -> Option<usize> {
        if handle & 0x3e0000 != 0x60000 || slot >= self.stride {
            return None;
        }
        let idx = (handle as usize & 0x1ffff) * self.stride + slot;
        let item = u16::from_le_bytes(read(self.indices + idx * 2)?);
        if item == u16::MAX {
            return None;
        }
        let pool = self.pools + slot * 16;
        let size = usize::from_le_bytes(read(pool + 8)?);
        if !(1..=0x100000).contains(&size) {
            return None;
        }
        let addr = ptr(pool)? + size * item as usize;
        rva::is_valid_ptr(addr).then_some(addr)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Definition {
    id: u32,
    flags: u32,
    bravery: u32,
    behaviour: u32,
    witness: u32,
    behaviours: u32,
    emotion: u32,
}
impl Definition {
    fn decode(index: u16, data: &[u8; 0xd0]) -> Option<Self> {
        if u32_at(data, 0) != u32::from(index) {
            return None;
        }
        Some(Self {
            id: u32_at(data, 4),
            flags: u32_at(data, 0x74),
            bravery: u32_at(data, 0x1c),
            behaviour: u32_at(data, 0x4c),
            witness: u32_at(data, 0x50),
            behaviours: u32_at(data, 0x98),
            emotion: u32_at(data, 0xcc),
        })
    }
    fn load(base: usize, index: u16) -> Option<Self> {
        let n = word(base + 0x909999c)?;
        if n > 32768 || u32::from(index) >= n {
            return None;
        }
        let slot = ptr(base + 0x90999a0)? + index as usize * 8;
        let p = ptr(slot)?;
        Self::decode(index, &read(p)?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Data {
    index: Option<u16>,
    def: Option<Definition>,
    personality: Option<u32>,
    assigned: Option<u32>,
    profile: Option<u32>,
    male: Option<bool>,
}
fn inspect(dir: &Directory, handle: u32) -> Data {
    let req = dir.get(handle, 0x12);
    let index = req.and_then(|p| read(p + 0x15c)).map(u16::from_le_bytes);
    Data {
        index,
        def: index.and_then(|i| Definition::load(rva::base(), i)),
        personality: dir.get(handle, 2).and_then(|p| word(p + 0x2f0)),
        assigned: req.and_then(|p| word(p + 0x138)),
        profile: req
            .and_then(|p| ptr(p + 0x88))
            .and_then(|p| word(p + 0x118)),
        male: req.and_then(|p| read::<1>(p + 0x2b)).map(|v| v[0] & 8 != 0),
    }
}

fn label(id: Option<u32>) -> String {
    let Some(id) = id else {
        return "unavailable".into();
    };
    if id == 0 {
        return "unset".into();
    }
    for name in [
        "Timid",
        "Aggressive",
        "Shouter",
        "Shover",
        "Gang",
        "Default",
        "None",
        "Law",
        "Guard",
        "Criminal",
        "Player",
        "Animal",
        "Passive",
        "Aggro",
        "Military",
        "Standard_Ped",
        "Gym_Bro",
        "Dirty_Cop",
        "Coastguard",
        "Player_Jason",
        "Player_Lucia",
    ] {
        if joaat32(name) == id {
            return name.replace('_', " ");
        }
    }
    format!("{id:08X}")
}
fn traits(flags: u32) -> String {
    let mut names = Vec::new();
    let mut unknown = flags;
    for (bit, name) in [
        (14, "Timid"),
        (13, "Aggressive"),
        (11, "Shover"),
        (10, "Shouter"),
        (1, "Police"),
        (6, "Aggressive gang"),
        (9, "Tourist"),
        (16, "S4S"),
        (22, "Criminal"),
    ] {
        if flags & (1 << bit) != 0 {
            names.push(name);
            unknown &= !(1 << bit);
        }
    }
    let mut text = names.join(" / ");
    if unknown != 0 {
        text.push_str(&format!(" +{unknown:X}"));
    }
    if text.is_empty() {
        "No flags".into()
    } else {
        text.trim().into()
    }
}
fn raw(id: Option<u32>) -> String {
    id.map_or_else(|| "-".into(), |v| format!("{v:08X}"))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Nearby,
    Interaction,
    Social,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    handle: u32,
    model: u64,
}
#[derive(Clone, Copy)]
struct Sample {
    who: Identity,
    data: Data,
    source: Source,
    club: Option<&'static str>,
    pos: Vec3,
    distance: f32,
    now: u64,
}
fn identity(p: usize) -> Option<Identity> {
    if !rva::is_ped_live(p) {
        return None;
    }
    let model = ptr(p + rva::ENT_MODEL_INFO_OFF)?;
    if !matches!(word(model + rva::MI_SPECIES_OFF)?, 0 | 0xf6a70676) {
        return None;
    }
    Some(Identity {
        handle: rva::entity_handle(p)?,
        model: rva::ped_model_key64(p)?,
    })
}
fn sample(
    dir: &Directory,
    p: usize,
    origin: Vec3,
    source: Source,
    club: Option<&'static str>,
    now: u64,
) -> Option<Sample> {
    let who = identity(p)?;
    let pos = rva::entity_world_pos(p)?;
    let distance = pos.dist(origin);
    if !distance.is_finite()
        || (source == Source::Nearby && distance > RANGE)
        || rva::is_ped_dead_or_dying(p)
    {
        return None;
    }
    let data = inspect(dir, who.handle);
    if !rva::is_ped_live(p) || rva::entity_handle(p) != Some(who.handle) {
        return None;
    }
    Some(Sample {
        who,
        data,
        source,
        club,
        pos,
        distance,
        now,
    })
}

enum Event {
    Input(u64, u8),
    Read(Sample),
    Released(u64),
    Dropped(u64),
}
struct Probe {
    tx: mpsc::SyncSender<Event>,
    queue: Vec<(usize, u32)>,
    scan_at: u64,
    club: Option<&'static str>,
    focused: Option<Sample>,
    lost: u64,
    last_mode: u8,
}
impl Probe {
    fn send(&mut self, event: Event) {
        if self.lost != 0 && self.tx.try_send(Event::Dropped(self.lost)).is_ok() {
            self.lost = 0
        }
        if self.tx.try_send(event).is_err() {
            self.lost = self.lost.saturating_add(1);
        }
    }
    fn record_focus(&mut self, now: u64, next: Option<Sample>) {
        if let Some(old) = self.focused {
            if next.is_some_and(|s| !changed(old, s) && old.source == s.source) {
                return;
            }
            if next.is_none_or(|s| s.who != old.who) {
                self.send(Event::Released(now));
            }
        }
        self.focused = next;
        if let Some(s) = next {
            self.send(Event::Read(s));
        }
    }
    fn step(&mut self, now: u64, mode: u8, target: Option<&focus::Target>) {
        if self.last_mode != mode {
            if mode >= LT || self.last_mode >= LT {
                self.send(Event::Input(now, mode));
            }
            self.last_mode = mode;
        }
        let inputs = || {
            if mode == OFF {
                return None;
            }
            let player = rva::local_player_ped().filter(|&p| rva::is_ped_live(p))?;
            Some((
                player,
                rva::entity_world_pos(player)?,
                Directory::load(rva::base())?,
            ))
        };
        let Some((player, origin, dir)) = inputs() else {
            self.record_focus(now, None);
            self.queue.clear();
            self.scan_at = 0;
            return;
        };
        if now >= self.scan_at && self.queue.is_empty() {
            self.club = flirt::detect_club_context(origin);
            self.scan_at = now + 1000;
            rva::for_each_live_ped(player, |p, pos, _| {
                if pos.dist(origin) <= RANGE
                    && let Some(h) = rva::entity_handle(p)
                {
                    self.queue.push((p, h))
                }
            });
        }
        let selected = target
            .filter(|t| mode >= LT && t.player == player)
            .and_then(|t| {
                let source = match t.source {
                    focus::Source::Interaction => Source::Interaction,
                    focus::Source::Social => Source::Social,
                };
                sample(&dir, t.ped, origin, source, self.club, now)
                    .filter(|s| s.who.handle == t.handle)
            });
        self.record_focus(now, selected);
        for _ in 0..6 {
            let Some((p, h)) = self.queue.pop() else {
                break;
            };
            if p == player || !rva::is_ped_live(p) || rva::entity_handle(p) != Some(h) {
                continue;
            }
            if let Some(record) = sample(&dir, p, origin, Source::Nearby, self.club, now)
                && record.who.handle == h
            {
                self.send(Event::Read(record));
            }
        }
    }
}

fn open_log() -> std::io::Result<std::fs::File> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let root = focus::runner_dir()?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dir = root.join("logs");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!(
        "npc-personality-{stamp}-{}.log",
        std::process::id()
    ));
    let file = std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(&path)?;
    tracing::info!("npc-probe: writing {}", path.display());
    Ok(file)
}

fn report(s: Sample) -> String {
    let d = s.data;
    let def = d.def;
    let gender = match d.male {
        Some(true) => "M",
        Some(false) => "F",
        None => "?",
    };
    let who = s.who;
    format!(
        "t={} source={:?} venue={:?} handle={:08X} model={:016X} sex={} xyz={:.1},{:.1},{:.1} dist={:.1} index={:?} type={} flags={} traits={:?} ai={} ai_name={:?} assigned={} profile={} bravery={} behaviour={} witness={} behaviour_flags={} emotion={}",
        s.now,
        s.source,
        s.club.unwrap_or("outside recognized clubs"),
        who.handle,
        who.model,
        gender,
        s.pos.x,
        s.pos.y,
        s.pos.z,
        s.distance,
        d.index,
        raw(def.map(|v| v.id)),
        raw(def.map(|v| v.flags)),
        def.map(|v| traits(v.flags)),
        raw(d.personality),
        label(d.personality),
        raw(d.assigned),
        raw(d.profile),
        raw(def.map(|v| v.bravery)),
        raw(def.map(|v| v.behaviour)),
        raw(def.map(|v| v.witness)),
        raw(def.map(|v| v.behaviours)),
        raw(def.map(|v| v.emotion))
    )
}
fn changed(old: Sample, new: Sample) -> bool {
    old.who != new.who
        || old.data != new.data
        || old.club != new.club
        || new.now.saturating_sub(old.now) >= 15000
}
fn write_log(rx: mpsc::Receiver<Event>) {
    let mut file = open_log()
        .map_err(|e| tracing::warn!("npc-probe: file unavailable, using mod log: {e}"))
        .ok();
    let mut seen: HashMap<u32, Sample> = HashMap::new();
    let mut log = |line: String| {
        if let Some(f) = &mut file {
            if writeln!(f, "{line}").is_ok() {
                return;
            }
            file = None;
            tracing::warn!("npc-probe: write failed, switching to mod log");
        }
        tracing::info!("npc-probe: {line}");
    };
    log("NPC personality probe | time in ms | Interaction / Social = native target, Nearby = 25m | - = missing | IDs and masks in hex".into());
    let mut stalled = false;
    loop {
        let ev = rx.recv_timeout(std::time::Duration::from_millis(500));
        let now = crate::now_ms();
        let frame = LAST_FRAME.load(Ordering::Acquire);
        let update = LAST_UPDATE.load(Ordering::Acquire);
        let stale = stall(now, frame, update);
        if stale != stalled {
            let code = STAGE.load(Ordering::Acquire);
            let stage = [
                Stage::OutsidePump,
                Stage::WaitingForNatives,
                Stage::Tasks,
                Stage::Flirt,
                Stage::Personality,
                Stage::Unlocking,
            ]
            .into_iter()
            .find(|s| *s as u8 == code);
            log(format!(
                "t={now} stalled={stale} last_frame={frame} last_update={update} stage={stage:?} frame_step={} unlock_step={}",
                read_frame_step(), read_unlock_step()
            ));
            stalled = stale;
        }
        let ev = match ev {
            Ok(ev) => ev,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match ev {
            Event::Read(s) => {
                if s.source == Source::Nearby {
                    if seen.get(&s.who.handle).is_some_and(|&old| !changed(old, s)) {
                        continue;
                    }
                    if seen.len() >= 4096 {
                        seen.retain(|_, old| s.now.saturating_sub(old.now) < 30000);
                    }
                    seen.insert(s.who.handle, s);
                }
                log(report(s));
            }
            Event::Input(t, mode) => {
                let key = match mode {
                    LT => "LT",
                    MOUSE => "RMB",
                    KEY => "aim_key",
                    _ => "released",
                };
                log(format!("t={t} focus_input={key}"));
            }
            Event::Released(t) => log(format!("t={t} focus_end")),
            Event::Dropped(n) => log(format!("queue_full dropped={n}")),
        }
    }
}
const LOG_SIGNATURES: &[(usize, &[u8])] = &[
    (
        0x04ef6450,
        &[
            0x48, 0x8b, 0x15, 0x49, 0x35, 0x1a, 0x04, 0x48, 0x0f, 0xbf, 0xc1, 0x89, 0xc0, 0x48,
            0x8b, 0x04, 0xc2, 0xc3,
        ],
    ),
    (0x04e59172, &[0x83, 0xc1, 0x12, 0x0f, 0xb7, 0x04, 0x48]),
    (0x04f01422, &[0x83, 0xc1, 0x02, 0x0f, 0xb7, 0x04, 0x48]),
    (0x00f157a2, &[0x0f, 0xb7, 0x88, 0x5c, 0x01, 0x00, 0x00]),
    (0x013ca0a3, &[0x48, 0x8b, 0x88, 0x88, 0x00, 0x00, 0x00]),
    (0x013ca215, &[0x8b, 0x81, 0x18, 0x01, 0x00, 0x00]),
    (0x02549f41, &[0x0f, 0xb7, 0x40, 0x74, 0xb9, 0x98, 0x6b]),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_and_unlock_markers_are_independent() {
        frame_step(FrameStep::Club);
        unlock_step(UnlockStep::Escort);
        assert_eq!(read_frame_step(), "Club");
        assert_eq!(read_unlock_step(), "Escort");
        unlock_step(UnlockStep::Outside);
        assert_eq!(read_frame_step(), "Club");
        assert_eq!(read_unlock_step(), "Outside");
        frame_step(FrameStep::Outside);
        assert_eq!(read_frame_step(), "Outside");
    }

    #[test]
    fn stall_detection_requires_active_input_and_checks_both_threads() {
        assert!(!stall(3000, 0, 1000));
        assert!(!stall(3000, 1000, 0));
        assert!(!stall(3000, 2950, 3005));
        assert!(stall(3000, 1000, 2950));
        assert!(stall(3000, 2950, 1000));
    }

    #[test]
    fn larp_focus_is_independent_of_keyboard_pad_suppression() {
        let keys =
            focus::aim_keys("# Larp controls\nfocus = CAPSLOCK\naim_key = Z ; alternative trigger");
        assert_eq!(keys, [90, 2]);
        let mut latch = crate::KeyLatch::new();
        latch.cur[2] = true;
        assert!(latch.any_keyboard_key_held());
        let aim = keys.iter().copied().find(|&k| latch.held(k));
        assert_eq!(mode_for_input(true, false, aim), MOUSE);
        assert_eq!(mode_for_input(true, false, Some(90)), KEY);
        assert_eq!(mode_for_input(true, true, None), LT);
        assert_eq!(mode_for_input(false, true, aim), OFF);
        assert_eq!(mode_for_input(true, false, None), WALK);
        assert_eq!(focus::aim_keys("aim_key=Mouse4, Z"), [5, 90]);
        assert_eq!(focus::aim_keys(""), [2]);
    }

    fn example() -> Sample {
        let mut row = [0u8; 0xd0];
        row[..4].copy_from_slice(&12u32.to_le_bytes());
        row[4..8].copy_from_slice(&joaat32("standard_ped").to_le_bytes());
        row[0x74..0x78].copy_from_slice(&0x4000u32.to_le_bytes());
        row[0x98..0x9c].copy_from_slice(&0x8640u32.to_le_bytes());
        assert!(Definition::decode(13, &row).is_none());
        let data = Data {
            def: Definition::decode(12, &row),
            personality: Some(joaat32("timid")),
            profile: Some(42),
            ..Data::default()
        };
        Sample {
            who: Identity {
                handle: 0x860082,
                model: 1,
            },
            data,
            source: Source::Interaction,
            club: Some("NINE1NINE"),
            pos: Vec3::ZERO,
            distance: 2.,
            now: 100,
        }
    }
    #[test]
    fn native_definition_flags_and_interaction_id_remain_separate() {
        let mut s = example();
        s.data.personality = Some(joaat32("aggressive"));
        let line = report(s);
        for field in [
            "type=A122F760",
            "flags=00004000",
            "ai=C91D8B07",
            "profile=0000002A",
            "behaviour_flags=00008640",
            "NINE1NINE",
        ] {
            assert!(line.contains(field), "{field}: {line}")
        }
        assert_eq!(traits(0x800), "Shover");
        assert_eq!(traits(0x400), "Shouter");
        assert_eq!(traits(0x2000), "Aggressive");
        assert_eq!(traits(0x4001), "Timid +1");
        assert_ne!(label(None), label(Some(0)));
        assert_ne!(label(Some(0)), label(Some(joaat32("none"))));
    }
    #[test]
    fn recording_tracks_changes_reuse_and_periodic_samples() {
        let old = example();
        assert!(!changed(old, old));
        assert!(changed(old, Sample { now: 15100, ..old }));
        assert!(changed(old, Sample { club: None, ..old }));
        let mut next = old;
        next.data.profile = None;
        assert!(changed(old, next));
        next = old;
        next.who.model += 1;
        assert!(changed(old, next));
    }
    #[test]
    fn focus_ends_on_release_or_replacement() {
        let (tx, rx) = mpsc::sync_channel(4);
        let s = example();
        let mut p = Probe {
            tx,
            queue: Vec::new(),
            scan_at: 0,
            club: None,
            focused: Some(s),
            lost: 0,
            last_mode: OFF,
        };
        p.record_focus(1000, Some(s));
        assert!(rx.try_recv().is_err());
        p.record_focus(1100, None);
        assert!(matches!(rx.try_recv(), Ok(Event::Released(1100))));
        assert!(p.focused.is_none());
        p.record_focus(1200, None);
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn directory_reads_only_valid_ped_components() {
        let mut slots = [u16::MAX; 128];
        let mut pool = [0usize; 104];
        let data = [1u64, 2];
        slots[64 + 0x12] = 1;
        pool[0x12 * 2] = data.as_ptr() as usize;
        pool[0x12 * 2 + 1] = 8;
        let d = Directory {
            stride: 64,
            indices: slots.as_ptr() as usize,
            pools: pool.as_ptr() as usize,
        };
        assert_eq!(d.get(0x860001, 0x12), Some(pool[0x12 * 2] + 8));
        assert_eq!(d.get(0x860001, 0x33), None);
        assert_eq!(d.get(0x800001, 0x12), None);
        assert_eq!(d.get(0x860001, 64), None);
    }
    #[test]
    #[ignore = "requires installed game executable"]
    fn native_layout_matches_game() {
        let path = std::path::PathBuf::from(std::env::var_os("VISF_TEST_GAME").unwrap())
            .join("game_scarlett_master.exe");
        let file = std::fs::read(path).unwrap();
        let pe = u32_at(&file, 0x3c) as usize;
        let section =
            pe + 24 + u16::from_le_bytes(file[pe + 20..pe + 22].try_into().unwrap()) as usize;
        assert_eq!(&file[section..section + 5], b".text");
        for (rva, expected) in LOG_SIGNATURES {
            let at =
                rva - u32_at(&file, section + 12) as usize + u32_at(&file, section + 20) as usize;
            assert_eq!(&file[at..at + expected.len()], *expected, "{rva:x}");
        }
    }
}
