// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * audio.rs
 *
 * Version: @(#)audio.rs 0.6.0 2026
 *
 * Description: The Mouth Catcher.
 *              Hotkey say start, mic open. Hotkey say stop, mic close. Callback
 *              only downmix: realtime thread do nothing clever, ever. Resample
 *              once, after release. Stopwatch start at release, because that the
 *              moment your brain start waiting.
 *
 * Author: Magnus Leatti (layer07)
 * URL: https://kernelriot.com
 * Github: /layer07
 *
 *        ██▓    ▄▄▄     ▓██   ██▓▓█████  ██▀███
 *       ▓██▒   ▒████▄    ▒██  ██▒▓█   ▀ ▓██ ▒ ██▒
 *       ▒██░   ▒██  ▀█▄   ▒██ ██░▒███   ▓██ ░▄█ ▒
 *       ▒██░   ░██▄▄▄▄██  ░ ▐██▓░▒▓█ ▄ ▒██▀▀█▄
 *       ░██████▒▓█   ▓██▒ ░ ██▒▓░░▒████▒░██▓ ▒██▒
 *       ░ ▒░▓  ░▒▒   ▓▒█░  ██▒▒▒ ░░ ▒░ ░░ ▒▓ ░▒▓░
 *       ░ ░ ▒  ░ ▒   ▒▒ ░▓██ ░▒░  ░ ░  ░  ░▒ ░ ▒░
 *         ░ ░    ░   ▒   ▒ ▒ ░░     ░     ░░   ░
 *           ░  ░     ░  ░░ ░        ░  ░   ░
 */

// One thread. Blocks on the hotkey channel. On Start: open the mic, let the
// cpal callback downmix into a Vec at the device's native rate. On Stop (or
// max_ms): drop the stream, resample the whole clip once, ship it.
//
// cpal::Stream is !Send on some backends, so it's born, lives and dies inside
// `record()`. It never meets another thread. Very monastic.

use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SizedSample, Stream, StreamConfig};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{info, warn};

use crate::dsp;
use crate::hotkey::Cmd;
use crate::perf::{self, Clip, Stopwatch};
use crate::state::{Mode, State};

pub const SR: u32 = 16_000;

pub fn run(state: &State, cmds: Receiver<Cmd>, out: Sender<Clip>) -> Result<()> {
    while state.alive() {
        let Ok(cmd) = cmds.recv() else { return Ok(()) };
        if cmd == Cmd::Stop { continue; } // stray release, nothing armed

        info!("hotkey → recording");
        state.force(Mode::Recording);
        let (min_ms, max_ms) = { let c = state.cfg.read(); (c.min_ms, c.max_ms) };

        match record(&cmds, max_ms, state.input_device().as_deref()) {
            Ok(Take { native, rate, released, wave }) => {
                // The stopwatch starts at release; resampling is on the clock.
                let t0 = Instant::now();
                let pcm = dsp::resample(&native, rate, SR);
                let resample_ms = perf::ms(t0.elapsed());
                let ms = pcm.len() as u64 * 1000 / SR as u64;
                if ms < min_ms as u64 {
                    info!("{ms} ms < min_ms {min_ms} — fat-fingered hotkey, discarded");
                    state.advance(Mode::Recording, Mode::Idle);
                } else {
                    info!("captured {ms} ms (resample {resample_ms} ms)");
                    state.advance(Mode::Recording, Mode::Transcribing);
                    let sw = Stopwatch { released, audio_ms: ms as f64, resample_ms, enqueued: Instant::now(), wave: Arc::new(wave) };
                    out.send(Clip { pcm, sw }).map_err(|_| anyhow!("transcriber hung up"))?;
                }
            }
            Err(e) => {
                warn!("record: {e:#}");
                state.advance(Mode::Recording, Mode::Idle);
            }
        }
    }
    Ok(())
}

/// Every input device name, deduped, for the tray picker. Best effort.
pub fn list_inputs() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .map(|it| it.filter_map(|d| d.name().ok())
            .fold(Vec::new(), |mut v, n| { if !v.contains(&n) { v.push(n) } v }))
        .unwrap_or_default()
}

/// `Some(needle)` → first device whose name contains it (case-insensitive).
/// No match → warn and use the default; a stale pin should never mean no mic.
fn pick_device(host: &cpal::Host, want: Option<&str>) -> Result<Device> {
    let pinned = want.and_then(|needle| {
        let needle = needle.to_lowercase();
        let hit = host.input_devices().ok()?
            .find(|d| d.name().is_ok_and(|n| n.to_lowercase().contains(&needle)));
        if hit.is_none() { warn!("no mic matches {needle:?} — using system default"); }
        hit
    });
    pinned
        .or_else(|| host.default_input_device())
        .ok_or_else(|| anyhow!("no input device at all. Is a mic plugged in?"))
}

/// Native-rate mono, the rate, what it looks like, and the instant you let go:
/// the zero point for every latency number in perf.rs.
struct Take { native: Vec<f32>, rate: u32, released: Instant, wave: Vec<dsp::Band> }

