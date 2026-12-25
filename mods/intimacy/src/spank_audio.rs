//! Scene and dance workers own their XAudio2 voices and sample memory.
use crate::audio::TouchReceipt;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;
use windows::Win32::Media::Audio::{
    AudioCategory_GameEffects, WAVE_FORMAT_PCM, WAVEFORMATEX, XAudio2::*,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{HRESULT, Interface, PCWSTR};

const BYTES: usize = 48_000; // 500 ms mono, signed PCM16 at 48 kHz.
const MAX_DELAY_MS: u64 = 160;
const HIGH_COUNT: usize = 3;
const STANDARD_COUNT: usize = 4;
const SCENE_GAINS: [f32; 4] = [0.0, 0.08, 0.14, 0.21];
static VOLUME: AtomicUsize = AtomicUsize::new(2);

pub(super) fn volume() -> usize {
    VOLUME.load(Ordering::Relaxed)
}

pub(super) fn set_volume(index: usize) {
    VOLUME.store(index.min(SCENE_GAINS.len() - 1), Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Scene,
    Dance,
}

const GAIN: f32 = 0.35;
const TOUCH_GAIN: f32 = 0.20;
const STREAM_MASK: u32 = 0x1fff_ffff;

type Key = (u32, u32);
type Bank = HashMap<Key, Vec<u8>>;

fn parse_bank(bytes: &[u8]) -> Option<Bank> {
    let mut data = bytes.strip_prefix(b"TCH1")?;
    let mut bank = Bank::new();
    while !data.is_empty() {
        let header = data.split_off(..12)?;
        let word = |i| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
        let (voice, stream, len) = (word(0), word(4), word(8) as usize);
        if voice == 0 || stream == 0 || stream > STREAM_MASK || len == 0 || len % 2 != 0 {
            return None;
        }
        let pcm = data.split_off(..len)?;
        if bank.insert((voice, stream), pcm.to_vec()).is_some() {
            return None;
        }
    }
    (!bank.is_empty()).then_some(bank)
}

enum Event {
    Impact(u64, f32),
    Touch(u64, Key, SyncSender<u64>),
}

#[derive(Clone)]
pub(super) struct Channel {
    tx: SyncSender<Event>,
    bank: Arc<OnceLock<Bank>>,
    last_voice: Arc<AtomicU64>,
    worker: Weak<()>,
}

fn impact_gain(strength: f32) -> f32 {
    GAIN * if strength.is_finite() {
        strength.clamp(0.75, 1.2)
    } else {
        1.0
    }
}

impl Channel {
    pub(super) fn is_alive(&self) -> bool {
        self.worker.strong_count() != 0
    }

    pub(super) fn impact(&self, now: u64, strength: f32) {
        if let Err(e) = self.tx.try_send(Event::Impact(now, strength)) {
            tracing::warn!("intimacy[audio] impact unavailable: {e}");
        }
    }

    pub(super) fn unresolved(&self, now: u64) -> Option<TouchReceipt> {
        let last = self.last_voice.load(Ordering::Acquire);
        if last == 0 {
            return None;
        }
        let previous = ((last >> 32) as u32, last as u32);
        let key = alternate(
            self.bank.get()?,
            Some(previous),
            RandomState::new().hash_one(now),
        )?;
        self.touch(now, key.0, key.1)
    }

    pub(super) fn touch(&self, now: u64, voice: u32, wave: u32) -> Option<TouchReceipt> {
        let key = (voice, wave & STREAM_MASK);
        if !self.is_alive() || !self.bank.get()?.contains_key(&key) {
            return None;
        }
        let (ack, receipt) = mpsc::sync_channel(1);
        self.tx.try_send(Event::Touch(now, key, ack)).ok()?;
        Some(receipt)
    }
}

#[link(name = "xaudio2_9.dll", kind = "raw-dylib", modifiers = "+verbatim")]
unsafe extern "system" {
    fn XAudio2Create(engine: *mut *mut core::ffi::c_void, flags: u32, processor: u32) -> HRESULT;
}

struct Output {
    engine: IXAudio2,
    master: Option<IXAudio2MasteringVoice>,
    source: Option<IXAudio2SourceVoice>,
    speech: Option<IXAudio2SourceVoice>,
    bank: Arc<OnceLock<Bank>>,
    samples: Vec<Vec<u8>>,
}

impl Drop for Output {
    fn drop(&mut self) {
        // DestroyVoice waits for XAudio2 to stop reading the borrowed sample memory.
        unsafe {
            if let Some(source) = &self.source {
                source.DestroyVoice();
            }
            if let Some(speech) = &self.speech {
                speech.DestroyVoice();
            }
            if let Some(master) = &self.master {
                master.DestroyVoice();
            }
        }
    }
}

fn read_take(dir: &std::path::Path, prefix: &str, take: usize) -> std::io::Result<Vec<u8>> {
    let path = dir.join(format!("FOLEY_HAND_SLAP_BUTT_{prefix}{take:02}.pcm"));
    let pcm = std::fs::read(&path)?;
    if pcm.len() != BYTES || !pcm.iter().any(|&v| v != 0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("invalid impact sample {}", path.display()),
        ));
    }
    Ok(pcm)
}

