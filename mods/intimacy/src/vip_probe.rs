//! Capture native VIP prompt rows and compare them with the fallback HUD watcher.
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use windows_sys::Win32::System::{Diagnostics::Debug::ReadProcessMemory, Threading::GetCurrentProcess};

use crate::{now_ms, rva, vip_cash::THRESHOLD};

// Read only owned copies. A prompt or a property can disappear between pointer reads.
pub(super) fn read<const N: usize>(addr: usize) -> Option<[u8; N]> {
    let mut dst = [0; N];
    copy_bytes(addr, &mut dst).then_some(dst)
}

pub(super) fn copy_bytes(addr: usize, dst: &mut [u8]) -> bool {
    if !rva::is_valid_ptr(addr) { return false }
    let mut n = 0;
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), addr as *const _, dst.as_mut_ptr().cast(), dst.len(), &mut n)
    };
    ok != 0 && n == dst.len()
}

fn ptr(addr: usize) -> Option<usize> {
    let val = usize::from_le_bytes(read(addr)?);
    rva::is_valid_ptr(val).then_some(val)
}

fn mode_tag(mode: usize) -> usize {
    let base = rva::base();
    ptr(mode).and_then(|v| v.checked_sub(base)).filter(|&v| v < 0xb100000).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    id: u64,
    controls: [u16; 4],
    mode: usize,
    flags: u8,
    pub label: String,
}

fn controls(bytes: &[u8], count: u32) -> [u16; 4] {
    let mut out = [0; 4];
    for (slot, word) in out.iter_mut().zip(bytes.chunks_exact(4)).take(count as usize) {
        *slot = u16::from_le_bytes([word[0], word[1]]);
    }
    out
}

pub(super) fn pool_row(p: usize, flags: u8, label: String) -> Option<Row> {
    let data = read::<20>(p + 0x30)?;
    let count = u32::from_le_bytes(data[16..20].try_into().ok()?);
    Some(Row {
        id: u64::from_le_bytes(read(p + 0xbd0)?),
        controls: controls(&data[..16], count),
        mode: mode_tag(ptr(p + 0xc40).unwrap_or(p + 0xc08)),
        flags, label,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    src: [u32; 2],
    dst: [u32; 2],
    member: u32,
    kind: u8,
}

enum Event {
    Pool(usize, Vec<Row>),
    Hud(Row, f32),
    Property(Key, u32),
    Other(usize, [u32; 2]),
}

static NEXT: AtomicU64 = AtomicU64::new(1);
static ACTIVE: AtomicU64 = AtomicU64::new(0);
static SINK: Mutex<Option<(u64, SyncSender<(u64, Event)>)>> = Mutex::new(None);
static WINDOW: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);

pub struct Guard(u64);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = ACTIVE.compare_exchange(self.0, 0, Ordering::AcqRel, Ordering::Relaxed);
    }
}

pub fn start(club: &'static str, cash: bool) -> (Guard, Trace) {
    let id = (NEXT.fetch_add(1, Ordering::Relaxed) << 1) | u64::from(cash);
    let (tx, rx) = sync_channel(1024);
    if let Ok(mut slot) = SINK.lock() {
        *slot = Some((id, tx));
        ACTIVE.store(id, Ordering::Release);
    }
    let trace = Trace::new(id, club, rx);
    (Guard(id), trace)
}

// Never wait for the consumer, log, or acquire a game lock from a UI callback.
fn emit(id: u64, event: Event) {
    if let Ok(slot) = SINK.try_lock() {
        if let Some((current, tx)) = slot.as_ref() {
            if *current == id && tx.try_send((now_ms(), event)).is_ok() {
                return;
            }
        }
    }
    DROPPED.fetch_add(1, Ordering::Relaxed);
}

pub(super) fn pool_token() -> Option<u64> {
    let id = ACTIVE.load(Ordering::Acquire);
    (id != 0 && id & 1 == 0).then_some(id)
}

pub(super) fn pool(id: u64, count: usize, rows: Vec<Row>) {
    emit(id, Event::Pool(count, rows));
}

