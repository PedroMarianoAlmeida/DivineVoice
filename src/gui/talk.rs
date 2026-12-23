// SPDX-License-Identifier: GPL-2.0-or-later
// talk.rs: one dictation, from the key going down to the bar folding back. The
// backend's mode byte drives it; this file only decides what that looks like:
//
//   Recording     the bar grows into the whole window, the wave runs live
//   Transcribing  the wave shrinks to the clip, a line reads across it
//   heard         every word climbs out of its own piece of the wave
//   delivered     the time rolls in, it stays long enough to read, it folds

use std::collections::HashMap;
use std::sync::Arc;

use super::app::{App, Page};
use super::draw::{face, Face, Rect};
use super::snap::Snap;
use super::spring::{calm, lerp, unit, Spring};
use super::wave::HZ;
use crate::dsp::{unpack, Band};
use crate::state::{Mode, ModelStatus};

pub struct Word { pub s: String, pub r: Rect, pub from: (f32, f32), pub at: f32 }

pub struct Talk {
    pub level: f32, pub lv: f32, pub hist: [f32; 64], tick: f32,
    pub env: Vec<Band>, pub last: Vec<Band>, pub prev: Vec<Band>,
    /// The last thing said. Empty if history is off: then it isn't kept, not even here.
    pub text: String,
    pub t0: f64, pub head: f32,
    pub scan: f32, scan0: f64, scan_s: f32,
    pub ex: Spring, pub a: Spring, pub b: Spring, pub prev_a: Spring, pub word: Spring, pub mic: Spring,
    pub title: &'static str, pub foot: String,
    pub said: String, pub words: Vec<Word>, pub size: f32, pub lay: f32, pub land: f64, pub dips: Vec<(f32, f32, f32)>,
    on: bool, landed: bool, fresh: bool, fold_at: Option<f64>,
    pub digits: Vec<Spring>, pub ms: Option<u64>,
    pub held: bool,
    pub copied: Option<(u64, f64)>,
    /// Shapes of what was said since the window opened, by run.
    pub waves: HashMap<u64, Arc<Vec<Band>>>,
    pub load0: f64,
}

impl Talk {
    pub fn new(s: &Snap) -> Talk {
        let sp = |x, r, d| Spring::new(x, r, d);
        let last = s.history.first().map(|e| unpack(&e.wave)).unwrap_or_default();
        let mut t = Talk {
            level: 0.0, lv: 0.0, hist: [0.0; 64], tick: 0.0, env: vec![], prev: vec![], text: s.history.first().map(|e| e.text.clone()).unwrap_or_default(), t0: 0.0, head: 0.0,
            scan: 1.0, scan0: 0.0, scan_s: 0.2, ex: sp(0.0, 0.46, 0.84), a: sp(0.0, 0.34, 1.0), b: sp(last.len().max(2) as f32 - 1.0, 0.34, 1.0), prev_a: sp(0.0, 0.2, 1.0), word: sp(0.0, 0.3, 0.9), mic: sp(1.0, 0.24, 0.6),
            title: "", foot: String::new(), said: String::new(), words: vec![], size: 60.0, lay: 0.0, land: -9.0, dips: vec![], on: false, landed: false, fresh: false, fold_at: None, digits: vec![], ms: None, held: false, copied: None, waves: HashMap::new(), load0: 0.0, last,
        };
        if let Some(p) = s.perf.first() { t.roll(p.total_ms.round() as u64); for d in &mut t.digits { d.jump(d.to); } }
        t
    }

    pub fn bands(&mut self, b: &[Band]) { if self.on { self.env.extend_from_slice(b); } }
    pub fn lv_at(&self, k: f32) -> f32 { self.hist[((k * 40.0) as usize).min(63)] }

