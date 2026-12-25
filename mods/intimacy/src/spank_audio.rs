//! Only timestamps and resolved audio IDs cross into the per-dance audio worker.
use crate::audio::TouchReceipt;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;
use windows::Win32::Media::Audio::{
    AudioCategory_GameEffects, WAVE_FORMAT_PCM, WAVEFORMATEX, XAudio2::*,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{HRESULT, Interface, PCWSTR};

const BYTES: usize = 48_000; // 500 ms mono, signed PCM16 at 48 kHz.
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
            tracing::warn!("intimacy[spank] impact unavailable: {e}");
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
    samples: [Vec<u8>; 3],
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

impl Output {
    fn open(
        dir: &std::path::Path,
        gain: f32,
        speech_gain: f32,
        bank: Arc<OnceLock<Bank>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut samples = [const { Vec::new() }; 3];
        for (i, dst) in samples.iter_mut().enumerate() {
            let path = dir.join(format!("FOLEY_HAND_SLAP_BUTT_HIGH_{:02}.pcm", i + 1));
            *dst = std::fs::read(&path)?;
            if dst.len() != BYTES {
                return Err(format!("invalid impact sample {}", path.display()).into());
            }
        }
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
            let source = out.source.as_ref().ok_or("no impact voice")?;
            source.SetVolume(gain, 0)?;
            source.Start(0, 0)?;
            if let Err(e) = out.load_speech(dir, &format, speech_gain) {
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
            source.SetVolume(gain, 0)?;
            Self::submit(source, &self.samples[index])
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

fn choose(previous: Option<usize>, draw: u64) -> usize {
    match previous {
        Some(i) => (i + 1 + (draw & 1) as usize) % 3,
        None => (draw % 3) as usize,
    }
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
    rx: mpsc::Receiver<Event>,
    bank: Arc<OnceLock<Bank>>,
    last_voice: Arc<AtomicU64>,
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = crate::focus::runner_dir()?.join("mods/intimacy/gesture-audio");
    let out = Output::open(&dir, GAIN, TOUCH_GAIN, bank)?;
    let rng = RandomState::new();
    let mut previous = None;
    let mut last = None;
    for event in rx {
        let at = match event {
            Event::Impact(t, _) | Event::Touch(t, _, _) => t,
        };
        let delay = crate::now_ms().saturating_sub(at);
        if delay > super::MAX_AGE {
            tracing::warn!("intimacy[spank] skipped stale audio ({delay} ms)");
            continue;
        }
        let (key, ack) = match event {
            Event::Impact(_, strength) => {
                let i = choose(previous, rng.hash_one(at));
                out.play(i, impact_gain(strength))?;
                previous = Some(i);
                last = Some(std::time::Instant::now());
                tracing::info!("intimacy[spank] High {:02} impact delay_ms={delay}", i + 1);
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

static RETRY_AFTER: AtomicU64 = AtomicU64::new(0);

fn retry_later() {
    RETRY_AFTER.store(crate::now_ms().saturating_add(2_000), Ordering::Release);
}

pub(super) fn prepare() -> Option<Channel> {
    if crate::now_ms() < RETRY_AFTER.load(Ordering::Acquire) {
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
        .name("dance-impact".into())
        .spawn(move || {
            let _alive = alive;
            if let Err(e) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
                retry_later();
                tracing::warn!("intimacy[spank] COM initialization failed: {e}");
                return;
            }
            let result = run(rx, bank, last_voice);
            unsafe { CoUninitialize() };
            if let Err(e) = result {
                retry_later();
                tracing::warn!("intimacy[spank] impact audio failed: {e}");
            }
        });
    if let Err(e) = worker {
        retry_later();
        tracing::warn!("intimacy[spank] cannot start audio thread: {e}");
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
    fn only_three_high_takes_without_adjacent_repeats() {
        for i in 0..3 {
            assert_eq!(choose(None, i), i as usize);
            let a = choose(Some(i as usize), 0);
            let b = choose(Some(i as usize), 1);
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
        let out = Output::open(&dir, 0.0, 0.0, Arc::default()).unwrap();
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