pub(super) fn observe_hud(prompt: usize, out: usize) {
    let token = ACTIVE.load(Ordering::Acquire);
    if token == 0 { return }
    let Some(data) = read::<0x88>(out) else { return };
    let word = |at: usize| u32::from_le_bytes([data[at], data[at+1], data[at+2], data[at+3]]);
    let label = crate::prompt::game_string(out + 0x38)
        .or_else(|| crate::prompt::game_string(out + 0x48))
        .unwrap_or_default();
    let row = Row {
        id: u64::from(word(0)) | (u64::from(word(4)) << 32),
        controls: controls(&data[0x6c..0x84], word(0x84)),
        mode: mode_tag(ptr(prompt + 0xc40).unwrap_or(prompt + 0xc08)),
        flags: data[0x30], label,
    };
    emit(token, Event::Hud(row, f32::from_bits(word(0x10))));
}

fn money_text(bytes: &[u8]) -> Option<u32> {
    let s = std::str::from_utf8(bytes.split(|&b| b == 0).next()?).ok()?.trim();
    let digits = s.trim_matches('$').trim();
    if digits.is_empty() || digits.len() > 5 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn value(data: usize, kind: u8, subtype: u8) -> Option<u32> {
    if kind == 0x0b {
        return match subtype {
            1 => money_text(&read::<16>(ptr(data)?)?),
            0 => money_text(crate::prompt::game_string(data)?.as_bytes()),
            _ => None,
        };
    }
    let bits = u32::from_le_bytes(read(data)?);
    if bits <= 1000 {
        return Some(bits);
    }
    let f = f32::from_bits(bits);
    (f >= 0.01 && f <= 1000.0).then(|| f.round() as u32)
}

pub fn property(prop: usize, pair: *const [u32; 2], dst: [u32; 2]) {
    let token = ACTIVE.load(Ordering::Acquire);
    if token & 1 == 0 { return }
    // Bound the cost of a full UI refresh, even if a menu rebuilds thousands of bindings.
    let window = now_ms() / 16;
    let limit = WINDOW.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |old| {
        if old >> 8 != window { Some((window << 8) | 1) }
        else if old & 255 < 96 { Some(old + 1) }
        else { None }
    });
    if limit.is_err() {
        DROPPED.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let Some(vtable) = ptr(prop) else { return };
    let Some(vt) = vtable.checked_sub(rva::base()).filter(|&r| r < 0xb100000) else { return };
    let Some(raw) = read::<8>(pair as usize) else { return };
    let src = [u32::from_le_bytes([raw[0],raw[1],raw[2],raw[3]]),
               u32::from_le_bytes([raw[4],raw[5],raw[6],raw[7]])];
    if vt != rva::RVA_CPAR_DATAMODEL_PROP_VTABLE {
        emit(token, Event::Other(vt, src));
        return;
    }
    // CParDataModelProperty::GetParType (+0x100b2e0) reads the descriptor through member + 8.
    let Some(desc) = ptr(prop + 0xf8).and_then(|m| ptr(m + 8)) else { return };
    let Some(meta) = read::<6>(desc + 0x18) else { return };
    let kind = meta[4];
    if !matches!(kind, 5..=9 | 0x0b) { return }
    let Some(amount) = ptr(prop + 0x100).and_then(|addr| value(addr, kind, meta[5])) else { return };
    let member = u32::from_le_bytes([meta[0],meta[1],meta[2],meta[3]]);
    emit(token, Event::Property(Key { src, dst, member, kind }, amount));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DanceRows { Choice, Dance, Other }

fn dance_rows(rows: &[Row]) -> DanceRows {
    // The title uses these pairs at both timed venues. A tip and a Continue
    // can arrive in the same batch during the transition. Continue wins.
    let has = |control| rows.iter().any(|r| r.controls.contains(&control));
    if (has(0x255) && has(0x82)) || native(rows) {
        DanceRows::Choice
    } else if has(0xad) && has(0x82) {
        DanceRows::Dance
    } else {
        DanceRows::Other
    }
}

fn native(rows: &[Row]) -> bool {
    let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
    labels.iter().any(|s| s.to_ascii_lowercase().contains("encore"))
        || crate::encore::native_choice(&labels.join(" | "))
}

#[derive(Default)]
struct Series {
    value: Option<u32>,
    decreases: u32,
    matches: u32,
    crossed: Option<u64>,
}

impl Series {
    fn record(&mut self, time: u64, amount: u32, reference: Option<u32>) -> bool {
        let old = self.value.replace(amount);
        if old == Some(amount) { return false }
        if old.is_some_and(|prev| amount < prev) {
            self.decreases += 1;
            if old.is_some_and(|prev| prev > THRESHOLD) && amount <= THRESHOLD {
                self.crossed = Some(time);
            }
        }
        if reference.is_some_and(|px| px.abs_diff(amount) <= 12) {
            self.matches += 1;
        }
        self.decreases >= 2 || self.matches > 0 || self.crossed == Some(time)
    }
}

pub struct Trace {
    id: u64,
    club: &'static str,
    rx: Receiver<(u64, Event)>,
    last_pool: Option<(usize, Vec<Row>)>,
    last_pool_ms: u64,
    last_hud: Vec<Row>,
    last_hud_ms: u64,
    last_state: Option<(bool, bool, bool)>,
    last_cash: Option<u32>,
    next_progress: u64,
    last_summary_ms: u64,
    series: HashMap<Key, Series>,
    unknown: HashMap<usize, [u32; 2]>,
    dropped: u64,
    budget: u32,
}

// The ordinary mod log is truncated on startup. Keep one trace per launch for multi-club testing.
// Only the VIP watcher threads call this writer.
fn write_trace(line: std::fmt::Arguments<'_>) {
    use std::{fs::File, io::Write, sync::OnceLock, time::{SystemTime, UNIX_EPOCH}};
    static FILE: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    let file = FILE.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        let root = if dir.file_name().is_some_and(|s| s.eq_ignore_ascii_case("bin")) { dir.parent()? } else { dir };
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        let path = root.join("logs").join(format!("vip-probe-{stamp}-{}.log", std::process::id()));
        let f = File::options().create_new(true).write(true).open(&path).ok()?;
        tracing::info!("vip-probe: writing {}", path.display());
        Some(Mutex::new(f))
    });
    if let Some(file) = file && let Ok(mut f) = file.lock() && writeln!(f, "{line}").is_ok() {
        return;
    }
    tracing::info!("{line}");
}