    /// The odometer: one spring per digit, the new ones roll in from zero.
    fn roll(&mut self, ms: u64) {
        self.ms = Some(ms);
        let s = ms.to_string();
        while self.digits.len() > s.len() { self.digits.remove(0); }
        while self.digits.len() < s.len() { self.digits.insert(0, Spring::new(0.0, 0.5, 0.95)); }
        for (d, c) in self.digits.iter_mut().zip(s.bytes()) { d.go(f32::from(c - b'0')); }
    }
    fn fit(&mut self, jump: bool) { let n = self.last.len().max(2) as f32 - 1.0; if jump { self.a.jump(0.0); self.b.jump(n); } else { self.a.go(0.0); self.b.go(n); } }
}

impl App {
    /// The mode byte moved, or the model's state did.
    pub fn mode_now(&mut self, had_model: bool) {
        let _ = had_model;
        let loading = matches!(self.snap.status, ModelStatus::Loading { .. });
        if loading && self.talk.load0 == 0.0 { self.talk.load0 = self.t; } else if !loading { self.talk.load0 = 0.0; }
        if std::mem::take(&mut self.talk.fresh) { self.count_up(); }
        let now = self.state.mode();
        let was = std::mem::replace(&mut self.mode, now);
        if was == now { return; }
        self.dirty = true;
        match now {
            Mode::Recording => self.start(),
            Mode::Transcribing => self.scan(),
            Mode::Injecting => {}
            Mode::Idle => {
                self.talk.held = false;
                if self.talk.on && !self.talk.landed && !self.bench.armed {
                    let min = self.snap.cfg.min_ms;
                    let short = (self.talk.env.len() as f32) < min as f32 * HZ / 1000.0 + 3.0;
                    self.give_up(&if was == Mode::Recording && short { format!("Too short. Hold it for at least {min} ms.") } else if was == Mode::Recording { "The microphone didn't answer. See Audio.".into() } else { "Heard nothing.".into() });
                }
                self.talk.on = false;
            }
        }
    }

    fn start(&mut self) {
        let t = self.t;
        let exam = self.bench.armed;
        self.bench_rec(t);
        let quiet = exam || self.page == Page::Audio;
        self.pop = None;
        self.commit();
        let k = &mut self.talk;
        k.prev = std::mem::take(&mut k.last);
        k.prev_a.put(1.0, 0.0);
        k.prev_a.x = if calm() { 0.0 } else { 1.0 };
        k.prev_a.go(0.0);
        k.env = Vec::with_capacity(2048);
        (k.on, k.landed, k.fresh, k.fold_at, k.t0, k.head, k.scan) = (true, false, false, None, t, 0.0, 1.0);
        k.dips.clear();
        k.words.clear();
        k.said.clear();
        k.title = "Listening";
        k.foot = if self.snap.cfg.hotkey_mode == crate::config::HotkeyMode::Hold { "Let go to send" } else { "Press again to send" }.into();
        k.word.feel(0.3, 0.9);
        k.word.jump(0.0);
        k.word.go(1.0);
        if !quiet { k.ex.feel(0.46, 0.84); k.ex.go(1.0); }
    }

    fn scan(&mut self) {
        // How long it usually takes, from the runs we kept. The line slows down as it gets there: it's a guess.
        let audio = self.talk.env.len() as f64 * 10.0;
        let speed = if self.snap.sum.p50_xrt > 0.0 { self.snap.sum.p50_xrt } else { 25.0 };
        let floor = if self.snap.sum.p50_asr_ms > 0.0 { self.snap.sum.p50_asr_ms * 0.6 } else { 120.0 };
        let k = &mut self.talk;
        k.scan0 = self.t;
        k.scan = 0.0;
        k.scan_s = ((audio / speed).max(floor) / 1000.0) as f32;
        k.a.go(0.0);
        k.b.go(k.env.len().max(2) as f32 - 1.0);
        k.title = "Transcribing";
        k.foot = "Transcribing".into();
        k.mic.v = 5.0;
    }