fn load_samples(dir: &std::path::Path, mode: Mode) -> std::io::Result<Vec<Vec<u8>>> {
    if mode == Mode::Dance {
        return (1..=HIGH_COUNT)
            .map(|i| read_take(dir, "HIGH_", i))
            .collect();
    }
    let mut samples = Vec::with_capacity(STANDARD_COUNT);
    for i in 1..=STANDARD_COUNT {
        match read_take(dir, "", i) {
            Ok(pcm) => samples.push(pcm),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::warn!("intimacy[audio] {e}"),
        }
    }
    if samples.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no valid Standard takes for scene impacts",
        ));
    }
    tracing::info!(
        "intimacy[audio] loaded {} Standard scene impact takes",
        samples.len()
    );
    Ok(samples)
}

impl Output {
    fn open(
        dir: &std::path::Path,
        mode: Mode,
        speech_gain: f32,
        bank: Arc<OnceLock<Bank>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let samples = load_samples(dir, mode)?;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: 48_000,
            nAvgBytesPerSec: 96_000,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        unsafe {
            let mut raw = std::ptr::null_mut();
            XAudio2Create(&mut raw, 0, XAUDIO2_ANY_PROCESSOR).ok()?;
            let mut out = Self {
                engine: IXAudio2::from_raw(raw),
                master: None,
                source: None,
                speech: None,
                bank,
                samples,
            };
            out.engine.CreateMasteringVoice(
                &mut out.master,
                0,
                0,
                0,
                PCWSTR::null(),
                None,
                AudioCategory_GameEffects,
            )?;
            out.engine
                .CreateSourceVoice(&mut out.source, &format, 0, 1.0, None, None, None)?;
            out.source.as_ref().ok_or("no impact voice")?;
            if mode == Mode::Dance
                && let Err(e) = out.load_speech(dir, &format, speech_gain)
            {
                tracing::warn!("intimacy[spank] touch output unavailable: {e}");
            }
            Ok(out)
        }
    }

    fn load_speech(
        &mut self,
        dir: &std::path::Path,
        format: &WAVEFORMATEX,
        gain: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let bytes = std::fs::read(dir.join("touch.bank"))?;
        let bank = parse_bank(&bytes).ok_or("invalid touch bank")?;
        unsafe {
            self.engine
                .CreateSourceVoice(&mut self.speech, format, 0, 1.0, None, None, None)?;
            self.speech
                .as_ref()
                .ok_or("no touch voice")?
                .SetVolume(gain, 0)?;
        }
        tracing::info!(
            "intimacy[spank] loaded {} voice-specific touch clips",
            bank.len()
        );
        self.bank.set(bank).map_err(|_| "duplicate touch bank")?;
        Ok(())
    }

    fn play(&self, index: usize, gain: f32) -> windows::core::Result<()> {
        let source = self.source.as_ref().unwrap();
        unsafe {
            // The audible transient ends within 100 ms. Replace the 500 ms tail
            // so fast animations never wait behind a previous buffer.
            source.Stop(0, 0)?;
            source.FlushSourceBuffers()?;
            source.SetVolume(gain, 0)?;
            Self::submit(source, &self.samples[index])?;
            source.Start(0, 0)
        }
    }

    fn react(&self, key: Key) -> windows::core::Result<()> {
        let clip = &self.bank.get().unwrap()[&key];
        let voice = self.speech.as_ref().unwrap();
        unsafe {
            // A new reaction replaces a long line without cutting off the impact.
            voice.Stop(0, 0)?;
            voice.FlushSourceBuffers()?;
            Self::submit(voice, clip)?;
            voice.Start(0, 0)
        }
    }