macro_rules! trace {
    ($($arg:tt)*) => { write_trace(format_args!($($arg)*)) };
}

impl Drop for Trace {
    fn drop(&mut self) {
        let _ = ACTIVE.compare_exchange(self.id, 0, Ordering::AcqRel, Ordering::Relaxed);
    }
}

impl Trace {
    fn new(id: u64, club: &'static str, rx: Receiver<(u64, Event)>) -> Self {
        Self {
            id, club, rx, last_pool: None, last_pool_ms: 0, last_hud: Vec::new(), last_hud_ms: 0,
            last_state: None, last_cash: None, next_progress: 0, last_summary_ms: 0, series: HashMap::new(),
            unknown: HashMap::new(), dropped: DROPPED.load(Ordering::Relaxed), budget: 240,
        }
    }

    pub(super) fn dance_rows(&self) -> DanceRows {
        self.rows_at(now_ms())
    }

    fn rows_at(&self, now: u64) -> DanceRows {
        // Prefer rendered rows. The pool is polled every 100 ms and can outlive a dismissed choice.
        if now.saturating_sub(self.last_hud_ms) <= 250 {
            let hud = dance_rows(&self.last_hud);
            if hud != DanceRows::Other { return hud; }
        }
        if now.saturating_sub(self.last_pool_ms) <= 250
            && let Some((_, rows)) = &self.last_pool
        {
            return dance_rows(rows);
        }
        DanceRows::Other
    }

