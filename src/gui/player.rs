// SPDX-License-Identifier: GPL-2.0-or-later
// player.rs: sound out. One clip at a time, plus a few short beeps for the benchmark.
// The device is opened when something plays and closed when it's done.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use tracing::warn;

use crate::audio::SR;

#[derive(Default)]
struct Deck { stop: AtomicBool, pos: AtomicUsize, len: AtomicUsize, over: AtomicBool }

#[derive(Default)]
pub struct Player { now: Option<(u64, Arc<Deck>)>, pub mute: bool, pips: Arc<AtomicU64> }

impl Player {
    pub fn what(&self) -> Option<u64> { self.now.as_ref().filter(|n| !n.1.over.load(Ordering::Acquire)).map(|n| n.0) }
    pub fn busy(&self) -> bool { self.what().is_some() }
    /// How far in, 0..1.
    pub fn at(&self) -> f32 { self.now.as_ref().map_or(0.0, |n| n.1.pos.load(Ordering::Relaxed) as f32 / n.1.len.load(Ordering::Relaxed).max(1) as f32) }
    pub fn stop(&mut self) { if let Some((_, d)) = self.now.take() { d.stop.store(true, Ordering::Release); } }

    pub fn file(&mut self, id: u64, p: PathBuf) { self.run(id, move || crate::clips::decode_file(&p)); }
    pub fn clip(&mut self, id: u64, name: String) { self.run(id, move || crate::clips::pcm(&name).map(|c| c.0)); }
    fn run(&mut self, id: u64, load: impl FnOnce() -> anyhow::Result<Vec<f32>> + Send + 'static) {
        self.stop();
        let d = Arc::new(Deck::default());
        self.now = Some((id, d.clone()));
        std::thread::spawn(move || {
            if let Err(e) = load().and_then(|pcm| play(pcm, SR, &d)) { warn!("player: {e:#}"); super::toast("error", format!("can't play that: {e:#}")); }
            d.over.store(true, Ordering::Release);
            super::push_state();
        });
    }

    /// A few notes: frequency, start and length in ms, how loud.
    pub fn beep(&self, notes: &[(f32, f32, f32, f32)]) {
        // The reveal ticks faster than a sound card opens. One voice at a time is plenty.
        if self.mute || self.pips.load(Ordering::Acquire) > 1 { return; }
        let notes = notes.to_vec();
        let pips = self.pips.clone();
        pips.fetch_add(1, Ordering::AcqRel);
        std::thread::spawn(move || {
            const R: f32 = 48_000.0;
            let end = notes.iter().map(|n| n.1 + n.2).fold(0.0, f32::max) + 30.0;
            let mut pcm = vec![0.0_f32; (end * R / 1000.0) as usize];
            for (f, at, len, gain) in notes {
                let n = (len * R / 1000.0) as usize;
                for i in 0..n {
                    let (t, q) = (i as f32 / R, i as f32 / n as f32);
                    // A triangle: softer than a square, still a machine.
                    let w = 2.0 * (2.0 * ((t * f).fract() - 0.5).abs() - 0.5);
                    if let Some(s) = pcm.get_mut((at * R / 1000.0) as usize + i) { *s += w * gain * (q * 40.0).min(1.0) * (1.0 - q).powi(2); }
                }
            }
            let _ = play(pcm, 48_000, &Deck::default());
            pips.fetch_sub(1, Ordering::AcqRel);
        });
    }
}
impl Drop for Player { fn drop(&mut self) { self.stop(); } }

/// Blocks until it's been heard, or stopped.
fn play(pcm: Vec<f32>, rate: u32, d: &Deck) -> anyhow::Result<()> {
    let dev = cpal::default_host().default_output_device().ok_or_else(|| anyhow::anyhow!("no speakers"))?;
    let cfg = dev.default_output_config()?;
    let (ch, step) = (cfg.channels() as usize, f64::from(rate) / f64::from(cfg.sample_rate().0));
    d.len.store(pcm.len(), Ordering::Relaxed);
    let secs = pcm.len() as f64 / f64::from(rate);
    let pos = Arc::new(AtomicUsize::new(0));
    let head = pos.clone();
    let mut at = 0.0_f64;
    let mut next = move || { let i = at as usize; let f = (at - i as f64) as f32; let a = pcm.get(i).copied().unwrap_or(0.0); let b = pcm.get(i + 1).copied().unwrap_or(a); at += step; head.store(i, Ordering::Relaxed); a + (b - a) * f };
    let oops = |e| warn!("player: {e}");
    let c = cfg.config();
    let s = match cfg.sample_format() {
        cpal::SampleFormat::F32 => dev.build_output_stream(&c, move |o: &mut [f32], _: &_| for f in o.chunks_mut(ch) { f.fill(next()); }, oops, None)?,
        cpal::SampleFormat::I16 => dev.build_output_stream(&c, move |o: &mut [i16], _: &_| for f in o.chunks_mut(ch) { f.fill((next().clamp(-1.0, 1.0) * 32767.0) as i16); }, oops, None)?,
        x => anyhow::bail!("speakers want {x:?}"),
    };
    s.play()?;
    let t = std::time::Instant::now();
    while !d.stop.load(Ordering::Acquire) && t.elapsed().as_secs_f64() < secs + 0.12 {
        std::thread::sleep(std::time::Duration::from_millis(15));
        d.pos.store(pos.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    Ok(())
}