    // The sample must remain valid until DestroyVoice. Both banks are owned by Output.
    unsafe fn submit(source: &IXAudio2SourceVoice, clip: &[u8]) -> windows::core::Result<()> {
        let buf = XAUDIO2_BUFFER {
            Flags: XAUDIO2_END_OF_STREAM,
            AudioBytes: clip.len() as u32,
            pAudioData: clip.as_ptr(),
            ..Default::default()
        };
        unsafe { source.SubmitSourceBuffer(&buf, None) }
    }
}

fn choose(previous: Option<usize>, draw: u64, count: usize) -> usize {
    match previous {
        Some(i) if count > 1 => (i + 1 + draw as usize % (count - 1)) % count,
        _ => draw as usize % count,
    }
}

fn scene_gain(level: usize, strength: f32) -> f32 {
    if !strength.is_finite() {
        return 0.0;
    }
    SCENE_GAINS[level] * strength.clamp(0.0, 1.0)
}

fn alternate(bank: &Bank, last: Option<Key>, draw: u64) -> Option<Key> {
    let (voice, stream) = last?;
    let choices = bank.keys().filter(|&&(v, s)| v == voice && s != stream);
    let count = choices.clone().count();
    choices
        .into_iter()
        .nth(draw as usize % count.max(1))
        .copied()
}

fn run(
    mode: Mode,
    rx: mpsc::Receiver<Event>,
    bank: Arc<OnceLock<Bank>>,
    last_voice: Arc<AtomicU64>,
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = crate::focus::runner_dir()?.join("mods/intimacy/gesture-audio");
    let out = Output::open(&dir, mode, TOUCH_GAIN, bank)?;
    let rng = RandomState::new();
    let mut previous = None;
    let mut last = None;
    for event in rx {
        let at = match event {
            Event::Impact(t, _) | Event::Touch(t, _, _) => t,
        };
        let delay = crate::now_ms().saturating_sub(at);
        if delay > MAX_DELAY_MS {
            tracing::warn!("intimacy[audio] skipped stale audio ({delay} ms)");
            continue;
        }
        let (key, ack) = match event {
            Event::Impact(_, strength) => {
                let gain = match mode {
                    Mode::Dance => impact_gain(strength),
                    Mode::Scene => {
                        let gain = scene_gain(volume(), strength);
                        if !crate::is_scene_active() || gain == 0.0 {
                            continue;
                        }
                        gain
                    }
                };
                let i = choose(previous, rng.hash_one(at), out.samples.len());
                out.play(i, gain)?;
                if mode == Mode::Dance {
                    last = Some(std::time::Instant::now());
                    tracing::info!("intimacy[spank] High {:02} impact delay_ms={delay}", i + 1);
                } else if previous.is_none() {
                    tracing::info!(
                        "intimacy[audio] first scene impact strength={strength:.2} delay_ms={delay}"
                    );
                }
                previous = Some(i);
                continue;
            }
            Event::Touch(_, key, ack) => (key, ack),
        };
        if !crate::spank_enabled() || !crate::spank_voice_enabled() {
            continue;
        }
        match out.react(key) {
            Ok(()) => {
                last_voice.store(
                    (u64::from(key.0) << 32) | u64::from(key.1),
                    Ordering::Release,
                );
                let _ = ack.try_send(crate::now_ms());
                tracing::info!(
                    "intimacy[spank] touch submitted voice={:#010x} stream={:#010x} delay_ms={delay}",
                    key.0,
                    key.1
                );
            }
            Err(e) => tracing::warn!("intimacy[spank] touch playback failed: {e}"),
        }
    }
    if let Some(last) = last {
        std::thread::sleep(Duration::from_millis(550).saturating_sub(last.elapsed()));
    }
    Ok(())
}

