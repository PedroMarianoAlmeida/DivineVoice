// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * dsp.rs
 *
 * Version: @(#)dsp.rs 0.6.0 2026
 *
 * Description: The Whole Signal Department.
 *              Pure functions. Downmix: average the channels. Resample:
 *              boxcar when shrinking, straight line when growing. Old way kept
 *              every third sample and prayed. Prayer is not DSP.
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

// Parakeet wants 16 kHz mono f32. Mics hand us 44.1/48 kHz, 1–8 channels, in
// whatever sample format the driver felt like that morning. The audio callback
// only downmixes (cheap, allocation-free); the resample runs ONCE, after you
// let go of the hotkey, over the whole clip. Nothing clever happens in the
// realtime thread, which is the only correct amount of clever for a realtime
// thread.

/// Interleaved frames → mono by averaging channels. A trailing partial frame
/// (shouldn't happen, drivers are weird) is dropped.
pub fn downmix<'a>(interleaved: &'a [f32], channels: usize) -> impl Iterator<Item = f32> + 'a {
    let ch = channels.max(1);
    interleaved
        .chunks_exact(ch)
        .map(move |frame| frame.iter().sum::<f32>() / ch as f32)
}

/// Body, vowels, sibilants: how loud each is, 0..1.
pub type Band = [f32; 3];

/// Turns samples into the picture of a voice: a [`Band`] every 10 ms. Two
/// one-pole filters and a sum, on the recording thread, never in the audio
/// callback. Feed it whatever has arrived; it remembers where it was.
pub struct Bands { low: f32, mid: f32, a: f32, b: f32, sum: [f32; 3], n: usize, per: usize }

impl Bands {
    pub fn new(rate: u32) -> Self {
        let pole = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / rate.max(1) as f32).exp();
        Self { low: 0.0, mid: 0.0, a: pole(350.0), b: pole(2600.0), sum: [0.0; 3], n: 0, per: (rate as usize / 100).max(1) }
    }

    pub fn feed(&mut self, x: &[f32], out: &mut Vec<Band>) {
        for &s in x {
            self.low += (s - self.low) * self.a;
            self.mid += (s - self.mid) * self.b;
            let v = [self.low, self.mid - self.low, s - self.mid];
            for (acc, v) in self.sum.iter_mut().zip(v) { *acc += v * v; }
            self.n += 1;
            if self.n == self.per {
                // Sibilants are quiet on a meter and loud in the ear: lift them.
                let gain = [1.0, 1.5, 2.6];
                out.push([0, 1, 2].map(|k| loud((self.sum[k] / self.n as f32).sqrt() * gain[k])));
                (self.sum, self.n) = ([0.0; 3], 0);
            }
        }
    }
}

/// An RMS as a height: -54 dB is nothing, -14 dB fills it.
fn loud(rms: f32) -> f32 { ((20.0 * rms.max(1e-6).log10() + 54.0) / 40.0).clamp(0.0, 1.0).powf(1.35) }

/// Squeeze a clip's bands into `n` columns of two hex digits each, for history.json.
pub fn pack(e: &[Band], n: usize) -> String {
    let n = n.min(e.len());
    (0..n).flat_map(|i| {
        let peak = e[i * e.len() / n..((i + 1) * e.len() / n).max(i * e.len() / n + 1)].iter().fold([0.0_f32; 3], |m, b| [0, 1, 2].map(|k| m[k].max(b[k])));
        peak.map(|v| format!("{:02x}", (v * 255.0) as u8))
    }).collect()
}
pub fn unpack(s: &str) -> Vec<Band> {
    let v: Vec<f32> = s.as_bytes().chunks_exact(2).filter_map(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()).map(|b| f32::from(b) / 255.0).collect();
    v.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()
}

/// Resample mono `x` from `from` Hz to `to` Hz.
///
/// Decimating (48k → 16k): each output sample is the MEAN of the input
/// samples its window covers — integrate-and-dump, i.e. a boxcar low-pass
/// fused with the decimator. Not a brick-wall filter, but it kills the worst
/// aliasing for free, and it beats the previous "keep every 3rd sample and
/// pray" by a mile.
///
/// Interpolating (8k Bluetooth headset → 16k): plain linear. There's no
/// information up there to invent anyway.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || to == 0 || x.is_empty() {
        return x.to_vec();
    }
    let ratio = from as f64 / to as f64;
    // Integer math for the length: 44100 / 2.75625 in floats is 15999.999…
    let n_out = (x.len() as u64 * to as u64 / from as u64) as usize;
    let last  = x.len() - 1;

    (0..n_out)
        .map(|i| {
            let pos = i as f64 * ratio;
            if ratio > 1.0 {
                let lo = (pos as usize).min(last);
                let hi = ((pos + ratio) as usize).clamp(lo + 1, x.len());
                x[lo..hi].iter().sum::<f32>() / (hi - lo) as f32
            } else {
                let j = pos as usize;
                let t = (pos - j as f64) as f32;
                x[j] * (1.0 - t) + x[(j + 1).min(last)] * t
            }
        })
        .collect()
}

