// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * app.rs
 *
 * Version: @(#)app.rs 0.7.0 2026
 *
 * Description: The Brain Behind The Window.
 *              Painted new every frame, from nothing. Thing you can press leave
 *              a zone while it gets painted; last zone on top win. So picture and
 *              what finger touch can never disagree. Nothing moving, nobody
 *              looking: no frame, no GPU, no electricity.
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

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{json, Value};

use super::draw::{rect, Pen, Pic, Rect};
use super::look::{self, Look};
use super::player::Player;
use super::snap::{now_ms, Snap};
use super::spring::{calm, Spring};
use super::talk::Talk;
use crate::dsp::Band;
use crate::hotkey::{self, Cmd};
use crate::ipc;
use crate::models;
use crate::state::{Mode, State};

pub const GAP: f32 = 8.0;
pub const BAR: f32 = 92.0;
pub const TOP: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page { Core, Models, Overlay, Output, Filters, Files, Audio, Perf, Bench, Speed, History, Advanced, About }
impl Page {
    pub const ALL: [Page; 13] = [Page::Core, Page::Models, Page::Overlay, Page::Output, Page::Filters, Page::Files, Page::Audio, Page::Perf, Page::Bench, Page::Speed, Page::History, Page::Advanced, Page::About];
    pub fn name(self) -> &'static str { ["Core", "Models", "Overlay", "Output", "Filters", "Files", "Audio", "Perf", "Benchmark", "Speed", "History", "Advanced", "About"][self as usize] }
    pub fn line(self) -> &'static str {
        match self {
            Page::Overlay => "The bar over the taskbar while you talk.",
            Page::Filters => "What gets taken out before it's typed.",
            Page::Output => "How the words get from here to your cursor.", Page::Files => "Voice notes and recordings, turned into text. Drop them anywhere on this window.",
            Page::Audio => "Which microphone, and how long a clip has to be.", Page::Perf => "From letting go to text on screen. Numbers only, never your words.",
            Page::Bench => "The same recording through any model, on any device, graded.", Page::Speed => "Every model on one machine. Yours will differ.",
            Page::History => "What you said, on this machine only. Off until you turn it on.", Page::Advanced => "For people who read the source.",
            Page::About => "Local push to talk. Nothing you say leaves this machine.", _ => "",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot { ModelDir, Bus, Hwid, Drop, Dye, Num(&'static str) }

/// What happens when you press something.
#[derive(Clone, Debug)]
pub enum Act {
    Nil, Go(Page), Detail(&'static str), Back, Send(Value), Set(&'static str, Value),
    Use(&'static str, (f32, f32)), Sure(String, Box<Act>), Pop(Rect, super::bits::Menu), Shut, Theme(String),
    Talk, Learn, Unfold, Rail, Min, Max, Close, Edit(Slot), Step(&'static str, i64), Thumb(&'static str), Slide(&'static str), Look,
    /// The colour picker. true: the hue strip. false: the square over it.
    Dye(bool),
    Say(&'static str), Play(u64), Bench(super::bench::Do), Metric(usize), Row(u64),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Button, Tab, Slider, Radio, Switch, Field, Link, Quiet }

pub struct Zone { pub r: Rect, pub id: u64, pub act: Act, pub role: Role, pub label: String, pub on: Option<bool>, pub tip: String, pub off: bool }

pub struct Cards(pub [f32; 3]);

pub struct Scroll { pub at: Spring, pub max: f32, pub view: Rect }

pub fn uid(s: &str, n: impl Hash) -> u64 { let mut h = std::hash::DefaultHasher::new(); (s, n).hash(&mut h); h.finish() }

/// What another thread tells the window.
pub enum News { Push(String, Value), Refresh, Level(f32), Bands(Vec<Band>), Heard(String, Arc<Vec<Band>>), Tray(tray_icon::TrayIconEvent), Menu(tray_icon::menu::MenuEvent),
    /// A screen reader's finger: which zone, and press it or only stand on it.
    Hand(u64, bool),
    /// The same finger on a slider: a step up or down.
    Step(u64, i64) }

/// What only the window's owner can do.
pub enum Deed { Hide, Min, Max }

/// Where one model's cover is, and how it's getting to where it belongs.
pub struct Row { pub feat: bool, pub a: Spring, pub fly: [Spring; 5], pub pop: Spring, pub y: Spring, pub ink: f32, pub gone: Spring }
impl Row {
    fn new() -> Row {
        let f = |r| Spring::new(0.0, r, 0.84);
        Row { feat: false, a: Spring::new(0.0, 0.24, 1.0), fly: [f(0.46), f(0.38), f(0.42), f(0.42), f(0.42)], pop: Spring::new(1.0, 0.3, 0.45), y: Spring::new(0.0, 0.42, 0.95), ink: 1.0, gone: Spring::new(0.0, 0.3, 1.0) }
    }
    pub fn parked(&self) -> bool { !self.feat && self.fly[..3].iter().all(|s| s.x.abs() < 0.6) }
}

pub struct Wash { pub id: &'static str, pub p: Spring, pub from: (f32, f32) }

pub struct Edit { pub slot: Slot, pub text: Vec<char>, pub at: usize, pub from: usize, pub slide: f32 }

pub struct Toast { pub kind: String, pub text: String, pub until: f64 }

pub struct App {
    pub state: Arc<State>,
    pub pen:   Pen,
    pub snap:  Rc<Snap>,
    pub look:  Rc<Look>,
    look_a:    Look,
    look_b:    Look,
    pub deeds: Vec<Deed>,
    pub w: f32, pub h: f32,
    t0: Instant, last: Instant, pub t: f64, pub dt: f32,
    pub stale: bool,
    pub dirty: bool,
    pub moving: bool,
    pub awake: bool,
    /// How often the screen we're on refreshes.
    pub hz: u32,

    pub page: Page,
    pub detail: Option<&'static str>,
    /// Core, Models, a model's own page, everything else.
    pub v: [Spring; 4],
    pub hero: Spring, pub mini: Spring, pub narrow: bool,
    pub theme_t: Spring, pub tint_t: Spring, pub tint_a: look::Ink,
    pub rows: HashMap<&'static str, Row>,
    pub wash: Vec<Wash>,
    pub wash_from: From,
    pub talk: Talk,
    pub mode: Mode,

    pub mouse: (f32, f32),
    pub zones: Vec<Zone>,
    pub regions: Vec<(&'static str, Rect)>,
    pub scrolls: HashMap<&'static str, Scroll>,
    pub off: (f32, f32), offs: Vec<(f32, f32)>, fences: Vec<Rect>,
    pub down: Option<u64>, pub grab: Option<(&'static str, f32, f32)>,
    /// A slider under the mouse: whose, where it starts, how long it is, what it says now.
    pub slide: Option<(&'static str, f32, f32, i64)>,
    /// The colour picker: where its knobs are, and which of the two is held, over what.
    /// How far each of the overlay's style cards has played.
    pub cards: Cards,
    pub hsv: [f32; 3], pub dye: Option<(bool, Rect)>,
    feel: HashMap<u64, (Spring, Spring, f64)>,
    pub focus: Option<u64>, pub tabbed: bool,
    pub hot: Option<u64>, hot_since: f64,
    pub edit: Option<Edit>, pub blink: f64,
    pub pop: Option<super::bits::Popped>,
    pub sure: Option<(String, f64)>,
    pub toast: Option<Toast>,
    pub learning: bool, pub learn_err: Option<String>,
    pub drag: Option<usize>,
    pub mics: Vec<String>,
    pub thumbs: HashMap<(u64, u32), (Pic, f64)>,
    pub player: Player,
    pub bench: super::bench::Bench,
    pub metric: usize,
    pub since_page: f64,
    /// The rows of a list that just got a newcomer slide down from here.
    pub fresh_row: Spring,
    pub mascot: Option<super::about::Mascot>,
    /// How tall Core, Models, a model's page and the other pages came out last time.
    pub tall: [f32; 4],
    /// What the model page shows while it fades out.
    pub last_detail: Option<&'static str>,
}

impl App {
    pub fn new(state: Arc<State>, pen: Pen, w: f32, h: f32) -> App {
        let snap = Rc::new(Snap::take(&state));
        let look = Look::new(look::theme(&snap.cfg.theme));
        let wish = snap.wish();
        let page = if snap.active.is_none() { Page::Models } else { Page::Core };
        let v = |on| Spring::new(if on { 1.0 } else { 0.0 }, 0.34, 1.0);
        let now = Instant::now();
        let talk = Talk::new(&snap);
        let mut me = App {
            pen, tint_a: *look.ink(wish), look: Rc::new(look.clone()), look_a: look.clone(), look_b: look, deeds: vec![], w, h,
            t0: now, last: now, t: 0.0, dt: 0.016, stale: false, dirty: true, moving: false, awake: true, hz: 60,
            page, detail: None, v: [v(page == Page::Core), v(page == Page::Models), v(false), v(false)],
            hero: Spring::new(300.0, 0.42, 0.86), mini: Spring::new(0.0, 0.34, 1.0), narrow: false, theme_t: Spring::new(1.0, 0.6, 1.0), tint_t: Spring::new(1.0, 0.6, 1.0),
            rows: look::ids().chain([super::snap::CUSTOM]).map(|id| (id, Row::new())).collect(),
            wash: vec![Wash { id: wish, p: Spring::new(1.0, 0.75, 1.0), from: (0.0, 0.0) }],
            wash_from: From(None), talk, mode: state.mode(), mouse: (-1.0, -1.0), zones: vec![], regions: vec![], scrolls: HashMap::new(), off: (0.0, 0.0), offs: vec![], fences: vec![],
            down: None, grab: None, slide: None, cards: Cards([1.05; 3]), hsv: [0.0, 1.0, 1.0], dye: None, feel: HashMap::new(), focus: None, tabbed: false, hot: None, hot_since: 0.0, edit: None, blink: 0.0, pop: None, sure: None, toast: None,
            learning: false, learn_err: None, drag: None, mics: vec![], thumbs: HashMap::new(), player: Player::default(), bench: super::bench::Bench::default(), metric: 0, since_page: 0.0,
            fresh_row: Spring::new(0.0, 0.42, 0.9), mascot: None, tall: [0.0; 4], last_detail: None, snap, state,
        };
        let id = me.feat();
        if let Some(r) = me.rows.get_mut(id) { r.feat = true; r.a.jump(1.0); }
        me.settle_rows(true);
        me.measure();
        me.hero.jump(me.hero.to);
        me
    }

    // ── time ──

    /// One frame. Returns how long to sleep: Some(0) don't, None until poked.
    pub fn turn(&mut self) -> windows::core::Result<Option<u32>> {
        let now = Instant::now();
        self.dt = (now - self.last).as_secs_f32().min(0.064);
        self.last = now;
        self.t = (now - self.t0).as_secs_f64();
        if std::mem::take(&mut self.stale) { self.refresh(); }
        self.moving = std::mem::take(&mut self.dirty);
        self.step();
        self.pen.door();
        self.paint();
        // A spring gets every refresh there is. A voice goes on for minutes: 60 a second or a little over, the rest is heat.
        let long = (self.mode == Mode::Recording && (self.talk.ex.x - self.talk.ex.to).abs() < 0.01) || matches!(self.snap.status, crate::state::ModelStatus::Loading { .. }) || self.bench.running;
        self.pen.every = if long { (self.hz / 60).clamp(1, 4) } else { 1 };
        self.pen.end()?;
        // Asleep in the corner: nothing. In front of you: the cover breathes, 30 times a second.
        Ok(if self.moving { Some(0) } else if self.awake && !calm() && self.breathes() { Some(33) } else { self.next_event() })
    }
    fn breathes(&self) -> bool { self.talk.ex.x < 0.01 || self.mode != Mode::Idle }
    /// Something is due later: a note going away, a caret blinking.
    fn next_event(&self) -> Option<u32> {
        let at = [self.toast.as_ref().map(|t| t.until), self.sure.as_ref().map(|s| s.1), self.edit.is_some().then_some(self.t + 0.5), self.tip_due(), self.player.busy().then_some(self.t + 0.05), Some(self.t + 30.0)];
        at.into_iter().flatten().map(|x| ((x - self.t).max(0.01) * 1000.0) as u32).min()
    }
    fn tip_due(&self) -> Option<f64> { let z = self.zones.iter().rev().find(|z| Some(z.id) == self.hot)?; (!z.tip.is_empty() && self.t < self.hot_since + 0.45).then_some(self.hot_since + 0.46) }
    pub fn tip_up(&self) -> bool { self.t >= self.hot_since + 0.45 && self.down.is_none() }

    fn step(&mut self) {
        let dt = self.dt;
        let mut mv = false;
        for s in self.v.iter_mut().chain([&mut self.hero, &mut self.mini, &mut self.theme_t, &mut self.tint_t, &mut self.fresh_row]) { mv |= s.step(dt); }
        for w in &mut self.wash { mv |= w.p.step(dt); }
        while self.wash.len() > 1 && self.wash[1].p.x > 0.995 { self.wash.remove(0); }
        for r in self.rows.values_mut() { for s in r.fly.iter_mut().chain([&mut r.a, &mut r.pop, &mut r.y, &mut r.gone]) { mv |= s.step(dt); } }
        for s in self.scrolls.values_mut() { mv |= s.at.step(dt); }
        for f in self.feel.values_mut() { mv |= f.0.step(dt) | f.1.step(dt); }
        let t = self.t;
        if self.feel.len() > 400 { self.feel.retain(|_, f| t - f.2 < 5.0); }
        if self.theme_t.x < 1.0 { self.look = Rc::new(self.look_a.toward(&self.look_b, self.theme_t.x.clamp(0.0, 1.0))); self.thumbs.clear(); }
        else if !self.theme_t.rests() || mv { self.look = Rc::new(self.look_b.clone()); }
        // What's printed creeps to what's on disk: a download comes in lumps.
        let snap = self.snap.clone();
        for (id, r) in &mut self.rows { let to = snap.printed(id); if (r.ink - to).abs() > 0.0005 { r.ink += (to - r.ink) * (dt * 7.0).min(1.0); mv = true; } else { r.ink = to; } }
        if self.sure.as_ref().is_some_and(|s| t >= s.1) { self.sure = None; }
        if self.toast.as_ref().is_some_and(|s| t >= s.until) { self.toast = None; }
        mv |= self.talk_step();
        mv |= self.bench_step();
        self.moving |= mv;
    }

    /// Something changed out there: look again.
    fn refresh(&mut self) {
        let old = self.snap.clone();
        self.snap = Rc::new(Snap::take(&self.state));
        if old.cfg.theme != self.snap.cfg.theme { self.paint_theme(); }
        let (was, now) = (old.wish(), self.snap.wish());
        if was != now && self.detail.is_none() { let from = self.wash_from.take_or(self.main().w * 0.75, 160.0); self.change_active(was, from); }
        for m in &self.snap.models {
            let was = old.model(m.spec.id).is_some_and(|o| o.installed);
            let Some(r) = self.rows.get_mut(m.spec.id) else { continue };
            if m.installed && !was { r.pop.v = 5.0; self.dirty = true; }
        }
        self.settle_rows(false);
        self.measure();
        self.mode_now(old.active.is_some());
    }

    fn paint_theme(&mut self) {
        self.look_a = (*self.look).clone();
        self.look_b = Look::new(look::theme(&self.snap.cfg.theme));
        self.theme_t.put(0.0, 0.0);
        self.theme_t.go(1.0);
        if calm() { self.look = Rc::new(self.look_b.clone()); self.thumbs.clear(); }
        self.dirty = true;
    }

    // ── news from the workers ──

    pub fn hear(&mut self, n: News) {
        self.dirty = true;
        match n {
            News::Refresh => self.stale = true,
            News::Level(v) => self.talk.level = v,
            News::Bands(b) => self.talk.bands(&b),
            News::Heard(text, wave) => self.heard(&text, &wave),
            News::Push(ev, d) => self.pushed(&ev, &d),
            News::Hand(id, go) => {
                (self.tabbed, self.focus) = (true, Some(id));
                if go { self.key(0x0D, false, false); }
            }
            News::Step(id, d) => match self.zones.iter().rev().find(|z| z.id == id && !z.off).map(|z| z.act.clone()) { Some(Act::Slide(k)) => self.nudge(k, d), Some(Act::Dye(hue)) => self.dye_step(hue, (d as f32, 0.0)), _ => {} },
            News::Tray(_) | News::Menu(_) => {} // the loop's
        }
    }

    fn pushed(&mut self, ev: &str, d: &Value) {
        match ev {
            "toast" => self.note(d["kind"].as_str().unwrap_or("info"), d["msg"].as_str().unwrap_or("")),
            "download" | "files" | "history_add" => self.stale = true,
            "perf" => { self.stale = true; self.delivered(); }
            "learned" => {
                self.learning = false;
                let b = d["binding"].as_str();
                self.learn_err = d["error"].as_str().map(|e| format!("{}: {e}", b.unwrap_or("That")));
                if let (Some(b), None) = (b, &self.learn_err) { let b = b.to_owned(); self.set("hotkey", json!(b)); }
            }
            "mics" => { self.mics = d.as_array().into_iter().flatten().filter_map(|m| m.as_str().map(str::to_owned)).collect(); let n = self.mics.len(); self.note("info", &super::snap::count(n, "microphone")); }
            "files_added" => {
                let n = |k: &str| d[k].as_u64().unwrap_or(0) as usize;
                let extra = [(n("already"), "already in the list"), (n("skipped"), "not audio")].iter().filter(|x| x.0 > 0).map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>().join(", ");
                if n("added") > 0 { self.note("ok", &format!("{} queued{}{extra}", super::snap::count(n("added"), "file"), if extra.is_empty() { "" } else { ", " })); if self.page != Page::Files { self.go(Page::Files, None); } }
                else { self.note(if n("already") > 0 { "info" } else { "error" }, if extra.is_empty() { "Nothing to transcribe in there" } else { &extra }); }
            }
            _ => self.bench_news(ev, d),
        }
    }

    pub fn note(&mut self, kind: &str, text: &str) {
        if text == "saved" { return; } // you can see it
        let mut c = text.chars();
        let text = c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str());
        self.toast = Some(Toast { kind: kind.into(), text, until: self.t + if kind == "error" { 7.0 } else { 3.0 } });
        self.dirty = true;
    }

    /// A command to the backend; what it answers is handled like any other news.
    pub fn send(&mut self, v: Value) {
        for out in ipc::handle(&self.state.clone(), &v.to_string()) {
            let Ok(m) = serde_json::from_str::<Value>(&out) else { continue };
            match m["ev"].as_str() { Some("state") => self.stale = true, Some(ev) => self.pushed(ev, &m["data"]), None => {} }
        }
        super::tray_again();
        self.dirty = true;
    }
    pub fn set(&mut self, k: &str, v: Value) { self.send(json!({ "cmd": "set", "key": k, "value": v })); self.stale = true; }

    pub fn dropped(&mut self, paths: Vec<PathBuf>) {
        self.drag = None;
        let a = crate::transcribe::add(&self.state.clone(), paths);
        self.pushed("files_added", &serde_json::to_value(a).unwrap_or_default());
        self.stale = true;
    }

    // ── places ──

    /// The main panel, in window coordinates.
    pub fn main(&self) -> Rect { let r = self.rail_w(); rect(GAP * 2.0 + r, TOP, self.w - r - GAP * 3.0, self.h - TOP - BAR - GAP * 2.0) }
    pub fn rail_w(&self) -> f32 { super::spring::lerp(232.0, 60.0, self.mini.x) }

    pub fn resize(&mut self, w: u32, h: u32, dpi: u32) -> windows::core::Result<()> {
        self.pen.resize(w, h, dpi)?;
        let k = dpi as f32 / 96.0;
        (self.w, self.h) = (w as f32 / k, h as f32 / k);
        self.thumbs.clear();
        self.fit_rail(false);
        self.measure();
        self.hero.jump(self.hero.to);
        self.talk.lay = 0.0;
        self.dirty = true;
        Ok(())
    }
    fn fit_rail(&mut self, soft: bool) { let to = if self.narrow || self.w < 1040.0 { 1.0 } else { 0.0 }; if soft { self.mini.go(to) } else { self.mini.jump(to) } }

    pub fn go(&mut self, page: Page, detail: Option<&'static str>) {
        if page == self.page && detail == self.detail { return; }
        if self.page == Page::Bench && page != Page::Bench { self.bench_leave(); }
        if self.talk.ex.to > 0.0 && self.mode != Mode::Recording { self.fold(); }
        self.commit();
        self.pop = None;
        self.sure = None;
        let old = self.before();
        self.page = page;
        self.detail = detail;
        self.after(old, None);
        let on = match (detail, page) { (Some(_), _) => 2, (_, Page::Core) => 0, (_, Page::Models) => 1, _ => 3 };
        for (i, s) in self.v.iter_mut().enumerate() { s.go(if i == on { 1.0 } else { 0.0 }); }
        self.since_page = self.t;
        if on == 3 { if let Some(s) = self.scrolls.get_mut("page") { s.at.jump(0.0); } }
        if page == Page::Audio && self.mics.is_empty() { self.mics = crate::audio::list_inputs(); }
        if let Some(id) = detail { if self.tabbed { self.focus = Some(uid("back", id)); } }
        self.dirty = true;
    }

    // ── hands ──

    pub fn shift(&mut self, x: f32, y: f32) { self.offs.push(self.off); self.off = (self.off.0 + x, self.off.1 + y); self.pen.shift(x, y); }
    pub fn unshift(&mut self) { if let Some(o) = self.offs.pop() { self.off = o; self.pen.unturn(); } }
    pub fn clip(&mut self, r: Rect) { self.pen.clip(r); self.fence(r); }
    pub fn unclip(&mut self) { self.pen.unclip(); self.fences.pop(); }
    /// Zones past `r` can't be pressed. (The ink is somebody else's business.)
    pub fn fence(&mut self, r: Rect) { let r = r.shift(self.off.0, self.off.1); let r = self.fences.last().map_or(r, |f| f.meet(r)); self.fences.push(r); }
    /// What part of the window can be pressed right now.
    pub fn fenced(&self) -> Rect { self.fences.last().copied().unwrap_or(rect(0.0, 0.0, self.w, self.h)) }
    pub fn unfence(&mut self) { self.fences.pop(); }

    pub fn zone(&mut self, r: Rect, id: u64, role: Role, label: &str, act: Act) -> &mut Zone {
        let r = r.shift(self.off.0, self.off.1);
        // A menu hangs off the button, and the colour spreads from it: in the window's own terms.
        let act = match act { Act::Pop(_, m) => Act::Pop(r, m), Act::Use(id, _) => { let m = self.main(); Act::Use(id, (r.cx() - m.x, r.cy() - m.y)) } a => a };
        let r = self.fences.last().map_or(r, |f| f.meet(r));
        self.zones.push(Zone { r, id, act, role, label: label.into(), on: None, tip: String::new(), off: false });
        let n = self.zones.len() - 1;
        &mut self.zones[n]
    }
    /// (hovered, pressed), both 0..1 and on their way.
    pub fn feel(&mut self, id: u64) -> (f32, f32) {
        let (hot, down) = (self.hot == Some(id) && self.down.is_none_or(|d| d == id), self.down == Some(id));
        let t = self.t;
        let f = self.feel.entry(id).or_insert_with(|| (Spring::new(0.0, 0.16, 1.0), Spring::new(0.0, 0.22, 0.6), t));
        f.2 = t;
        for (s, on) in [(&mut f.0, hot), (&mut f.1, down)] { let to = if on { 1.0 } else { 0.0 }; if s.to != to { s.go(to); self.moving = true; } }
        (f.0.x.clamp(0.0, 1.0), f.1.x)
    }

    /// The springs behind `id`, born at `x`.
    pub fn feel_of(&mut self, id: u64, x: f32) -> &mut (Spring, Spring, f64) { let t = self.t; self.feel.entry(id).or_insert_with(|| (Spring::new(x, 0.3, 0.78), Spring::new(0.0, 0.22, 0.6), t)) }

    pub fn under(&self, x: f32, y: f32) -> Option<&Zone> { self.zones.iter().rev().find(|z| z.r.has(x, y)) }
    pub fn cursor(&self) -> Cursor {
        if self.grab.is_some() { return Cursor::Arrow; }
        match self.under(self.mouse.0, self.mouse.1) { Some(z) if z.off || z.role == Role::Quiet => Cursor::Arrow, Some(z) if z.role == Role::Field => Cursor::Text, Some(_) => Cursor::Hand, None => Cursor::Arrow }
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        if self.mouse == (x, y) { return; }
        self.mouse = (x, y);
        if let Some((key, y0, at0)) = self.grab {
            if let Some(s) = self.scrolls.get_mut(key) { let k = (s.max + s.view.h) / s.view.h.max(1.0); s.at.jump((at0 + (y - y0) * k).clamp(0.0, s.max)); }
        }
        if let (Some(Edit { slot, .. }), Some(d)) = (&self.edit, self.down) { if d == uid("edit", *slot) { let s = *slot; self.caret_to(s, true); } }
        self.slid(x);
        self.dyed(x, y);
        self.point();
        self.dirty = true;
    }
    /// Who's under the mouse now. After every frame too: things move under it.
    pub fn point(&mut self) {
        let hot = if self.mouse.0 < 0.0 { None } else { self.under(self.mouse.0, self.mouse.1).filter(|z| z.role != Role::Quiet || !z.tip.is_empty()).map(|z| z.id) };
        if hot != self.hot { self.hot = hot; self.hot_since = self.t; self.dirty = true; }
    }

    pub fn press(&mut self, shift: bool) {
        self.tabbed = false;
        self.dirty = true;
        let (x, y) = self.mouse;
        let Some((id, act, off)) = self.under(x, y).map(|z| (z.id, z.act.clone(), z.off)) else { self.commit(); self.pop = None; self.sure = None; return };
        if !matches!(&act, Act::Edit(s) if self.edit.as_ref().is_some_and(|e| e.slot == *s)) && !matches!(act, Act::Step(..)) { self.commit(); }
        if let Some((armed, _)) = &self.sure { if !matches!(&act, Act::Sure(k, _) if k == armed) { self.sure = None; } }
        if off { return; }
        self.down = Some(id);
        self.focus = Some(id);
        match act {
            Act::Dye(hue) => if let Some(r) = self.zones.iter().rev().find(|z| z.id == id).map(|z| z.r.grow(-super::bits::EDGE)) { self.dye = Some((hue, r)); self.dyed(x, y); }
            Act::Slide(k) => if let Some(r) = self.zones.iter().rev().find(|z| z.id == id).map(|z| z.r) { self.slide = Some((k, r.x + super::bits::KNOB, r.w - 2.0 * super::bits::KNOB, i64::MIN)); self.slid(x); }
            Act::Talk => self.mic_down(),
            // A number is there to be replaced: the first click takes all of it, the next one places the caret.
            Act::Edit(s) => { let new = self.edit.is_none(); if new { self.open_edit(s); }
                if new && matches!(s, Slot::Num(_) | Slot::Dye) { self.down = None; if let Some(e) = &mut self.edit { e.from = 0; } } else { self.caret_to(s, shift); } }
            Act::Thumb(k) => { let at = self.scrolls.get(k).map_or(0.0, |s| s.at.x); self.grab = Some((k, y, at)); }
            _ => {}
        }
    }
    pub fn lift(&mut self, shift: bool) {
        self.dirty = true;
        self.grab = None;
        if self.dye.take().is_some() { self.down = None; self.dye_set(); return; }
        if let Some((k, _, _, v)) = self.slide.take() { self.down = None; self.set(k, json!(v * super::bits::scale(k))); return; }
        let Some(d) = self.down.take() else { return };
        if self.talk.held { self.mic_up(); return; }
        let hit = self.under(self.mouse.0, self.mouse.1).filter(|z| z.id == d && !z.off).map(|z| z.act.clone());
        if let Some(a) = hit { if !matches!(a, Act::Talk | Act::Edit(_) | Act::Thumb(_)) { self.act(a, shift); } }
    }
    /// The mouse was taken away mid-press.
    pub fn lost(&mut self) { if self.talk.held { self.mic_up(); } self.down = None; self.grab = None; self.slide = None; self.dye = None; self.dirty = true; }

    pub fn wheel(&mut self, d: f32) {
        let (x, y) = self.mouse;
        for (key, r) in self.regions.clone().into_iter().rev() {
            if !r.has(x, y) { continue; }
            if let Some(s) = self.scrolls.get_mut(key) { if s.max > 0.0 { let to = (s.at.to - d * 96.0).clamp(0.0, s.max); s.at.go(to); self.dirty = true; return; } }
            if self.pop.is_some() { return; }
        }
    }

    fn mic_down(&mut self) {
        if self.snap.active.is_none() { self.note("info", "Download a model first"); self.go(Page::Models, None); return; }
        let hold = self.snap.cfg.hotkey_mode == crate::config::HotkeyMode::Hold;
        if self.mode == Mode::Recording { hotkey::poke(Cmd::Stop); } else { hotkey::poke(Cmd::Start); self.talk.held = hold; self.talk.mic.v = -4.0; }
    }
    fn mic_up(&mut self) { self.talk.held = false; self.talk.mic.v = 5.0; hotkey::poke(Cmd::Stop); }

    pub fn act(&mut self, a: Act, shift: bool) {
        self.dirty = true;
        match a {
            Act::Nil | Act::Talk | Act::Edit(_) | Act::Thumb(_) => {}
            Act::Go(p) => self.go(p, None),
            Act::Detail(id) => self.go(Page::Models, Some(id)),
            Act::Back => self.go(Page::Models, None),
            Act::Send(v) => self.send(v),
            Act::Set(k, v) => {
                self.pop = None;
                self.set(k, v);
                // Changed how the bar looks: here's how it looks.
                if !self.state.cfg.read().overlay {} else if k == "overlay_color" { super::hud::try_color(None); } else if k.starts_with("overlay") { super::hud::try_on(k, 0); }
            }
            Act::Look => super::hud::try_on("", 0),
            Act::Use(id, at) => { self.pop = None; self.wash_from = From(Some(at)); self.send(json!({ "cmd": "model_use", "id": id })); self.toast = None; }
            Act::Sure(k, then) => {
                if self.sure.as_ref().is_some_and(|s| s.0 == k) { self.sure = None; self.act(*then, shift); } else { self.sure = Some((k, self.t + 3.0)); }
            }
            Act::Pop(at, menu) => self.toggle_pop(at, menu),
            Act::Shut => self.pop = None,
            Act::Theme(id) => self.set("theme", json!(id)),
            Act::Learn => { self.learn_err = None; self.learning = !self.learning; let on = self.learning; self.send(json!({ "cmd": if on { "learn" } else { "learn_cancel" } })); }
            Act::Unfold => if self.mode == Mode::Idle { self.fold(); },
            Act::Rail => { self.narrow = self.mini.to < 0.5; self.fit_rail(true); self.talk.lay = 0.0; }
            Act::Min => self.deeds.push(Deed::Min),
            Act::Max => self.deeds.push(Deed::Max),
            Act::Close => self.deeds.push(Deed::Hide),
            Act::Step(k, d) => self.bump(k, d * if shift { 10 } else { 1 }),
            Act::Say(s) => self.note("info", s),
            Act::Row(id) => { self.send(json!({ "cmd": "copy", "id": id })); self.toast = None; self.talk.copied = Some((id, self.t + 1.4)); }
            Act::Play(id) => self.play_job(id),
            Act::Bench(d) => self.bench_do(d),
            Act::Slide(_) | Act::Dye(_) => {}
            Act::Metric(i) => { self.metric = i; self.since_page = self.t; }
        }
    }

    fn play_job(&mut self, id: u64) {
        if self.player.what() == Some(id) { self.player.stop(); return; }
        match crate::transcribe::path_of(&self.state, id) { Some(p) => self.player.file(id, p), None => self.note("error", "That file is gone") }
    }

    // ── keys ──

    /// true: it was for us.
    pub fn key(&mut self, vk: u16, shift: bool, ctrl: bool) -> bool {
        // Text on its way to a cursor may well land here. It isn't somebody typing.
        if self.mode == Mode::Injecting { return true; }
        self.dirty = true;
        if self.edit.is_some() && self.edit_key(vk, shift, ctrl) { return true; }
        match vk {
            0x1B => { // Esc: the top thing goes away
                if self.learning { return true; }
                if self.pop.take().is_some() || self.sure.take().is_some() {} else if self.talk.ex.to > 0.0 { self.fold(); } else if self.detail.is_some() { self.go(Page::Models, None); } else { return false; }
                true
            }
            0x09 => { self.tab(!shift); true }
            0x25..=0x28 if self.pop.is_none() && self.focus.is_some_and(|id| self.zones.iter().any(|z| z.id == id && !z.off && matches!(z.act, Act::Dye(h) if !h || vk == 0x25 || vk == 0x27))) => {
                let hue = self.zones.iter().any(|z| Some(z.id) == self.focus && matches!(z.act, Act::Dye(true)));
                self.dye_step(hue, match vk { 0x25 => (-1.0, 0.0), 0x27 => (1.0, 0.0), 0x26 => (0.0, 1.0), _ => (0.0, -1.0) });
                true
            }
            0x25 | 0x27 => {
                let Some(k) = self.focus.and_then(|id| self.zones.iter().rev().find(|z| z.id == id && !z.off)).and_then(|z| if let Act::Slide(k) = z.act { Some(k) } else { None }) else { return false };
                self.nudge(k, if vk == 0x27 { 1 } else { -1 });
                true
            }
            0x26 | 0x28 if self.pop.is_some() => { self.tab(vk == 0x28); true }
            0x0D | 0x20 if self.tabbed => {
                let Some((r, act)) = self.focus.and_then(|id| self.zones.iter().rev().find(|z| z.id == id && !z.off)).map(|z| (z.r, z.act.clone())) else { return false };
                match act {
                    Act::Talk => { self.mic_down(); if self.talk.held { self.talk.held = false; } }
                    Act::Edit(s) => { self.open_edit(s); if let Some(e) = &mut self.edit { e.from = 0; e.at = e.text.len(); } }
                    Act::Use(id, _) => self.act(Act::Use(id, (r.cx() - self.main().x, r.cy() - self.main().y)), false),
                    a => self.act(a, false),
                }
                true
            }
            0x21 | 0x22 | 0x26 | 0x28 => { let d = match vk { 0x21 => 5.0, 0x22 => -5.0, 0x26 => 0.6, _ => -0.6 }; let m = self.main(); let was = self.mouse; self.mouse = (m.cx(), m.bottom() - 40.0); self.wheel(d); self.mouse = was; true }
            _ => false,
        }
    }
    fn tab(&mut self, on: bool) {
        self.tabbed = true;
        let z: Vec<_> = self.zones.iter().filter(|z| !z.off && z.role != Role::Quiet && z.r.w > 1.0 && z.r.h > 1.0).map(|z| (z.id, z.r)).collect();
        // A menu is up: only its own things.
        let z: Vec<_> = if self.pop.is_some() { let n = self.zones.iter().rposition(|z| matches!(z.act, Act::Shut)).unwrap_or(0); let ids: Vec<u64> = self.zones[n..].iter().map(|z| z.id).collect(); z.into_iter().filter(|x| ids.contains(&x.0)).collect() } else { z };
        if z.is_empty() { return; }
        let i = self.focus.and_then(|f| z.iter().position(|x| x.0 == f));
        let i = match (i, on) { (Some(i), true) => (i + 1) % z.len(), (Some(i), false) => (i + z.len() - 1) % z.len(), (None, true) => 0, (None, false) => z.len() - 1 };
        self.focus = Some(z[i].0);
    }

    pub fn forget_page(&mut self) { self.commit(); self.pop = None; if self.learning { self.learning = false; hotkey::cancel_learn(); } self.bench_leave(); self.player.stop(); }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Cursor { Arrow, Hand, Text }

/// Where the colour spreads from when the model changes: the button you pressed.
#[derive(Default)]
pub struct From(pub Option<(f32, f32)>);
impl From { fn take_or(&mut self, x: f32, y: f32) -> (f32, f32) { self.0.take().unwrap_or((x, y)) } }

/// Minutes ago, for people.
pub fn ago(ms: u64) -> String {
    let s = now_ms().saturating_sub(ms) / 1000;
    match s { 0..60 => "now".into(), 60..3600 => format!("{} min", s / 60), 3600..86_400 => super::snap::hour(ms), _ => super::snap::day(ms) }
}
pub fn known(id: &str) -> &'static str { models::find(id).map_or(super::snap::CUSTOM, |s| s.id) }