static SCENE_RETRY_AFTER: AtomicU64 = AtomicU64::new(0);
static DANCE_RETRY_AFTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn prepare(mode: Mode) -> Option<Channel> {
    let retry_after = match mode {
        Mode::Scene => &SCENE_RETRY_AFTER,
        Mode::Dance => &DANCE_RETRY_AFTER,
    };
    let retry_later =
        move || retry_after.store(crate::now_ms().saturating_add(2_000), Ordering::Release);
    if mode == Mode::Scene && volume() == 0 {
        return None;
    }
    if crate::now_ms() < retry_after.load(Ordering::Acquire) {
        return None;
    }
    let alive = Arc::new(());
    let (tx, rx) = mpsc::sync_channel(2);
    let channel = Channel {
        tx,
        bank: Arc::default(),
        last_voice: Arc::default(),
        worker: Arc::downgrade(&alive),
    };
    let last_voice = channel.last_voice.clone();
    let bank = channel.bank.clone();
    let worker = std::thread::Builder::new()
        .name(
            match mode {
                Mode::Dance => "dance-impact",
                Mode::Scene => "scene-impact",
            }
            .into(),
        )
        .spawn(move || {
            let _alive = alive;
            if let Err(e) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
                retry_later();
                tracing::warn!("intimacy[audio] COM initialization failed: {e}");
                return;
            }
            let result = run(mode, rx, bank, last_voice);
            unsafe { CoUninitialize() };
            if let Err(e) = result {
                retry_later();
                tracing::warn!("intimacy[audio] impact audio failed: {e}");
            }
        });
    if let Err(e) = worker {
        retry_later();
        tracing::warn!("intimacy[audio] cannot start audio thread: {e}");
        return None;
    }
    Some(channel)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_speed_changes_volume_within_limits() {
        assert_eq!(impact_gain(f32::NAN), GAIN);
        assert_eq!(impact_gain(-1.), 0.75 * GAIN);
        assert_eq!(impact_gain(2.), 1.2 * GAIN);
        assert!(impact_gain(0.9) < impact_gain(1.1));
    }

    #[test]
    fn fallback_requires_a_successful_voice_and_live_worker() {
        let alive = Arc::new(());
        let (tx, rx) = mpsc::sync_channel(2);
        let bank = HashMap::from([
            ((3, 10), vec![1, 0]),
            ((3, 11), vec![2, 0]),
            ((7, 11), vec![3, 0]),
        ]);
        let channel = Channel {
            tx,
            bank: Arc::new(OnceLock::from(bank)),
            last_voice: Arc::default(),
            worker: Arc::downgrade(&alive),
        };
        assert!(channel.unresolved(10).is_none());
        channel.last_voice.store((3 << 32) | 10, Ordering::Release);
        let receipt = channel.unresolved(20).unwrap();
        let Event::Touch(20, (3, 11), ack) = rx.try_recv().unwrap() else {
            panic!()
        };
        assert!(receipt.try_recv().is_err());
        ack.try_send(21).unwrap();
        assert_eq!(receipt.try_recv(), Ok(21));
        drop(alive);
        assert!(!channel.is_alive());
        assert!(channel.unresolved(30).is_none());
    }

    #[test]
    fn rejects_incomplete_and_duplicate_banks() {
        let bytes = b"TCH1\x01\0\0\0\x02\0\0\0\x02\0\0\0\x01\0";
        for end in 0..bytes.len() {
            assert!(parse_bank(&bytes[..end]).is_none());
        }
        assert_eq!(parse_bank(bytes).unwrap()[&(1, 2)], [1, 0]);
        assert!(parse_bank(&[&bytes[..], &bytes[4..]].concat()).is_none());
    }

    #[test]
    fn standard_takes_rotate_without_immediate_repeats() {
        for count in 2..=STANDARD_COUNT {
            for prev in 0..count {
                let mut selected: Vec<_> = (0..count - 1)
                    .map(|draw| choose(Some(prev), draw as u64, count))
                    .collect();
                selected.sort_unstable();
                assert_eq!(
                    selected,
                    (0..count).filter(|&i| i != prev).collect::<Vec<_>>()
                );
            }
        }
        assert_eq!(choose(Some(0), 0, 1), 0);
    }

    #[test]
    fn scene_volume_tracks_strength_and_mutes_independently() {
        assert_eq!(
            [0, 1, 2, 3].map(|level| scene_gain(level, 1.0)),
            [0.0, 0.08, 0.14, 0.21]
        );
        assert_eq!(scene_gain(2, f32::NAN), 0.0);
        assert!(scene_gain(1, 0.7) > 0.0);
        assert!(scene_gain(1, 0.7) < scene_gain(2, 0.7));
        assert!(scene_gain(2, 0.7) < scene_gain(3, 0.7));
        assert!(scene_gain(2, 0.38) < scene_gain(2, 1.0));
        assert_eq!(scene_gain(2, 3.0), scene_gain(2, 1.0));
    }

    #[test]
    #[ignore = "requires a Windows output device and the four Standard Sound Lab takes"]
    fn verify_scene_impact_device() {
        let dir = std::path::PathBuf::from(std::env::var_os("SIXSEX_GESTURE_AUDIO").unwrap());
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        let out = Output::open(&dir, Mode::Scene, 0.0, Arc::default()).unwrap();
        assert_eq!(out.samples.len(), STANDARD_COUNT);
        for (i, sample) in out.samples.iter().enumerate() {
            assert_eq!(sample, &read_take(&dir, "", i + 1).unwrap());
        }
        assert!(out.speech.is_none() && out.bank.get().is_none());
        for i in [0, 1, 2, 3, 0, 2, 1] {
            out.play(i, 0.0).unwrap();
            std::thread::sleep(Duration::from_millis(160));
            let mut state = XAUDIO2_VOICE_STATE::default();
            unsafe { out.source.as_ref().unwrap().GetState(&mut state, 0) };
            let queued = state.BuffersQueued;
            let played = state.SamplesPlayed;
            assert_eq!(queued, 1, "late buffer on take {i}");
            assert!(played > 0, "source did not advance on take {i}");
        }
        drop(out);
        unsafe { CoUninitialize() };
    }

    #[test]
    fn only_three_high_takes_without_adjacent_repeats() {
        for i in 0..3 {
            assert_eq!(choose(None, i, 3), i as usize);
            let a = choose(Some(i as usize), 0, 3);
            let b = choose(Some(i as usize), 1, 3);
            let mut cycle = [i as usize, a, b];
            cycle.sort();
            assert_eq!(cycle, [0, 1, 2]);
        }
    }

    #[test]
    #[ignore = "requires a Windows output device and the locally decoded gesture audio directory"]
    fn verify_impact_device() {
        let dir = std::path::PathBuf::from(std::env::var_os("SIXSEX_GESTURE_AUDIO").unwrap());
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        let out = Output::open(&dir, Mode::Dance, 0.0, Arc::default()).unwrap();
        assert_eq!(out.samples.len(), HIGH_COUNT);
        if !(1..=STANDARD_COUNT).any(|i| {
            dir.join(format!("FOLEY_HAND_SLAP_BUTT_{i:02}.pcm"))
                .exists()
        }) {
            assert_eq!(
                load_samples(&dir, Mode::Scene).unwrap_err().kind(),
                std::io::ErrorKind::NotFound
            );
        }
        for (i, sample) in out.samples.iter().enumerate() {
            assert_eq!(sample, &read_take(&dir, "HIGH_", i + 1).unwrap());
        }
        let bank = out.bank.get().expect("touch bank missing");
        assert_eq!(bank.len(), 56);
        let (tx, rx) = mpsc::sync_channel(2);
        let alive = Arc::new(());
        let channel = Channel {
            tx,
            last_voice: Arc::default(),
            worker: Arc::downgrade(&alive),
            bank: out.bank.clone(),
        };
        assert!(channel.touch(0, 0, 0xca39bb35).is_none());
        assert!(channel.touch(0, 0x49c25ecb, 0).is_none());
        assert_eq!(alternate(bank, None, 0), None);
        for &(voice, stream) in bank.keys() {
            for draw in 0..4 {
                let next = alternate(bank, Some((voice, stream)), draw).unwrap();
                assert_eq!(next.0, voice);
                assert_ne!(next.1, stream);
                assert!(bank.contains_key(&next));
            }
            assert!(channel.touch(0, voice, stream | 0xe0000000).is_some());
            assert!(matches!(rx.try_recv(), Ok(Event::Touch(0, k, _)) if k == (voice, stream)));
        }
        let speech = out.speech.as_ref().unwrap();
        let queued = || {
            let mut state = XAUDIO2_VOICE_STATE::default();
            unsafe { speech.GetState(&mut state, 0) };
            state.BuffersQueued
        };
        // Live native choices from the first three contacts in the Delights capture.
        for (i, wave) in [0xca39bb35, 0xb7b29627, 0x0420af02].into_iter().enumerate() {
            out.play(i, 0.0).unwrap();
            assert!(channel.touch(0, 0x49c25ecb, wave).is_some());
            let Event::Touch(_, key, _) = rx.try_recv().unwrap() else {
                panic!()
            };
            out.react(key).unwrap();
            let start = std::time::Instant::now();
            loop {
                let mut state = XAUDIO2_VOICE_STATE::default();
                unsafe { out.source.as_ref().unwrap().GetState(&mut state, 0) };
                if state.BuffersQueued == 0 {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(2));
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(start.elapsed() >= Duration::from_millis(400));
            assert_eq!(queued(), 1);
        }
        let start = std::time::Instant::now();
        while queued() != 0 {
            assert!(start.elapsed() < Duration::from_millis(1500));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(start.elapsed() > Duration::from_millis(800));
        drop(out);
        unsafe { CoUninitialize() };
    }
}