/// Record until Stop (or max_ms).
fn record(cmds: &Receiver<Cmd>, max_ms: u32, want: Option<&str>) -> Result<Take> {
    if let Some(tape) = crate::sandbox::tape() { return play_tape(tape, cmds, max_ms); }
    let host   = cpal::default_host();
    let device = pick_device(&host, want)?;
    let fmt    = device.default_input_config().context("default_input_config")?;
    let (rate, ch) = (fmt.sample_rate().0, fmt.channels());
    info!("mic: {} @ {rate} Hz × {ch}ch {:?}",
        device.name().unwrap_or_else(|_| "<nameless>".into()), fmt.sample_format());

    let cfg  = StreamConfig { channels: ch, sample_rate: fmt.sample_rate(), buffer_size: cpal::BufferSize::Default };
    let sink = Arc::new(Mutex::new(Vec::<f32>::with_capacity(rate as usize * 30)));

    use cpal::SampleFormat as F;
    let stream = match fmt.sample_format() {
        F::F32 => open::<f32>(&device, &cfg, &sink),
        F::I16 => open::<i16>(&device, &cfg, &sink),
        F::U16 => open::<u16>(&device, &cfg, &sink),
        F::I32 => open::<i32>(&device, &cfg, &sink),
        F::U8  => open::<u8 >(&device, &cfg, &sink),
        F::I8  => open::<i8 >(&device, &cfg, &sink),
        F::F64 => open::<f64>(&device, &cfg, &sink),
        other  => Err(anyhow!("sample format {other:?}? in this economy?")),
    }?;
    stream.play().context("stream.play")?;

    let t0 = Instant::now();
    let cap = Duration::from_millis(max_ms as u64);
    let mut seen = 0usize;
    let mut scope = Scope::new(rate);
    loop {
        // The picture for the window: this thread wakes every TICK and reads
        // what the callback appended since last time. The callback stays dumb;
        // the lock is held for one copy of ~25 ms of samples, microseconds.
        let fresh = { let s = sink.lock(); let v = s[seen.min(s.len())..].to_vec(); seen = s.len(); v };
        scope.feed(&fresh);
        match cmds.recv_timeout(TICK) {
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Cmd::Start) => {} // autorepeat leaked through somehow; already recording
            Err(RecvTimeoutError::Timeout) if t0.elapsed() >= cap => {
                info!("max_ms {max_ms} hit — cutting you off");
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    let released = Instant::now();
    drop(stream);

    let native = std::mem::take(&mut *sink.lock());
    scope.feed(&native[seen.min(native.len())..]);
    Ok(Take { native, rate, released, wave: scope.all })
}

/// How often the window hears about the clip being recorded.
const TICK: Duration = Duration::from_millis(25);

/// Everything the window draws about a clip while it's happening.
struct Scope { bands: dsp::Bands, all: Vec<dsp::Band> }

impl Scope {
    fn new(rate: u32) -> Self { Self { bands: dsp::Bands::new(rate), all: Vec::with_capacity(1024) } }
    fn feed(&mut self, x: &[f32]) {
        let had = self.all.len();
        self.bands.feed(x, &mut self.all);
        crate::ui::level(level(x));
        crate::ui::bands(&self.all[had..]);
    }
}

/// `--sandbox <clip>`: the clip plays the part of the microphone, in real time.
fn play_tape(tape: &std::path::Path, cmds: &Receiver<Cmd>, max_ms: u32) -> Result<Take> {
    let pcm = crate::clips::decode_file(tape)?;
    anyhow::ensure!(!pcm.is_empty(), "{} is silent, and not in the good way", tape.display());
    let (t0, mut at, mut scope) = (Instant::now(), 0, Scope::new(SR));
    loop {
        let now = (t0.elapsed().as_secs_f32() * SR as f32) as usize;
        let chunk: Vec<f32> = (at..now).map(|i| pcm[i % pcm.len().max(1)]).collect();
        scope.feed(&chunk);
        at = now;
        match cmds.recv_timeout(TICK) {
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            _ if t0.elapsed() >= Duration::from_millis(u64::from(max_ms)) => break,
            _ => {}
        }
    }
    Ok(Take { native: (0..at).map(|i| pcm[i % pcm.len().max(1)]).collect(), rate: SR, released: Instant::now(), wave: scope.all })
}

/// Loudness of a slice as 0..1 for the UI: RMS in dBFS, -60 dB (room) → 0,
/// -10 dB (shouting into it) → 1. Empty slice is silence.
fn level(x: &[f32]) -> f32 {
    if x.is_empty() { return 0.0; }
    let rms = (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
    ((20.0 * rms.max(1e-6).log10() + 60.0) / 50.0).clamp(0.0, 1.0)
}

/// One generic stream builder instead of one copy-pasted closure per sample
/// format. The callback converts → downmixes → appends. No allocation beyond
/// the Vec growing, which it mostly won't (pre-sized for 30 s).
fn open<T>(dev: &Device, cfg: &StreamConfig, sink: &Arc<Mutex<Vec<f32>>>) -> Result<Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch   = cfg.channels as usize;
    let sink = Arc::clone(sink);
    let mut scratch: Vec<f32> = Vec::new();
    dev.build_input_stream(
        cfg,
        move |data: &[T], _| {
            scratch.clear();
            scratch.extend(data.iter().map(|s| s.to_sample::<f32>()));
            sink.lock().extend(dsp::downmix(&scratch, ch));
        },
        |e| warn!("cpal stream error: {e}"),
        None,
    )
    .context("build_input_stream")
}