    pub fn tick(&mut self, pixels: bool, stack: Option<u32>) {
        let now = now_ms();
        let mut hud = Vec::new();
        let mut progress = Vec::new();
        let id = self.id;
        if stack != self.last_cash {
            self.last_cash = stack;
            trace!("vip-probe #{id} t={now} pixel_stack={stack:?}");
        }
        let mut events = 0;
        for (t, ev) in self.rx.try_iter().take(1024) {
            events += 1;
            match ev {
                Event::Pool(count, rows) => {
                    self.last_pool_ms = t;
                    let current = (count, rows);
                    if self.last_pool.as_ref() != Some(&current) && self.budget > 0 {
                        self.budget -= 1;
                        trace!("vip-probe #{id} t={t} pool={count} rows={:x?}", current.1);
                    }
                    self.last_pool = Some(current);
                }
                Event::Hud(row, fraction) => {
                    self.last_hud_ms = t;
                    if hud.len() < 24 && !hud.contains(&row) {
                        hud.push(row);
                        progress.push(fraction);
                    }
                }
                Event::Property(key, amount) => {
                    if self.series.len() >= 256 && !self.series.contains_key(&key) { continue }
                    let series = self.series.entry(key).or_default();
                    if series.record(t, amount, stack) && self.budget > 0 && (amount > 1 || series.crossed == Some(t)) {
                        self.budget -= 1;
                        trace!("vip-probe #{id} t={t} cash={amount} pixel={stack:?} {key:x?} decreases={} matches={} crossing={:?}",
                            series.decreases, series.matches, series.crossed);
                    }
                }
                Event::Other(vt, src) => {
                    if self.unknown.len() < 12 { self.unknown.entry(vt).or_insert(src); }
                }
            }
        }
        if !hud.is_empty() || now.saturating_sub(self.last_hud_ms) > 250 {
            if hud != self.last_hud && self.budget > 0 {
                self.budget -= 1;
                trace!("vip-probe #{id} t={now} HUD rows={hud:x?} progress={progress:?}");
            }
            self.last_hud = hud;
        }
        let pool = self.last_pool.as_ref().is_some_and(|(_, rows)| native(rows));
        let rendered = native(&self.last_hud);
        let state = (pixels, pool, rendered);
        let changed = self.last_state != Some(state);
        if (pixels || pool || rendered) && id & 1 == 0 && !progress.is_empty() && now >= self.next_progress {
            self.next_progress = now + 400;
            trace!("vip-probe #{id} t={now} HUD progress={progress:?}");
        }
        if changed || now.saturating_sub(self.last_summary_ms) >= 10_000 {
            self.last_summary_ms = now;
            self.last_state = Some(state);
            let dropped = DROPPED.load(Ordering::Relaxed).wrapping_sub(self.dropped);
            trace!("vip-probe #{id} {} t={now} pixels={pixels} pool_pair={pool} hud_pair={rendered} stack={stack:?} events={events} dropped={dropped}",
                self.club);
            if id & 1 != 0 {
                let mut ranked: Vec<_> = self.series.iter().filter(|(_, s)| s.decreases > 0 || s.matches > 0).collect();
                ranked.sort_unstable_by_key(|(_, s)| std::cmp::Reverse((s.matches, s.decreases)));
                trace!("vip-probe #{id} numeric_keys={} other_vtables={:x?}", self.series.len(), self.unknown);
                for (key, s) in ranked.iter().take(4) {
                    trace!("vip-probe #{id} candidate {key:x?} value={:?} decreases={} matches={} crossing={:?}",
                        s.value, s.decreases, s.matches, s.crossed);
                }
            } else if changed && pixels {
                trace!("vip-probe #{id} at pixel onset pool={:x?} HUD={:x?} progress={progress:?}",
                    self.last_pool, self.last_hud);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(label: &str) -> Row {
        Row { id: 1, controls: [1, 0, 0, 0], flags: 1, mode: 0, label: label.to_owned() }
    }

    #[test]
    fn localized_pool_handles_missing_hud_and_expires() {
        let (_, rx) = sync_channel(1);
        let mut trace = Trace::new(0, "Delights Cabaret", rx);
        trace.last_pool_ms = 1000;
        trace.last_pool = Some((2, vec![row("Continue"), row("Exit")]));
        assert_eq!(trace.rows_at(1100), DanceRows::Choice);
        assert_eq!(trace.rows_at(1251), DanceRows::Other);
        let exit = Row { controls: [0x82, 0, 0, 0], ..row("") };
        let resume = Row { controls: [0x255, 0, 0, 0], ..row("") };
        trace.last_pool = Some((2, vec![resume, exit.clone()]));
        assert_eq!(trace.rows_at(1100), DanceRows::Choice);
        trace.last_hud_ms = 1100;
        trace.last_hud = vec![Row { controls: [0xad, 0, 0, 0], ..row("") }, exit];
        assert_eq!(trace.rows_at(1100), DanceRows::Dance);
        assert_eq!(trace.rows_at(1400), DanceRows::Other);
    }

    #[test]
    fn dance_rows_ignore_the_mod_slot_and_prioritize_the_timed_choice() {
        let control = |c| Row { controls: [c, 0, 0, 0], ..row("") };
        assert_eq!(dance_rows(&[control(0xfb), control(0x82)]), DanceRows::Other);
        assert_eq!(dance_rows(&[control(0xad), control(0x82)]), DanceRows::Dance);
        assert_eq!(dance_rows(&[control(0xad), control(0x82), control(0x255)]), DanceRows::Choice);
        assert_eq!(dance_rows(&[control(0x255)]), DanceRows::Other);
    }

    #[test]
    fn native_pair_excludes_a_single_choice_and_mod_generated_rows() {
        assert!(native(&[row("ВЫХОД"), row("ПРОДОЛЖИТЬ")]));
        assert!(native(&[row("Continue"), row("Exit")]));
        assert!(native(&[row("Private Dance Encore")]));
        assert!(!native(&[row("Exit"), row("Hold for Happy Ending (Free)")]));
        assert!(!native(&[row("ПРОДОЛЖИТЬ")]));
    }

    #[test]
    fn cash_crossing_is_independent_of_pixel_reference() {
        let mut s = Series::default();
        for (i, v) in [283, 280, 272, 270, 263, 260, 253, 250, 242].into_iter().enumerate() {
            s.record(i as u64, v, None);
        }
        assert_eq!(s.crossed, Some(7));
        assert_eq!(s.decreases, 8);
        assert_eq!(s.matches, 0);
        assert!(!s.record(10, 242, Some(242)));
        assert_eq!(s.decreases, 8);
        assert!(s.record(11, 240, Some(242)));
        assert_eq!(s.matches, 1);
    }

    #[test]
    fn supported_cash_encodings_and_invalid_data() {
        assert_eq!(money_text(b"$250"), Some(250));
        assert_eq!(money_text(b"250 $"), Some(250));
        assert_eq!(money_text(b"unrelated 125"), None);
        let price = 250u32;
        let price_f = 242f32;
        assert_eq!(value(&price as *const u32 as usize, 5, 0), Some(250));
        assert_eq!(value(&price_f as *const f32 as usize, 7, 0), Some(242));
        assert!(value(0, 5, 0).is_none());
    }

    #[test]
    fn stale_session_does_not_cancel_or_feed_a_new_dance() {
        let (old, first) = start("Delights Cabaret", false);
        let (guard, next) = start("NINE1NINE", false);
        let id = first.id;
        drop(old);
        drop(first);
        assert_eq!(pool_token(), Some(next.id));
        pool(id, 1, vec![row("Exit")]);
        assert!(next.rx.try_recv().is_err());
        pool(next.id, 1, vec![row("Continue")]);
        assert!(matches!(next.rx.try_recv(), Ok((_, Event::Pool(1, _)))));
        drop(guard);
        assert_eq!(pool_token(), None);
    }


}