    pub fn heard(&mut self, text: &str, wave: &Arc<Vec<Band>>) {
        if self.bench.armed { return; }
        let keep = self.snap.cfg.history;
        let k = &mut self.talk;
        k.env = wave.to_vec();
        k.last = wave.to_vec();
        k.landed = true;
        k.scan = 1.0;
        k.fit(false);
        k.said = text.into();
        k.text = if keep { text.into() } else { String::new() };
        k.words.clear();
        k.lay = 0.0; // laid out by whoever paints it: they have the ruler
        k.land = self.t;
        k.title = "Typing";
        k.foot = "Typing".into();
        k.word.feel(0.16, 1.0);
        k.word.go(0.0);
        self.dirty = true;
    }

    /// The text is where it was going. The numbers come with the next look at the world.
    pub fn delivered(&mut self) { self.talk.fresh = true; }

    fn count_up(&mut self) {
        let Some(p) = self.snap.perf.first() else { return };
        let (id, ms, words, wave) = (p.id, p.total_ms.round() as u64, p.words, Arc::new(self.talk.last.clone()));
        if words == 0 { return; }
        let n = self.talk.said.chars().count() as f64;
        let k = &mut self.talk;
        k.roll(ms);
        k.waves.insert(id, wave);
        k.foot = format!("{} in {ms} ms", super::snap::count(words as usize, "word"));
        k.fold_at = Some(self.t + (1.15 + n * 0.009).min(6.0));
        self.fresh_row.put(-60.0, 0.0);
        self.fresh_row.go(0.0);
    }

    fn give_up(&mut self, why: &str) {
        let k = &mut self.talk;
        k.last = std::mem::take(&mut k.prev);
        k.prev_a.jump(0.0);
        k.scan = 1.0;
        k.fit(true);
        self.note("info", why);
        self.fold();
    }

    pub fn fold(&mut self) { let k = &mut self.talk; k.ex.feel(0.5, 0.9); k.ex.go(0.0); k.word.go(0.0); k.fold_at = None; self.dirty = true; }

    /// true: keep painting.
    pub fn talk_step(&mut self) -> bool {
        let (t, dt, rec) = (self.t, self.dt, self.mode == Mode::Recording);
        let loading = matches!(self.snap.status, ModelStatus::Loading { .. });
        let k = &mut self.talk;
        let mut mv = false;
        for s in [&mut k.ex, &mut k.a, &mut k.b, &mut k.prev_a, &mut k.word, &mut k.mic].into_iter().chain(&mut k.digits) { mv |= s.step(dt); }
        if rec {
            // Sound comes in lumps of 25 ms. The head runs at the speed of time and is pulled to where the data is.
            let n = k.env.len() as f32;
            k.head = (k.head + dt * HZ).min(n + 2.0);
            k.head += (n - k.head) * (dt * 6.0).min(1.0);
        } else { k.level = 0.0; }
        k.lv += (k.level - k.lv) * (dt * if k.level > k.lv { 40.0 } else { 9.0 }).min(1.0);
        k.tick += dt * HZ;
        while k.tick >= 1.0 { k.tick -= 1.0; k.hist.copy_within(0..63, 1); k.hist[0] = k.lv; }
        if self.mode == Mode::Transcribing && !k.landed { k.scan = 1.0 - (-((t - k.scan0) as f32) / k.scan_s.max(0.05) * 1.6).exp(); }
        let ring = k.hist.iter().any(|v| *v > 0.004);
        if k.fold_at.is_some_and(|f| t >= f) { self.fold(); }
        let k = &self.talk;
        mv || self.mode != Mode::Idle || k.ex.x > 0.0 || t - k.land < 1.6 || ring || loading || k.copied.is_some_and(|c| c.1 > t && c.1 - t < 0.05)
    }

