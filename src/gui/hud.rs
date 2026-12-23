// SPDX-License-Identifier: GPL-2.0-or-later
// hud.rs: the bar over the taskbar. You talk into some other program, so that's
// where your eyes are: a dot comes up from the bottom of the main screen, opens
// into a bar, and your voice runs through it. Let go, a line reads it, the words
// climb out, stay long enough to read, and it goes back where it came from.
//
// Its own window and its own painter, because the big window is usually closed.
// Clicks fall through it, it never takes the keyboard, and between dictations it
// isn't there: hidden, not a frame drawn. `overlay = false` and it's not even made.

use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;

use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::app::News;
use super::draw::{face, rect, Align, Face, Path, Pen, Rect};
use super::look::{self, Ink, Look};
use super::spring::{calm, lerp, unit, Spring};
use super::talk::{climb, pieces, Word};
use super::tint::{self, mix, Rgb};
use super::wave::{self, HZ};
use crate::config::OverlayStyle;
use crate::dsp::Band;
use crate::sandbox;
use crate::state::{Mode, State};

/// The glass it's drawn on. The bar uses the middle; the rest is room for the shadow and the jump.
const W: f32 = 820.0;
const H: f32 = 264.0;
/// From the bottom of the glass to the bottom of the bar.
const FOOT: f32 = 48.0;
/// From the bottom of the bar to the taskbar.
const GAP: f32 = 22.0;
/// The bar closed (a dot), and open.
const DOT: f32 = 54.0;
const OPEN: f32 = 380.0;
/// Blocks shut is a line this thick. The Orb open is this wide, and a ring lives this long.
const LINE_H: f32 = 4.0;
const ORB: f32 = 128.0;
const RING: f64 = 0.85;
/// How wide a line of words gets, and how many there are at most.
const LINE: f32 = 660.0;
const ROWS: f32 = 2.0;
/// The line of numbers under them.
const STATS: f32 = 22.0;

#[derive(Clone, Copy, PartialEq)]
enum Phase { Gone, Rec, Scan, Said, Note, Demo, Leaving }

/// What somebody is trying out on the Overlay page.
#[derive(Clone, Copy, PartialEq)]
enum Try { Size(u32), Back(u32), Color(Option<Rgb>), Words }
static TRY: Mutex<Option<Try>> = Mutex::new(None);
/// A setting of ours just changed, or is being dragged and isn't saved yet. Any other name: show the whole thing once.
pub fn try_on(key: &str, v: u32) { *TRY.lock() = Some(match key { "overlay_size" => Try::Size(v), "overlay_back" => Try::Back(v), _ => Try::Words }); }
/// A colour that isn't saved yet; None: the one that just was.
pub fn try_color(c: Option<Rgb>) { *TRY.lock() = Some(Try::Color(c)); }

pub struct Hud {
    hwnd: HWND, home: HWND, pen: Pen, state: Arc<State>, ink: Ink, px: (u32, u32, u32),
    phase: Phase, mode: Mode, hz: u32, style: OverlayStyle,
    /// "Show me": how much of a sentence nobody said is still to come, and when its words land.
    show: Option<f64>,
    /// The Orb's rings: when each was let go, and how hard.
    rings: Vec<(f64, f32)>, slow: f32,
    t0: Instant, last: Instant, t: f64,
    up: Spring, w: Spring, h: Spring, a: Spring, b: Spring,
    /// The dot and the seconds. The wave. The words.
    side: Spring, voice: Spring, word: Spring,
    /// The numbers: ms, words, words a second. They run up from zero with `stat`.
    stat: Spring, stats: Option<[f64; 3]>, trial: Option<Try>,
    /// How solid the background is, 0..1. How tall the line of numbers is: 0 if you don't want it.
    back: f32, strip: f32,
    level: f32, lv: f32, quick: f32, hist: [f32; 64], tick: f32,
    env: Vec<Band>, head: f32, since: f64, secs: f32,
    scan: f32, scan0: f64, scan_s: f32,
    said: String, words: Vec<Word>, dips: Vec<(f32, f32, f32)>, size: (f32, f32, f32), land: f64,
    leave_at: Option<f64>, sink_at: Option<f64>,
}

extern "system" fn proc(hwnd: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        // SAFETY: the usual contract of a window procedure.
        _ => unsafe { DefWindowProcW(hwnd, m, wp, lp) },
    }
}

const fn words_face(fs: f32) -> Face { face(fs, 650).track(-0.02).wrap(0, 1.22) }

/// Perf's three numbers for one run: ms from release to text, words, words a second.
fn three(e: &crate::perf::Entry) -> [f64; 3] { [e.total_ms, f64::from(e.words), if e.asr_ms > 0.0 { f64::from(e.words) * 1000.0 / e.asr_ms } else { 0.0 }] }