/// Cut `x` into pieces of at most `max` samples. Each cut lands in the
/// quietest `win`-sample stretch of the last `look` samples before the limit:
/// the breath between words, not the middle of one. The ranges tile `x`
/// exactly, in order. Empty in, nothing out.
///
/// Why: Cohere Transcribe was trained on ≤35 s clips and drifts past that, and
/// parakeet-rs leaves the chunking policy to us. Same trick as Cohere's own
/// reference code, minus the Python.
pub fn split_at_quiet(x: &[f32], max: usize, look: usize, win: usize) -> Vec<std::ops::Range<usize>> {
    let (max, win) = (max.max(2), win.max(1));
    let energy = |at: usize| x[at..at + win].iter().map(|s| s * s).sum::<f32>();
    let mut out = Vec::new();
    let mut start = 0;
    while x.len() - start > max {
        let end = start + max;
        let from = end.saturating_sub(look).max(start + 1);
        let cut = (from..=end.saturating_sub(win))
            .step_by((win / 2).max(1))
            .min_by(|&a, &b| energy(a).total_cmp(&energy(b)))
            .map_or(end, |a| a + win / 2);
        out.push(start..cut);
        start = cut;
    }
    if start < x.len() { out.push(start..x.len()); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One second of a sine at `hz`, as bands.
    fn tone(hz: f32) -> Vec<Band> {
        let x: Vec<f32> = (0..48_000).map(|i| 0.3 * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin()).collect();
        let (mut b, mut out) = (Bands::new(48_000), Vec::new());
        for part in x.chunks(441) { b.feed(part, &mut out); } // arrives in lumps, like it does from a driver
        out
    }

    #[test]
    fn a_band_every_ten_ms_however_it_arrives() { assert_eq!(tone(440.0).len(), 100); }

    #[test]
    fn low_sounds_are_body_and_high_ones_are_sibilants() {
        let (lo, hi) = (tone(110.0)[50], tone(8000.0)[50]);
        assert!(lo[0] > lo[1] && lo[0] > lo[2], "{lo:?}");
        assert!(hi[2] > hi[0] && hi[2] > hi[1], "{hi:?}");
    }

    #[test]
    fn silence_is_flat_and_nothing_leaves_the_scale() {
        let mut out = Vec::new();
        Bands::new(16_000).feed(&[0.0; 1600], &mut out);
        assert!(out.iter().flatten().all(|v| *v == 0.0));
        out.clear();
        Bands::new(16_000).feed(&[1.0, -1.0].repeat(800), &mut out);
        assert!(out.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn a_wave_survives_being_packed() {
        let e = tone(440.0);
        let back = unpack(&pack(&e, 40));
        assert_eq!(back.len(), 40);
        assert!(unpack(&pack(&[], 40)).is_empty());
        assert!(unpack("not hex at all, ü").len() < 40); // somebody edited history.json by hand
    }

    #[test]
    fn short_audio_is_one_piece() {
        assert_eq!(split_at_quiet(&[0.5; 100], 1000, 200, 10), vec![0..100]);
        assert!(split_at_quiet(&[], 1000, 200, 10).is_empty());
    }

    #[test]
    fn long_audio_cuts_in_the_gap() {
        // "speech" everywhere except a silent gap at 800..860; limit is 1000
        let x: Vec<f32> = (0..2500).map(|i| if (800..860).contains(&i) { 0.0 } else { 0.7 }).collect();
        let parts = split_at_quiet(&x, 1000, 300, 40);
        assert!((800..860).contains(&parts[0].end), "cut at {} missed the gap", parts[0].end);
        assert!(parts.iter().all(|r| r.len() <= 1000));
        assert_eq!(parts.first().unwrap().start, 0);
        assert_eq!(parts.last().unwrap().end, x.len());
        assert!(parts.windows(2).all(|w| w[0].end == w[1].start), "pieces must tile: {parts:?}");
    }

    #[test]
    fn no_quiet_spot_still_terminates() {
        let parts = split_at_quiet(&[1.0; 5000], 1000, 100, 1000); // window bigger than look
        assert!(parts.iter().all(|r| !r.is_empty() && r.len() <= 1000));
        assert_eq!(parts.iter().map(|r| r.len()).sum::<usize>(), 5000);
    }

    #[test]
    fn downmix_averages_channels() {
        let v: Vec<f32> = downmix(&[1.0, 3.0, -2.0, 2.0, 9.0], 2).collect();
        assert_eq!(v, vec![2.0, 0.0]); // trailing half-frame dropped
    }

    #[test]
    fn identity_and_empty() {
        assert_eq!(resample(&[1.0, 2.0], 16_000, 16_000), vec![1.0, 2.0]);
        assert!(resample(&[], 48_000, 16_000).is_empty());
    }

    #[test]
    fn decimate_48k_keeps_dc_and_length() {
        let y = resample(&vec![0.5; 48_000], 48_000, 16_000);
        assert_eq!(y.len(), 16_000);
        assert!(y.iter().all(|&s| (s - 0.5).abs() < 1e-6));
    }

    #[test]
    fn decimate_kills_nyquist_alias() {
        // A tone at 24 kHz (+1,-1,+1,...) is pure alias at 16 kHz. Picking every
        // 3rd sample turns it into a full-scale ±1 square wave of garbage; the
        // boxcar crushes it to ±1/3.
        let x: Vec<f32> = (0..4800).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let peak = resample(&x, 48_000, 16_000).iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!(peak < 0.34, "alias leaked through at {peak}");
    }

    #[test]
    fn interpolate_8k_doubles() {
        let y = resample(&[0.0, 1.0, 0.0, 1.0], 8_000, 16_000);
        assert_eq!(y.len(), 8);
        assert!((y[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn odd_ratio_44k1() {
        let y = resample(&vec![0.25; 44_100], 44_100, 16_000);
        assert_eq!(y.len(), 16_000);
        assert!(y.iter().all(|&s| (s - 0.25).abs() < 1e-6));
    }
}