    /// Give every word its place, and the piece of the wave it comes out of.
    pub fn lay_words(&mut self, wave: Rect, bw: f32) {
        if self.talk.lay == bw || self.talk.said.is_empty() { return; }
        let said = self.talk.said.clone();
        let (n, all) = (said.chars().count() as f32, said.encode_utf16().count().max(1) as f32);
        let width = (bw * 0.66).clamp(300.0, 900.0);
        let room = wave.y + wave.h * 0.12 - 40.0;
        let mut fs = ((if n < 40.0 { 92.0 } else if n < 90.0 { 60.0 } else { 50.0 }) * bw / 1200.0).clamp(36.0, 92.0);
        while fs > 15.0 && self.pen.size(&said, WORDS(fs), width).1 > room { fs -= 2.0; }
        let (mut v, mut dips) = (vec![], vec![]);
        let parts = pieces(&said);
        let count = parts.len();
        let gap = (420.0 / count.max(1) as f32).min(34.0);
        for (i, (at, w)) in parts.into_iter().enumerate() {
            let len = w.encode_utf16().count() as u32;
            let r = self.pen.letters(&said, WORDS(fs), width, at, at + len).shift(40.0, 40.0);
            let u = (at as f32 + len as f32 * 0.5) / all;
            v.push(Word { s: w, r, from: (wave.x + u * wave.w - r.cx(), wave.cy() - r.cy()), at: i as f32 * gap });
            dips.push((u, len as f32 / all * 0.62, i as f32 * gap));
        }
        let k = &mut self.talk;
        (k.words, k.dips, k.size, k.lay) = (v, dips, fs, bw);
    }
}

/// What flies on its own: words, each with where it starts (UTF-16). Chinese and Japanese
/// don't put spaces between them, so there it's every character; one long lump wouldn't wrap.
pub fn pieces(s: &str) -> Vec<(u32, String)> {
    let mut v: Vec<(u32, String)> = vec![];
    let (mut at, mut glued) = (0, false);
    for c in s.chars() {
        let alone = matches!(c as u32, 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFF60 | 0x20000..=0x3FFFF);
        if c.is_whitespace() { glued = false; }
        else if glued && !alone { if let Some(l) = v.last_mut() { l.1.push(c); } }
        else { v.push((at, c.to_string())); glued = !alone; }
        at += c.len_utf16() as u32;
    }
    v
}

/// A word on its way from the wave to its line, `q` 0..1: how much of the distance is left, and how squashed it is.
pub fn climb(q: f32) -> ((f32, f32), f32, f32) {
    let q = bezier(0.2, 0.75, 0.25, 1.0, unit(q));
    if q < 0.45 { let z = q / 0.45; ((lerp(1.0, 0.3, z), lerp(1.0, 0.12, z)), lerp(0.16, 0.82, z), lerp(0.5, 1.12, z)) }
    else { let z = (q - 0.45) / 0.55; ((lerp(0.3, 0.0, z), lerp(0.12, 0.0, z)), lerp(0.82, 1.0, z), lerp(1.12, 1.0, z)) }
}

#[allow(non_snake_case)]
pub const fn WORDS(fs: f32) -> Face { face(fs, 700).track(-0.035).wrap(0, 1.1) }

/// CSS' cubic-bezier.
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let f = |a: f32, b: f32, t: f32| { let u = 1.0 - t; 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..18 { let m = (lo + hi) * 0.5; if f(x1, x2, m) < x { lo = m } else { hi = m } }
    f(y1, y2, unit((lo + hi) * 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_know_where_they_start() {
        let v = |s: &str| pieces(s).into_iter().map(|(a, w)| format!("{a}{w}")).collect::<Vec<_>>().join("|");
        assert_eq!(v("the  leftmost child."), "0the|5leftmost|14child.");
        assert_eq!(v("coração 😀 ok"), "0coração|8😀|11ok"); // UTF-16: the face is two
        assert_eq!(v("今日はGPUだ"), "0今|1日|2は|3GPU|6だ");
        assert_eq!(v(""), "");
    }

    #[test]
    fn a_word_starts_in_the_wave_and_ends_on_its_line() {
        let (g, ..) = climb(0.0);
        assert!((g.0 - 1.0).abs() < 0.001 && (g.1 - 1.0).abs() < 0.001);
        let (g, sx, sy) = climb(1.0);
        assert!(g.0.abs() < 0.001 && g.1.abs() < 0.001 && (sx - 1.0).abs() < 0.001 && (sy - 1.0).abs() < 0.001);
    }
}