impl Hud {
    /// Made once and kept hidden, so the first word doesn't wait for a GPU to wake up.
    pub fn new(state: Arc<State>, home: HWND) -> windows::core::Result<Hud> {
        // SAFETY: standard window creation; the structs live across their calls.
        let hwnd = unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("DivineVoice.Overlay"), ..Default::default() };
            RegisterClassExW(&c); // the second time it's already there, and that's fine
            // LAYERED and TRANSPARENT together are what lets a click reach the program underneath.
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, c.lpszClassName, w!("DivineVoice overlay"), WS_POPUP, 0, 0, 8, 8, None, None, inst, None)?;
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            h
        };
        let px = ((W as u32), (H as u32), 96);
        let pen = Pen::glass(hwnd, px.0, px.1, px.2).inspect_err(|_| unsafe { let _ = DestroyWindow(hwnd); })?;
        let sp = |x, r, d| Spring::new(x, r, d);
        let now = Instant::now();
        let look = Look::new(look::theme("default"));
        let mut me = Hud {
            hwnd, home, pen, ink: look.inks[0], state, px, phase: Phase::Gone, mode: Mode::Idle, hz: 60, style: OverlayStyle::Flow, show: None, rings: vec![], slow: 0.0, t0: now, last: now, t: 0.0,
            up: sp(0.0, 0.42, 0.62), w: sp(DOT, 0.46, 0.68), h: sp(DOT, 0.4, 0.72), a: sp(0.0, 0.34, 1.0), b: sp(1.0, 0.34, 1.0),
            side: sp(0.0, 0.3, 1.0), voice: sp(0.0, 0.4, 1.0), word: sp(0.0, 0.2, 1.0), stat: sp(0.0, 0.55, 1.0), stats: None, trial: None, back: 1.0, strip: STATS,
            level: 0.0, lv: 0.0, quick: 0.0, hist: [0.0; 64], tick: 0.0, env: vec![], head: 0.0, since: 0.0, secs: 0.0, scan: 1.0, scan0: 0.0, scan_s: 0.2,
            said: String::new(), words: vec![], dips: vec![], size: (0.0, 0.0, 20.0), land: -9.0, leave_at: None, sink_at: None,
        };
        me.place();
        Ok(me)
    }

    // ── what happens ──

    pub fn hear(&mut self, n: &News) {
        if self.phase == Phase::Gone { return; }
        match n {
            News::Level(v) => self.level = *v,
            News::Bands(b) if self.phase == Phase::Rec => self.env.extend_from_slice(b),
            // You may be talking again already: then those words are old news.
            News::Heard(..) if self.show.is_some() => {}
            News::Heard(s, w) if self.phase == Phase::Scan || (self.phase == Phase::Rec && self.state.mode() != Mode::Recording) => self.heard(s, w),
            // It's delivered and the books are closed.
            News::Push(ev, _) if ev == "perf" && self.phase == Phase::Said && self.stats.is_none() && self.strip > 0.0 => if let Some(e) = self.state.perf.list().first() {
                self.stats = Some(three(e));
                self.stat.go(1.0);
            },
            _ => {}
        }
    }

    pub fn mode(&mut self, now: Mode) {
        let t = TRY.lock().take();
        if let Some(t) = t.filter(|_| now == Mode::Idle && self.mode == Mode::Idle) { self.demo(t); }
        let was = std::mem::replace(&mut self.mode, now);
        if was == now { return; }
        match (now, self.phase) {
            (Mode::Recording, _) => self.start(),
            (Mode::Transcribing, Phase::Rec) => self.read(),
            (Mode::Idle, Phase::Scan) => self.note("Heard nothing"),
            (Mode::Idle, Phase::Rec) => {
                let brushed = self.clock() - self.since < f64::from(self.state.cfg.read().min_ms) / 1000.0 + 0.15;
                if brushed { self.leave(); } else { self.note("The microphone didn't answer"); }
            }
            _ => {}
        }
    }

    fn clock(&self) -> f64 { self.t0.elapsed().as_secs_f64() }

    /// Somebody is dragging the slider: this is what it would look like.
    fn demo(&mut self, t: Try) {
        self.trial = Some(t);
        if t == Try::Words {
            // The whole thing, from the top, with a sentence we made up.
            self.ready();
            self.listen();
            self.show = Some(f64::MAX);
            return;
        }
        if self.phase != Phase::Demo {
            self.ready();
            if self.env.is_empty() { self.env = self.state.history.list().first().map(|e| crate::dsp::unpack(&e.wave)).unwrap_or_default(); }
            self.a.jump(0.0);
            self.b.jump(self.env.len().max(2) as f32 - 1.0);
            self.scan = 1.0;
            self.phase = Phase::Demo;
            self.appear();
        } else { self.dress(); self.place(); }
        self.leave_at = Some(self.clock() + 1.6);
    }

    fn start(&mut self) {
        // The big window is in front of you: it shows the same thing, bigger. And a read-aloud test isn't dictation.
        // SAFETY: plain queries.
        let front = unsafe { GetForegroundWindow() == self.home && IsWindowVisible(self.home).as_bool() };
        if front || self.state.bench.lock().armed { if self.phase != Phase::Gone { self.leave(); } return; }
        self.trial = None;
        self.ready();
        self.listen();
    }
    fn listen(&mut self) {
        self.phase = Phase::Rec;
        (self.since, self.head, self.scan, self.secs) = (self.t, 0.0, 1.0, 0.0);
        self.env = Vec::with_capacity(2048);
        self.appear();
    }

    /// Whose colours, how solid, and which of the three.
    fn dress(&mut self) {
        let c = self.state.cfg.read();
        let t = look::theme(&c.theme);
        let own = if let Some(Try::Color(Some(c))) = self.trial { Some(c) } else { c.overlay_color.as_deref().and_then(tint::hex) };
        self.ink = own.map_or_else(|| *Look::new(t).ink(crate::models::which(&c.model_dir).map_or(super::snap::CUSTOM, |s| s.id)), |c| Ink::dye(t, c));
        self.back = if let Some(Try::Back(b)) = self.trial { b } else { c.overlay_back } as f32 / 100.0;
        self.style = c.overlay_style;
    }

    /// Closed, and open after `secs` of talking.
    fn shut(&self) -> (f32, f32) { match self.style { OverlayStyle::Flow => (DOT, DOT), OverlayStyle::Blocks => (16.0, LINE_H), OverlayStyle::Orb => (26.0, 26.0) } }
    fn open(&self, secs: f32) -> (f32, f32) {
        let more = 130.0 * (1.0 - (-secs / 9.0).exp());
        match self.style { OverlayStyle::Flow => (OPEN + more, 60.0), OverlayStyle::Blocks => (OPEN + 8.0 + more, 64.0), OverlayStyle::Orb => (ORB, ORB) }
    }
    /// Blocks don't bounce.
    fn grow(&mut self, w: f32, h: f32, how: (f32, f32)) {
        let (r, d) = if self.style == OverlayStyle::Blocks { (0.17, 1.0) } else { how };
        self.w.feel(r, d).go(w);
        self.h.feel(r, d).go(h);
    }

    /// Whatever it was doing, it's an empty bar on its way up now.
    fn ready(&mut self) {
        let was = self.style;
        self.dress();
        self.t = self.clock();
        self.show = None;
        if self.phase == Phase::Gone || was != self.style {
            self.last = Instant::now();
            self.rings.clear();
            let (w, h) = self.shut();
            for (s, x) in [(&mut self.up, 0.0), (&mut self.w, w), (&mut self.h, h), (&mut self.side, 0.0), (&mut self.voice, 0.0)] { s.jump(x); }
            self.hist = [0.0; 64];
            self.lv = 0.0;
        }
        (self.leave_at, self.sink_at, self.stats) = (None, None, None);
        self.stat.jump(0.0);
        self.said.clear();
        self.words.clear();
        self.dips.clear();
        self.word.jump(0.0);
        self.up.feel(if self.style == OverlayStyle::Blocks { 0.12 } else { 0.42 }, if self.style == OverlayStyle::Blocks { 1.0 } else { 0.62 }).go(1.0);
        if self.style == OverlayStyle::Flow { self.h.go(60.0); }
        self.side.feel(0.3, 1.0);
        self.voice.feel(0.4, 1.0).go(1.0);
    }

    fn appear(&mut self) {
        self.place();
        // SAFETY: own window. Shown without waking it, on top of whatever claimed the top since last time.
        unsafe { let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); }
    }

    /// The middle of the main screen, a little over the taskbar.
    fn place(&mut self) {
        // SAFETY: plain queries, and our own window.
        unsafe {
            let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut i);
            let (mut dpi, mut y) = (96, 0);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut y);
            // The same bar on every screen is a speck on a big one: past 1080 high it grows along.
            let tall = (i.rcMonitor.bottom - i.rcMonitor.top) as f32 * 96.0 / dpi as f32;
            let pct = if let Some(Try::Size(p)) = self.trial { p } else { self.state.cfg.read().overlay_size } as f32 / 100.0;
            let widest = (i.rcMonitor.right - i.rcMonitor.left) as f32 * 96.0 / W;
            let dpi = (dpi as f32 * (tall / 1080.0).clamp(1.0, 1.6) * pct).min(widest) as u32;
            let mut a = i.rcWork;
            // A test run stays with its own window: somebody is working on that screen.
            if sandbox::on() { let _ = GetWindowRect(self.home, &mut a); }
            let k = dpi as f32 / 96.0;
            let px = ((W * k) as u32, (H * k) as u32, dpi);
            if px != self.px { match self.pen.resize(px.0, px.1, px.2) { Ok(()) => self.px = px, Err(e) => tracing::warn!("overlay: {e}") } }
            self.hz = super::shell::hz(self.hwnd);
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, (a.left + a.right - px.0 as i32) / 2, a.bottom - px.1 as i32 + ((FOOT - GAP) * k) as i32, px.0 as i32, px.1 as i32, SWP_NOACTIVATE);
        }
    }

    fn read(&mut self) {
        let sum = crate::perf::summarize(&self.state.perf.list());
        let ms = self.env.len() as f64 * 10.0 / if sum.p50_xrt > 0.0 { sum.p50_xrt } else { 25.0 };
        (self.phase, self.scan, self.scan0) = (Phase::Scan, 0.0, self.t);
        self.scan_s = (ms.max(if sum.p50_asr_ms > 0.0 { sum.p50_asr_ms * 0.6 } else { 120.0 }) / 1000.0) as f32;
        // From the last three seconds to all of it.
        self.a.jump(self.head - 3.0 * HZ);
        self.b.jump(self.head.max(2.0));
        self.a.go(0.0);
        self.b.go(self.env.len().max(2) as f32 - 1.0);
        // Let go of the key and it flinches.
        match self.style {
            OverlayStyle::Flow => { self.w.go(330.0); self.h.go(DOT); if !calm() { self.h.v = -260.0; } }
            OverlayStyle::Blocks => self.grow(self.w.to, 56.0, (0.17, 1.0)),
            OverlayStyle::Orb => { self.grow(108.0, 108.0, (0.4, 0.6)); if !calm() { (self.w.v, self.h.v) = (-520.0, -520.0); } }
        }
    }

    fn heard(&mut self, text: &str, wave: &Arc<Vec<Band>>) {
        self.env = wave.to_vec();
        self.a.go(0.0);
        self.b.go(self.env.len().max(2) as f32 - 1.0);
        self.land(text.trim());
    }

    /// The words come out, and the numbers under them. Or only one of the two, or neither.
    fn land(&mut self, text: &str) {
        let (words, stats) = { let c = self.state.cfg.read(); (c.overlay_words, c.overlay_stats) };
        self.t = self.clock();
        (self.phase, self.scan, self.land) = (Phase::Said, 1.0, self.t);
        self.strip = if stats { STATS } else { 0.0 };
        if !words && !stats { self.leave(); return; }
        if words { self.lay(text); } else { (self.size, self.dips) = ((0.0, 0.0, 20.0), vec![]); }
        let n = self.said.chars().count() as f64;
        let last = self.words.last().map_or(0.0, |w| f64::from(w.at) / 1000.0);
        self.leave_at = Some(self.t + last + 0.43 + (1.4 + n * 0.017).min(3.8));
        let (w, h) = (self.size.0.max(if stats { 250.0 } else { 0.0 }) + 60.0, (self.size.1 + if words { 32.0 } else { 0.0 } + self.strip).max(DOT));
        self.grow(w, h, (0.42, 0.7));
        self.side.feel(0.13, 1.0).go(0.0);
        self.voice.feel(match self.style { OverlayStyle::Flow => 0.7, OverlayStyle::Blocks => 0.2, OverlayStyle::Orb => 0.32 }, 1.0).go(0.0);
        self.word.jump(1.0);
    }

    /// Give every word its place. Two lines and no more: of a long one, the end, that's the part you just said.
    fn lay(&mut self, text: &str) {
        let n = text.chars().count();
        let fs = if n < 34 { 30.0 } else if n < 90 { 23.0 } else { 20.0 };
        let room = fs * 1.22 * ROWS + 2.0;
        let mut v: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
        let mut s = v.join(" ");
        if v.len() > 60 { v.drain(..v.len() - 60); s = format!("… {}", v.join(" ")); }
        while self.pen.size(&s, words_face(fs), LINE).1 > room && v.len() > 1 { v.drain(..v.len().div_ceil(12)); s = format!("… {}", v.join(" ")); }
        let (tw, th) = self.pen.size(&s, words_face(fs), LINE);
        self.size = (tw, th.min(room), fs);
        let parts = pieces(&s);
        let gap = (380.0 / parts.len().max(1) as f32).min(34.0);
        let all = s.encode_utf16().count().max(1) as f32;
        (self.words, self.dips) = (vec![], vec![]);
        for (i, (at, w)) in parts.into_iter().enumerate() {
            let len = w.encode_utf16().count() as u32;
            let r = self.pen.letters(&s, words_face(fs), LINE, at, at + len);
            let u = (at as f32 + len as f32 * 0.5) / all;
            self.dips.push((u, len as f32 / all * 0.62, i as f32 * gap));
            self.words.push(Word { s: w, r, from: (u, 0.0), at: i as f32 * gap });
        }
        self.said = s;
    }

    fn note(&mut self, s: &str) {
        self.phase = Phase::Note;
        self.said = s.into();
        self.words.clear();
        self.leave_at = Some(self.clock() + 1.3);
        let w = self.pen.wide(s, face(16.0, 600));
        self.grow(w + 56.0, DOT, (0.42, 0.7));
        self.side.go(0.0);
        self.voice.feel(0.2, 1.0).go(0.0);
        self.word.go(1.0);
        if !calm() && self.style != OverlayStyle::Blocks { self.w.v = 700.0; }
    }

    fn leave(&mut self) {
        self.phase = Phase::Leaving;
        (self.leave_at, self.show) = (None, None);
        self.word.go(0.0);
        self.side.go(0.0);
        self.voice.feel(0.2, 1.0).go(0.0);
        let (w, h) = self.shut();
        // Blocks: flat first, then to nothing from both ends. An old television.
        if self.style == OverlayStyle::Blocks { self.h.feel(0.13, 1.0).go(h); } else { self.grow(w, h, (0.38, 0.85)); }
        self.sink_at = Some(self.clock() + if calm() { 0.0 } else { 0.17 });
    }

    // ── the frame ──

    /// Paint if there's anything to see. Milliseconds until it wants another go; None: not here.
    pub fn turn(&mut self) -> windows::core::Result<Option<u32>> {
        if self.phase == Phase::Gone { return Ok(None); }
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.064);
        self.last = now;
        self.t = self.clock();
        let mv = self.step(dt);
        let gone = self.phase == Phase::Leaving && self.up.to == 0.0 && self.up.x < 0.012;
        self.pen.door();
        self.paint(gone);
        // Sixty a second is plenty for a voice; the jumps get all the screen has.
        self.pen.every = if self.phase == Phase::Rec && self.up.rests() { (self.hz / 60).clamp(1, 4) } else { 1 };
        self.pen.end()?;
        if gone {
            self.phase = Phase::Gone;
            // SAFETY: own window. The last thing on it was nothing, so nothing is what flashes next time.
            unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); }
            return Ok(None);
        }
        let due = [self.leave_at, self.sink_at].into_iter().flatten().fold(self.t + 0.25, f64::min);
        Ok(Some(if mv { 0 } else { ((due - self.t).max(0.001) * 1000.0) as u32 }))
    }

    /// true: something moved.
    fn step(&mut self, dt: f32) -> bool {
        if self.phase == Phase::Demo { self.widen(0.0); }
        if self.show.is_some() { self.act(); }
        if self.phase == Phase::Leaving && self.style == OverlayStyle::Blocks && (self.h.x < 7.0 || calm()) { self.w.feel(0.15, 1.0).go(0.0); }
        if self.leave_at.is_some_and(|t| self.t >= t) { self.leave(); }
        if self.sink_at.is_some_and(|t| self.t >= t) { self.sink_at = None; self.up.feel(0.34, 1.0).go(0.0); }
        let rec = self.phase == Phase::Rec;
        if rec {
            // It opens on the way up, and gets a little longer the longer you go on.
            self.secs = (self.t - self.since) as f32;
            self.widen(self.secs);
            let n = self.env.len() as f32;
            self.head = (self.head + dt * HZ).min(n + 2.0);
            self.head += (n - self.head) * (dt * 6.0).min(1.0);
        } else { self.level = 0.0; }
        let mut mv = false;
        for s in [&mut self.up, &mut self.w, &mut self.h, &mut self.a, &mut self.b, &mut self.side, &mut self.voice, &mut self.word, &mut self.stat] { mv |= s.step(dt); }
        self.lv += (self.level - self.lv) * (dt * if self.level > self.lv { 40.0 } else { 9.0 }).min(1.0);
        // The outline wants syllables, and a level in decibels hardly moves between them: quicker, and cubed.
        self.quick += (self.level - self.quick) * (dt * 45.0).min(1.0);
        // A syllable is where it jumps.
        self.slow += (self.quick - self.slow) * (dt * 9.0).min(1.0);
        if self.style == OverlayStyle::Orb && rec && !calm() && self.quick - self.slow > 0.13 && self.rings.last().is_none_or(|r| self.t - r.0 > 0.17) { self.rings.push((self.t, unit(0.35 + self.quick * 0.65))); }
        self.rings.retain(|r| self.t - r.0 < RING);
        self.tick += dt * HZ;
        while self.tick >= 1.0 { self.tick -= 1.0; self.hist.copy_within(0..63, 1); self.hist[0] = self.quick * self.quick * self.quick; }
        if self.phase == Phase::Scan { self.scan = 1.0 - (-((self.t - self.scan0) as f32) / self.scan_s.max(0.05) * 1.6).exp(); }
        let climbing = self.phase == Phase::Said && self.t - self.land < f64::from(self.words.last().map_or(0.0, |w| w.at)) / 1000.0 + 0.5;
        mv || rec || matches!(self.phase, Phase::Scan | Phase::Demo) || climbing || !self.rings.is_empty() || self.hist.iter().any(|v| *v > 0.004)
    }

    /// It opens on the way up. Blocks: a line first, then the line opens.
    fn widen(&mut self, secs: f32) {
        let (w, h) = self.open(secs);
        match self.style {
            OverlayStyle::Flow => if self.up.x > 0.45 || calm() { self.w.feel(0.46, 0.68).go(w); self.side.go(1.0); },
            OverlayStyle::Blocks => {
                self.w.feel(0.15, 1.0).go(w);
                if self.w.x > w * 0.8 { self.h.feel(0.15, 1.0).go(h); self.side.feel(0.12, 1.0).go(1.0); } else if self.h.to != h { self.h.go(LINE_H); }
            }
            OverlayStyle::Orb => { self.grow(w, h, (0.5, 0.56)); self.side.go(1.0); }
        }
    }

    /// "Show me": plays the made-up sentence into the bar as if you were saying it.
    fn act(&mut self) {
        let all = super::skins::pretend();
        match self.phase {
            Phase::Rec => {
                let n = ((self.t - self.since - 0.22) * f64::from(HZ)).max(0.0) as usize;
                self.env = all[..n.min(all.len())].to_vec();
                self.level = self.env.last().filter(|_| n < all.len()).map_or(0.0, |b| b[0] * 0.92);
                if n > all.len() + 6 { self.read(); self.scan_s = 0.22; self.show = Some(self.t + 0.42); }
            }
            Phase::Scan => if self.show.is_some_and(|t| self.t >= t) {
                self.show = None;
                self.land("This is where the words land.");
                // Your own speed, on our six words.
                let [ms, _, wps] = self.state.perf.list().first().map_or([175.0, 6.0, 52.0], three);
                if self.phase == Phase::Said && self.strip > 0.0 { self.stats = Some([ms, 6.0, wps]); self.stat.go(1.0); }
            },
            _ => self.show = None,
        }
    }

    fn paint(&mut self, empty: bool) {
        let p = self.ink;
        self.pen.begin(p.deep);
        if empty { return; }
        match self.style { OverlayStyle::Flow => self.flow(&p), OverlayStyle::Blocks => self.blocks(&p), OverlayStyle::Orb => self.orb(&p) }
        self.pen.fade = 1.0;
    }

    fn flow(&mut self, p: &Ink) {
        let (still, up) = (calm(), self.up.x);
        let (cx, floor) = (W * 0.5, H - FOOT);
        let lv = if still { 0.0 } else { self.lv };
        let (w, h) = (self.w.x.clamp(30.0, W - 60.0), self.h.x.clamp(30.0, H - FOOT - 30.0) + lv * 9.0);
        let r = rect(cx - w * 0.5, floor - h, w, h);
        let rad = (h * 0.5).min(30.0);
        // Fast is thin, landing is flat.
        let z = (self.up.v * 0.014).clamp(-0.1, 0.16);
        let s = lerp(0.3, 1.0, up);
        self.pen.shift(0.0, (1.0 - up) * 84.0);
        self.pen.around(cx, floor, s * (1.0 - z), s * (1.0 + z), 0.0);
        self.pen.fade = unit(up * 2.4);
        self.pen.shadow(r, rad, 22.0, 0.34 * self.back);
        // Your voice bends it: in at the mouth, along the edge, out at the other end.
        if !still && self.hist.iter().any(|v| *v > 0.01) { for (slow, far, a) in [(60.0, 34.0, 0.26), (36.0, 20.0, 0.5)] { let o = self.skin(r, rad, slow, far); self.pen.path(&o, p.c, a); } }
        self.pen.punch(r, rad, p.deep, self.back);
        self.pen.clip_round(r, rad);
        self.wave(p, r, w);
        self.furniture(p, r, lv);
        self.text(p, r, cx, floor);
        self.numbers(p, r, cx);
        self.pen.unclip();
        self.pen.ring(r, rad, 1.0, p.text, 0.16 * unit(self.back * 3.0));
        self.pen.unturn();
        self.pen.unturn();
    }

    /// Square. Edges land on whole steps, the slab behind it jumps with your voice, nothing fades.
    fn blocks(&mut self, p: &Ink) {
        let (cx, floor) = (W * 0.5, H - FOOT);
        let (w, h) = ((self.w.x.clamp(0.0, W - 60.0) / 8.0).round() * 8.0, (self.h.x.clamp(LINE_H, H - FOOT - 30.0) / 2.0).round() * 2.0);
        if w < 8.0 { return; }
        // It opens and shuts around the middle of where it is, not off the floor.
        let mid = floor - if matches!(self.phase, Phase::Said | Phase::Note) || self.word.x > 0.02 { self.h.to.max(h) } else { 64.0 } * 0.5;
        let r = rect(cx - w * 0.5, (if h < 40.0 { mid - h * 0.5 } else { floor - h }).round(), w, h);
        if h < 8.0 { self.pen.fill(r, p.text, 1.0); return; }
        let lv = if calm() { 0.0 } else { self.quick };
        let j = 6.0 + (lv * 4.0).round() * 3.0;
        // See-through: only the part of the slab that sticks out.
        self.pen.fill(rect(r.right() - 1.0, r.y + j, j + 1.0, r.h), p.c, 1.0);
        self.pen.fill(rect(r.x + j, r.bottom() - 1.0, r.w - j + 1.0, j + 1.0), p.c, 1.0);
        self.pen.punch(r, 0.0, p.deep, self.back);
        self.pen.clip(r);
        let v = self.voice.x;
        let my = r.bottom() - (r.h * 0.5).min(32.0);
        let q = rect(r.x + 46.0, my - 24.0, r.w - 46.0 - if self.label().is_empty() { 20.0 } else if self.trial.is_some_and(|t| t != Try::Words) { 82.0 } else { 70.0 }, 48.0);
        if v > 0.02 && q.w > 20.0 {
            let rec = self.phase == Phase::Rec;
            let span = if rec { (self.head - 3.0 * HZ, self.head) } else { (self.a.x, self.b.x) };
            super::skins::cells(&self.pen, &self.env, q, 1.0, span, rec, p, if matches!(self.phase, Phase::Said | Phase::Note | Phase::Leaving) { v } else { 1.0 }, if self.scan < 0.999 { self.scan } else { 1.0 });
        }
        let o = self.side.x;
        if o > 0.3 {
            // On, off, on, off.
            if self.phase != Phase::Rec || calm() || (self.secs * 2.5) as i32 % 2 == 0 { let s = 6.0 + (lv * 3.0).round(); self.pen.fill(rect(r.x + 25.0 - s, my - s, s * 2.0, s * 2.0), p.c, 1.0); }
            let s = self.label();
            let (f, x, y) = (face(16.0, 700).tnum(), r.right() - 18.0, my);
            self.rim(p, 1.0, |pen, dx, dy, c, a| { pen.label(&s, f, Align::Right, x + dx, y + dy, 0.0, c, a); }, p.text);
        }
        self.text(p, r, cx, floor);
        self.numbers(p, r, cx);
        self.pen.unclip();
        self.pen.ring(r, 0.0, 2.0, p.text, 0.92);
    }

    /// A circle. The newest sound is at the top and runs down both sides; every syllable lets go of a ring.
    fn orb(&mut self, p: &Ink) {
        let (still, up) = (calm(), self.up.x);
        let (cx, floor) = (W * 0.5, H - FOOT);
        let lv = if still { 0.0 } else { self.lv };
        let (w, h) = (self.w.x.clamp(16.0, W - 60.0), self.h.x.clamp(16.0, H - FOOT - 30.0));
        // The circle hangs where it is while it breathes; the words stand on the floor like everybody's.
        let round = 1.0 - unit((w - h) / 90.0);
        let puff = lv * 7.0 * round;
        let cy = floor - lerp(h * 0.5, ORB * 0.5, round);
        let r = rect(cx - w * 0.5 - puff * 0.5, cy - h * 0.5 - puff * 0.5, w + puff, h + puff);
        let rad = (r.h * 0.5).min(lerp(34.0, r.h * 0.5, round));
        let spin = if still { 0.0 } else { ((self.t - self.since) * 0.35) as f32 };
        self.pen.around(cx, cy, up.max(0.0), up.max(0.0), 0.0);
        self.pen.fade = unit(up * 2.4);
        for (t0, a) in &self.rings { let g = unit(((self.t - t0) / RING) as f32); let e = 1.0 - (1.0 - g).powi(2); self.pen.hoop(cx, cy, ORB * 0.5 + 2.0 + e * 42.0, lerp(4.0, 0.7, e), p.c, (1.0 - g).powi(2) * a * round); }
        self.pen.shadow(r, rad, 22.0, 0.34 * self.back);
        if !still && round > 0.05 && self.hist.iter().any(|v| *v > 0.01) {
            for (slow, far, a) in [(58.0, 24.0, 0.26), (34.0, 13.0, 0.55)] {
                let hist = &self.hist;
                let out = |u: f32| { let i = (u * slow) as i32; (-3..=3_i32).map(|d| hist[(i + d).unsigned_abs().min(63) as usize] * (4 - d.abs()) as f32).sum::<f32>() / 16.0 * far * round };
                self.pen.path(&super::skins::blob((cx, cy), r.h * 0.5, spin, out), p.c, a * round);
            }
        }
        self.pen.punch(r, rad, p.deep, self.back);
        self.pen.clip_round(r, rad);
        let v = self.voice.x;
        if v > 0.02 {
            let rec = self.phase == Phase::Rec;
            let (a, b) = if rec { (self.head - 2.4 * HZ, self.head) } else { (self.a.x, self.b.x) };
            // Let go and it falls into the middle; the words come out of there.
            let gone = if matches!(self.phase, Phase::Said | Phase::Note | Phase::Leaving) { v } else { 1.0 };
            let (r0, reach) = (h * 0.29 * gone, h * 0.2 * gone);
            let (r0, reach) = if round > 0.5 || gone == 1.0 { (r0, reach) } else { (r0.min(38.0), reach.min(20.0)) };
            let t = self.t as f32;
            let demo = self.phase == Phase::Demo && !still;
            let amp = |u: f32| if rec && !still { let g = u * 2.4; 1.0 - (-g * 13.0).exp() * (g * 26.0).cos() } else if demo { 0.88 + 0.18 * (u * 9.0 - t * 3.0).sin() } else { 1.0 };
            self.pen.hoop(cx, cy, r0, 1.0, p.text, 0.16 * v);
            let hot = super::skins::inks(p, v);
            if self.scan < 0.999 {
                super::skins::around(&self.pen, &self.env, (cx, cy), r0, reach, (a, b), 1.0, spin, &super::skins::unread(p, v), amp);
                super::skins::around(&self.pen, &self.env, (cx, cy), r0, reach, (a, b), self.scan, spin, &hot, amp);
                for side in [-1.0, 1.0] { let (s, c) = (side * self.scan * std::f32::consts::PI - std::f32::consts::FRAC_PI_2 + spin).sin_cos(); self.pen.disc(cx + c * r0, cy + s * r0, 3.5, p.text, v); }
            } else { super::skins::around(&self.pen, &self.env, (cx, cy), r0, reach, (a, b), 1.0, spin, &hot, amp); }
        }
        let (o, s) = (self.side.x, self.label());
        if o > 0.01 {
            let f = face(17.0, 700).tnum();
            self.rim(p, o, |pen, dx, dy, c, a| { pen.label(&s, f, Align::Mid, cx + dx, cy + dy, 0.0, c, a); }, p.text);
        }
        self.text(p, r, cx, floor);
        self.numbers(p, r, cx);
        self.pen.unclip();
        self.pen.ring(r, rad, 1.0, p.text, 0.16 * unit(self.back * 3.0));
        self.pen.unturn();
    }

    /// The seconds, or what you're dragging.
    fn label(&self) -> String { match self.trial { Some(Try::Size(p) | Try::Back(p)) => format!("{p}%"), Some(Try::Color(_)) => String::new(), _ => format!("{:.1}", self.secs) } }

    /// The bar's outline, pushed out by what you said: at `u` 1 (the right end) now, at 0 `slow` hundredths ago.
    fn skin(&self, r: Rect, rad: f32, slow: f32, far: f32) -> Path {
        let out = |u: f32| { let i = (1.0 - u) * slow; let (j, f) = (i as usize, i.fract()); let h = |j: usize| self.hist[j.min(63)]; (-4_i32..=4).map(|d| { let q = (j as i32 + d).max(0) as usize; lerp(h(q), h(q + 1), f) * (5 - d.abs()) as f32 }).sum::<f32>() / 25.0 * far };
        let (l, e, cy) = (r.x + rad, r.right() - rad, r.cy());
        let flat = r.h * 0.5 - rad; // a tall bar has straight sides between its corners
        let n = ((e - l) / 7.0).clamp(4.0, 80.0) as i32;
        let mut p = Path::new();
        for i in 0..=n { let u = i as f32 / n as f32; p = p.l(lerp(l, e, u), r.y - out(u)); }
        let cap = |mut p: Path, x: f32, from: f32, g: f32| { for i in 1..16 { let (s, c) = (from + std::f32::consts::PI * i as f32 / 16.0).sin_cos(); p = p.l(x + c * (rad + g), cy + s * (rad + g) + flat * s.signum()); } p };
        p = cap(p, e, -std::f32::consts::FRAC_PI_2, out(1.0));
        for i in (0..=n).rev() { let u = i as f32 / n as f32; p = p.l(lerp(l, e, u), r.bottom() + out(u)); }
        cap(p, l, std::f32::consts::FRAC_PI_2, out(0.0)).z()
    }

    fn wave(&mut self, p: &Ink, r: Rect, w: f32) {
        let v = self.voice.x * unit((w - 90.0) / 120.0);
        if v < 0.01 { return; }
        let side = self.side.x;
        let (l, e) = (lerp(26.0, 50.0, side), lerp(26.0, match self.trial { Some(Try::Size(_) | Try::Back(_)) => 82.0, Some(Try::Color(_)) => 28.0, _ => 68.0 }, side));
        // The words need the room: it slides down to the edge and lies there until it's flat.
        let low = if matches!(self.phase, Phase::Said | Phase::Leaving) { 1.0 - self.voice.x } else { 0.0 };
        let (cy, hh) = (r.bottom() - lerp(28.0, 7.0, unit(low * 2.2)), lerp(46.0, 14.0, unit(low * 2.2)));
        let q = rect(r.x + l, cy - hh * 0.5, (r.w - l - e).max(8.0), hh);
        let hot: [(Rgb, f32); 3] = [(mix(p.deep, p.c, 0.46), v), (p.c, v), (p.pale, v)];
        let cold: [(Rgb, f32); 3] = [0.12, 0.2, 0.32].map(|k| (mix(p.deep, p.text, k), v));
        self.pen.fill(rect(q.x, q.cy() - 0.5, q.w, 1.0), p.text, 0.18 * v);
        let (rec, demo, still, head, t) = (self.phase == Phase::Rec, self.phase == Phase::Demo, calm(), self.head, self.t as f32);
        let since = ((self.t - self.land) * 1000.0) as f32;
        let (dips, voice) = (&self.dips, self.voice.x);
        let amp = |u: f32, s: f32| -> f32 {
            if rec { if still { return 1.0; } let g = ((head - s) / HZ).max(0.0); return 1.0 - (-g * 13.0).exp() * (g * 26.0).cos(); }
            if demo { return if still { 1.0 } else { 0.9 + 0.16 * (u * 7.0 - t * 3.0).sin() * (u * 2.3 + t).sin() }; }
            // Where a word left, there's a hole. All of it settles.
            dips.iter().fold(voice, |g, d| { let q = (u - d.0).abs() / d.1.max(0.001); let s = (since - d.2) / 1000.0; if q < 1.0 && s > 0.0 { g * (1.0 - 0.9 * (1.0 - q * q) * (s * 30.0).min(1.0)) } else { g } })
        };
        // Old sound slips away at the edge instead of being cut.
        if rec { self.pen.clip_fade(q.x + 2.0, q.x + 42.0); }
        let (a, b) = if rec { (head - 3.0 * HZ, head) } else { (self.a.x, self.b.x) };
        if self.scan < 0.999 {
            wave::draw(&self.pen, &self.env, q, a, b, &cold, amp);
            self.pen.clip(rect(q.x, r.y, q.w * self.scan, r.h));
            wave::draw(&self.pen, &self.env, q, a, b, &hot, amp);
            self.pen.unclip();
            self.pen.round(rect(q.x + q.w * self.scan - 1.0, q.y, 2.0, q.h), 1.0, p.text, v);
        } else { wave::draw(&self.pen, &self.env, q, a, b, &hot, amp); }
        if rec {
            self.pen.unclip();
            let m = q.h * (0.1 + unit(self.lv) * 0.42);
            self.pen.round(rect(q.right() - 1.0, q.cy() - m, 3.0, m * 2.0), 1.5, p.text, v);
        }
    }

    /// The dot that says it's listening, and for how long.
    fn furniture(&mut self, p: &Ink, r: Rect, lv: f32) {
        let cy = r.bottom() - 28.0;
        let o = if self.phase == Phase::Rec { 1.0 } else { self.side.x };
        // Closed, the dot is in the middle of it.
        let x = lerp(r.cx(), r.x + 28.0, unit((r.w - DOT) / 90.0));
        let beat = if self.phase == Phase::Scan && !calm() { ((self.t - self.scan0) as f32 * 14.0).sin() * 1.6 } else { 0.0 };
        if o > 0.01 { self.pen.disc(x, cy, 6.5 + lv * 6.0 + beat, p.c, o); }
        let s = self.label();
        if self.side.x > 0.01 { let (f, x, o) = (face(16.0, 650).tnum(), r.right() - 22.0, self.side.x); self.rim(p, o, |pen, dx, dy, c, a| { pen.label(&s, f, Align::Right, x + dx, cy + dy, 0.0, c, a); }, p.text); }
    }

    /// Something written. The clearer the background, the more of a rim it gets in the bar's own colour:
    /// what's behind it could be anything.
    fn rim(&mut self, p: &Ink, a: f32, draw: impl Fn(&mut Pen, f32, f32, Rgb, f32), c: Rgb) {
        let need = unit((0.9 - self.back) * 1.6);
        if need > 0.0 { for (d, k) in [(2.4, 0.34), (1.2, 0.85)] { for i in 0..8 { let (s, q) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos(); draw(&mut self.pen, q * d, s * d, p.deep, k * need * a); } } }
        draw(&mut self.pen, 0.0, 0.0, c, a);
    }

    fn text(&mut self, p: &Ink, r: Rect, cx: f32, floor: f32) {
        let o = self.word.x;
        if o <= 0.01 || self.said.is_empty() { return; }
        // On the way out they're swallowed.
        let going = self.phase == Phase::Leaving && !calm();
        let g = match self.style { OverlayStyle::Flow if going => lerp(0.72, 1.0, o), OverlayStyle::Orb if going => o, _ => 1.0 };
        self.pen.around(cx, r.cy(), g, g, 0.0);
        if self.words.is_empty() {
            let s = self.said.clone();
            self.rim(p, o, |pen, dx, dy, c, a| { pen.label(&s, face(16.0, 600), Align::Mid, cx + dx, r.cy() + dy, 0.0, c, a); }, p.text);
        } else {
            let (tw, th, fs) = self.size;
            // From the bar's own left edge: they ride along while it's still getting wider.
            let (x0, y0) = (r.x + ((r.w - tw) * 0.5).max(30.0), floor - self.strip - if self.strip > 0.0 { 14.0 } else { 16.0 } - th);
            let words = std::mem::take(&mut self.words);
            for w in &words {
                let s = ((self.t - self.land) * 1000.0) as f32 - w.at;
                if s < 0.0 && !calm() { continue; }
                if self.style == OverlayStyle::Blocks {
                    let q = w.r.shift(x0, y0);
                    let (a, b) = if calm() { (1.0, 1.0) } else { (unit(s / 80.0), unit((s - 80.0) / 110.0)) };
                    // A block slides over the place, and off it again; the word is what's left.
                    let c = rect(q.x - 3.0, q.y + 2.0, q.w + 6.0, q.h - 4.0);
                    if b > 0.0 {
                        self.pen.clip(rect(c.x - 4.0, c.y - 8.0, (c.w + 8.0) * b, c.h + 16.0));
                        self.rim(p, o, |pen, dx, dy, c, a| { pen.text(&w.s, words_face(fs).float(), q.x + dx, q.y + dy, 0.0, c, a); }, p.text);
                        self.pen.unclip();
                    }
                    if b < 1.0 { self.pen.fill(rect(c.x + c.w * b, c.y, c.w * (a - b).max(0.0), c.h), p.c, 1.0); }
                    continue;
                }
                if self.style == OverlayStyle::Orb {
                    // Out of the middle, half a turn on the way.
                    let q = w.r.shift(x0, y0);
                    let g = if calm() { 1.0 } else { unit(s / 520.0) };
                    let e = 1.0 - (1.0 - g).powi(3);
                    let (dx, dy) = (q.cx() - cx, q.cy() - r.cy());
                    let (sn, cs) = ((1.0 - e) * -2.2).sin_cos();
                    self.pen.shift((dx * cs - dy * sn) * e - dx, (dx * sn + dy * cs) * e - dy);
                    self.pen.around(q.cx(), q.cy(), lerp(0.2, 1.0, e), lerp(0.2, 1.0, e), 0.0);
                    self.rim(p, o * unit(g * 5.0), |pen, dx, dy, c, a| { pen.text(&w.s, words_face(fs).float(), q.x + dx, q.y + dy, 0.0, c, a); }, p.text);
                    self.pen.unturn();
                    self.pen.unturn();
                    continue;
                }
                let ((gx, gy), sx, sy) = climb(if calm() { 1.0 } else { s / 430.0 });
                let q = w.r.shift(x0, y0);
                let from = (r.x + 26.0 + w.from.0 * (r.w - 52.0) - q.cx(), floor - 28.0 - q.cy());
                self.pen.shift(from.0 * gx, from.1 * gy);
                self.pen.around(q.cx(), q.cy(), sx, sy, 0.0);
                self.rim(p, o, |pen, dx, dy, c, a| { pen.text(&w.s, words_face(fs).float(), q.x + dx, q.y + dy, 0.0, c, a); }, p.text);
                self.pen.unturn();
                self.pen.unturn();
            }
            self.words = words;
        }
        self.pen.unturn();
    }

    /// Release to text, how many words, and how many a second the model makes at that pace: Perf's three, for this one.
    fn numbers(&mut self, p: &Ink, r: Rect, cx: f32) {
        let Some([ms, words, wps]) = self.stats else { return };
        let o = unit(self.stat.x * 3.0) * self.word.x * unit(1.2 - self.voice.x * 3.0);
        if o < 0.01 { return; }
        let (big, small) = (face(14.0, 700).tnum(), face(13.0, 500));
        let all = [(ms, "ms"), (words, if words == 1.0 { "word" } else { "words" }), (wps, "words/s")];
        let gap = 18.0;
        let wide = all.map(|(v, u)| (self.pen.wide(&format!("{v:.0}"), big), self.pen.wide(u, small)));
        let total = wide.iter().map(|w| w.0 + 4.0 + w.1).sum::<f32>() + gap * 2.0;
        // Under the words' left edge; under the middle of them if they're the shorter ones.
        let mut x = if self.size.0 > total { r.x + ((r.w - self.size.0) * 0.5).max(30.0) } else { cx - total * 0.5 };
        let cy = if self.size.1 > 0.0 { r.bottom() - 18.0 } else { r.cy() } + (1.0 - unit(self.stat.x)) * 7.0;
        for ((v, u), (a, b)) in all.into_iter().zip(wide) {
            let n = format!("{:.0}", v * f64::from(unit(self.stat.x)));
            self.rim(p, o, |pen, dx, dy, c, o| { pen.label(&n, big, Align::Right, x + a + dx, cy + dy, 0.0, c, o); }, p.ci);
            self.rim(p, o, |pen, dx, dy, c, o| { pen.label(u, small, Align::Left, x + a + 4.0 + dx, cy + dy, 0.0, c, o); }, p.dim);
            x += a + 4.0 + b + gap;
        }
    }
}

impl Drop for Hud {
    // SAFETY: own window, own thread. The painter lets go of it when the fields drop, which Windows allows.
    fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } }
}
