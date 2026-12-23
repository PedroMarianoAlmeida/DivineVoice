// SPDX-License-Identifier: GPL-2.0-or-later
// bits.rs: buttons, switches, menus, fields, scrolling. Each paints itself and leaves
// its zone behind in the same breath, with a name a screen reader can say.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{json, Value};

use super::app::{uid, Act, App, Edit, Page, Role, Scroll, Slot, TOP};
use super::draw::{face, rect, svg, Align, Face, Path, Rect};
use super::look;
use super::spring::{calm, lerp, unit, Spring};
use super::tint::{self, mix, Rgb};
use crate::config::Config;

// ── icons ────────────────────────────────────────────────────────────────────

const ICONS: &[(&str, &[&str])] = &[
    ("fold", &["M6 4h12a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3z", "M9.5 4v16"]),
    ("core", &["M3 10v4M7.5 6v12M12 3v18M16.5 7v10M21 10v4"]),
    ("models", &["M5 7h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2z", "M7 3h12a2 2 0 0 1 2 2v12"]),
    ("overlay", &["M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z", "M7 15.5v.01M10 13.5v4M13 14.5v2M16 13v5"]),
    ("filters", &["M3.5 5h17l-6.5 8v6.5l-4-2.2V13z"]),
    ("output", &["M4 11h16a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2z", "M8 17h8M12 3v5M9.5 5.5L12 8l2.5-2.5"]),
    ("files", &["M6 2h9l5 5v15H6z", "M9.5 13v3M12.8 10.5v8M16 12v5"]),
    ("audio", &["M4 9h4l5-4v14l-5-4H4z", "M16 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11"]),
    ("perf", &["M3 20h18M6 16v-3M10 16V8M14 16v-6M18 16V4"]),
    ("bench", &["M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z", "M7 9l3 3-3 3M12 15h5"]),
    ("speed", &["M3 17a9 9 0 0 1 18 0M12 17l5-6"]),
    ("history", &["M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 3"]),
    ("advanced", &["M4 7h9M19 7h1M4 17h1M11 17h9", "M13 7a3 3 0 1 1 6 0a3 3 0 1 1-6 0", "M5 17a3 3 0 1 1 6 0a3 3 0 1 1-6 0"]),
    ("about", &["M3 12a9 9 0 1 1 18 0a9 9 0 1 1-18 0", "M12 11v6M12 7v.01"]),
    ("copy", &["M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2z", "M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3"]),
    ("check", &["M4 12.5l5 5L20 6.5"]),
    ("trash", &["M4 7h16M10 11v6M14 11v6M6 7l1 14h10l1-14M9 7V3h6v4"]),
    ("mic", &["M12 2a3.5 3.5 0 0 1 3.5 3.5v5.5a3.5 3.5 0 0 1-7 0V5.5a3.5 3.5 0 0 1 3.5-3.5z", "M4.5 11a7.5 7.5 0 0 0 15 0M12 18.5V22"]),
    ("down", &["M6 9l6 6 6-6"]),
    ("back", &["M14.5 5l-7 7 7 7"]),
    ("play", &["M7 4l13 8-13 8z"]),
    ("stop", &["M6 6h12v12H6z"]),
    ("retry", &["M4 13a8 8 0 1 0 2.3-5.7M4 4v5h5"]),
    ("folder", &["M3 6h7l2 2h9v12H3z"]),
    ("minus", &["M6 12h12"]),
    ("plus", &["M6 12h12M12 6v12"]),
    ("close", &["M6 6l12 12M18 6L6 18"]),
    ("sound", &["M4 9h4l5-4v14l-5-4H4z", "M16 9a4 4 0 0 1 0 6"]),
    ("mute", &["M4 9h4l5-4v14l-5-4H4z", "M17 9l5 6M22 9l-5 6"]),
];

pub fn icon(name: &str) -> &'static [Path] {
    static I: OnceLock<HashMap<&'static str, Vec<Path>>> = OnceLock::new();
    I.get_or_init(|| ICONS.iter().map(|(n, d)| (*n, d.iter().map(|d| svg(d)).collect())).collect()).get(name).map_or(&[], Vec::as_slice)
}

// ── menus ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu { Themes, Models, Langs, Mics, FilesModel, FilesOrder, BenchModels, Log }

pub struct Item { pub label: String, pub cover: Option<&'static str>, pub on: bool, pub act: Act }
pub struct Popped { pub menu: Menu, pub at: Rect, pub open: Spring, pub items: Vec<Item> }

/// Plain ISO codes; Nemotron's own keys are mapped in Rust (asr.rs).
pub const LANGS: [(&str, &str); 26] = [("auto", "Auto-detect"), ("en", "English"), ("es", "Spanish"), ("fr", "French"), ("de", "German"), ("it", "Italian"), ("pt", "Portuguese"), ("nl", "Dutch"), ("pl", "Polish"), ("ru", "Russian"), ("uk", "Ukrainian"), ("tr", "Turkish"), ("el", "Greek"), ("sv", "Swedish"), ("da", "Danish"), ("fi", "Finnish"), ("no", "Norwegian"), ("cs", "Czech"), ("ro", "Romanian"), ("hu", "Hungarian"), ("ar", "Arabic"), ("hi", "Hindi"), ("ja", "Japanese"), ("ko", "Korean"), ("zh", "Chinese"), ("vi", "Vietnamese")];
pub fn lang_name(code: &str) -> String { LANGS.iter().find(|l| l.0 == code).map_or_else(|| code.to_uppercase(), |l| l.1.to_owned()) }

/// Half a slider's knob, and then some: how far past the ends you can still grab it.
pub const KNOB: f32 = 12.0;

/// The same for the colour picker, all around.
pub const EDGE: f32 = 5.0;

const GROUPS: [(&str, &str); 5] = [("dark", "Dark"), ("light", "Light"), ("retro", "Phosphor"), ("extreme", "Loud"), ("a11y", "High contrast and colour blind")];

/// Numbers you can set: (least, most, step, unit, now).
pub fn number(key: &str, c: &Config) -> (i64, i64, i64, &'static str, i64) {
    match key {
        "type_delay_ms" => (0, 100, 1, "ms", c.type_delay_ms.into()),
        "paste_settle_ms" => (0, 2000, 10, "ms", c.paste_settle_ms.into()),
        "min_ms" => (0, 5000, 50, "ms", c.min_ms.into()),
        "max_ms" => (1, 600, 10, "s", i64::from(c.max_ms) / 1000),
        "intra_threads" => (0, 64, 1, "", c.intra_threads as i64),
        "overlay_size" => (60, 200, 5, "%", c.overlay_size.into()),
        "overlay_back" => (0, 100, 5, "%", c.overlay_back.into()),
        "history_max" => (1, 10_000, 10, "", c.history_max as i64),
        _ => (8, 4096, 8, "", c.perf_max as i64),
    }
}

/// What one of those is in config.toml: nobody sets two minutes in milliseconds.
pub fn scale(key: &str) -> i64 { if key == "max_ms" { 1000 } else { 1 } }

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Solid, Ghost, Warn, Quiet }

impl App {
    /// 0..1, wherever `on` is taking it.
    pub fn on_spring(&mut self, id: u64, on: bool) -> f32 {
        let t = self.t;
        let to = if on { 1.0 } else { 0.0 };
        let f = self.feel_of(id, to);
        f.2 = t;
        let mv = f.0.to != to;
        if mv { f.0.go(to); }
        let x = f.0.x;
        self.moving |= mv;
        x.max(0.0)
    }

    pub fn put(&mut self, s: &str, f: Face, x: f32, cy: f32, c: Rgb) -> f32 { self.pen.label(s, f, Align::Left, x, cy, 0.0, c, 1.0) }

    /// `x` is its left edge, or its right one if `right`. Returns its width.
    pub fn button(&mut self, x: f32, cy: f32, right: bool, label: &str, kind: Kind, big: bool, act: Act) -> f32 { let (c, on) = { let p = self.ap(); (p.c, p.on) }; self.button_in(x, cy, right, label, kind, big, c, on, act) }
    pub fn button_in(&mut self, x: f32, cy: f32, right: bool, label: &str, kind: Kind, big: bool, c: Rgb, on: Rgb, act: Act) -> f32 {
        let k = self.look.clone();
        let f = if big { face(16.0, 650) } else { face(14.0, 650) };
        let (h, pad) = if big { (44.0, 24.0) } else { (32.0, if kind == Kind::Quiet { 10.0 } else { 16.0 }) };
        let w = self.pen.wide(label, f) + pad * 2.0;
        let r = rect(if right { x - w } else { x }, cy - h * 0.5, w, h);
        let id = uid(label, (self.off.0 as i32 + r.x as i32, format!("{act:?}")));
        let (hot, down) = self.feel(id);
        let s = 1.0 + hot * if kind == Kind::Quiet { 0.0 } else { 0.04 } - down * 0.07;
        self.pen.around(r.cx(), r.cy(), s, s, 0.0);
        let fg = match kind {
            Kind::Solid => { self.pen.round(r, h * 0.5, mix(k.t1, c, hot), 1.0); mix(k.base, on, hot) }
            Kind::Ghost => { self.pen.round(r, h * 0.5, c, hot); self.pen.ring(r, h * 0.5, 1.0, k.t1, 0.34 * (1.0 - hot)); mix(k.t1, on, hot) }
            Kind::Warn  => { self.pen.round(r, h * 0.5, k.err, 1.0); k.on_err }
            Kind::Quiet => { self.pen.round(r, 6.0, k.t1, 0.07 * hot); mix(k.t2, k.t1, hot) }
        };
        self.pen.label(label, f, Align::Mid, r.cx(), r.cy(), 0.0, fg, 1.0);
        self.pen.unturn();
        self.zone(r, id, Role::Button, label, act);
        w
    }
    /// Press twice within three seconds.
    pub fn sure_button(&mut self, x: f32, cy: f32, right: bool, key: &str, label: &str, ask: &str, act: Act) -> f32 {
        let armed = self.sure.as_ref().is_some_and(|s| s.0 == key);
        self.button(x, cy, right, if armed { ask } else { label }, if armed { Kind::Warn } else { Kind::Quiet }, false, Act::Sure(key.into(), Box::new(act)))
    }

    pub fn icon_button(&mut self, x: f32, cy: f32, name: &str, label: &str, act: Act) { let c = self.look.t3; self.icon_button_in(x, cy, name, label, c, act); }
    pub fn icon_button_in(&mut self, x: f32, cy: f32, name: &str, label: &str, c: Rgb, act: Act) {
        let r = rect(x, cy - 15.0, 30.0, 30.0);
        let id = uid(label, (r.x as i32, format!("{act:?}")));
        let (h, d) = self.feel(id);
        let t1 = self.look.t1;
        self.pen.round(r, 6.0, t1, 0.07 * h);
        self.pen.around(r.cx(), cy, 1.0 - d * 0.15, 1.0 - d * 0.15, 0.0);
        self.pen.icon(icon(name), x + 7.0, cy - 8.0, 16.0, 1.7, mix(c, t1, h), 1.0);
        self.pen.unturn();
        self.zone(r, id, Role::Button, label, act).tip = label.into();
    }

    /// One of a few. Each: what it says, whether it's the one, why it can't be, what it does.
    pub fn seg(&mut self, x: f32, y: f32, key: &str, opts: &[(&str, bool, Option<String>, Act)]) -> f32 {
        let k = self.look.clone();
        let f = face(14.0, 550);
        let ws: Vec<f32> = opts.iter().map(|o| self.pen.wide(o.0, f) + 26.0).collect();
        let w: f32 = ws.iter().sum::<f32>() + 6.0;
        self.pen.round(rect(x, y, w, 34.0), 7.0, k.over, 1.0);
        // The pill slides; its two edges are on one spring, so it stretches a little on the way.
        let mut at = x + 3.0;
        for (o, ow) in opts.iter().zip(&ws) { if o.1 { let (px, pw) = self.pill(key, at - x, *ow); self.pen.round(rect(x + px, y + 3.0, pw, 28.0), 5.0, k.t1, 1.0); } at += ow; }
        let mut at = x + 3.0;
        for (o, ow) in opts.iter().zip(&ws) {
            let r = rect(at, y + 3.0, *ow, 28.0);
            let id = uid(key, o.0);
            let (h, _) = self.feel(id);
            let c = if o.1 { k.base } else if o.2.is_some() { k.t3 } else { mix(k.t2, k.t1, h) };
            let tw = self.pen.label(o.0, f, Align::Mid, r.cx(), r.cy(), 0.0, c, if o.2.is_some() { 0.75 } else { 1.0 });
            if o.2.is_some() && !o.1 { self.pen.fill(rect(r.cx() - tw * 0.5, r.cy() + 0.5, tw, 1.0), c, 0.9); }
            let z = self.zone(r, id, Role::Radio, o.0, o.3.clone());
            z.on = Some(o.1);
            if let Some(why) = &o.2 { z.tip = why.clone(); z.off = !o.1; }
            at += ow;
        }
        w
    }
    fn pill(&mut self, key: &str, x: f32, w: f32) -> (f32, f32) {
        let mut out = [0.0; 2];
        for (i, to) in [x, x + w].into_iter().enumerate() {
            let t = self.t;
            let f = self.feel_of(uid(key, (7, i)), to);
            f.2 = t;
            let far = f.0.to != to;
            if far { f.0.feel(if (to > f.0.x) == (i == 1) { 0.24 } else { 0.32 }, 0.95).go(to); }
            out[i] = f.0.x;
            self.moving |= far;
        }
        (out[0], (out[1] - out[0]).max(4.0))
    }

    /// A button that opens a list.
    pub fn pick(&mut self, x: f32, y: f32, max: f32, label: &str, name: &str, cover: Option<&'static str>, menu: Menu) -> f32 {
        let k = self.look.clone();
        let f = face(14.0, 550);
        let lead = if cover.is_some() { 38.0 } else { 12.0 };
        let w = (self.pen.wide(name, f) + lead + 32.0).min(max);
        let r = rect(x, y, w, 34.0);
        let id = uid("pick", menu as u32);
        let (h, _) = self.feel(id);
        let open = self.pop.as_ref().is_some_and(|p| p.menu == menu);
        self.pen.round(r, 7.0, mix(k.over, k.t1, 0.09 * if open { 1.0 } else { h }), 1.0);
        if let Some(t) = cover.and_then(|c| self.thumb(c, 22.0, 1.0)) { self.pen.pic(&t, rect(x + 7.0, y + 6.0, 22.0, 22.0), 3.0, 1.0); }
        self.pen.label(name, f, Align::Left, x + lead, r.cy(), w - lead - 28.0, k.t1, 1.0);
        self.pen.icon(icon("down"), r.right() - 23.0, r.cy() - 6.5, 13.0, 2.6, k.t3, 1.0);
        self.zone(r, id, Role::Button, &format!("{label}: {name}"), Act::Pop(r, menu));
        w
    }

    pub fn switch(&mut self, x: f32, cy: f32, on: bool, label: &str, act: Act) -> f32 {
        let k = self.look.clone();
        let c = self.ap();
        let id = uid("switch", label);
        let (h, _) = self.feel(id);
        let p = self.on_spring(uid("sw", label), on);
        let r = rect(x, cy - 10.0, 36.0, 20.0);
        self.pen.round(r, 10.0, mix(mix(k.over, k.t1, 0.12 + 0.08 * h), c.c, unit(p)), 1.0);
        self.pen.disc(lerp(x + 10.0, x + 26.0, p), cy, 7.0, mix(k.t1, c.on, unit(p)), 1.0);
        let w = self.pen.label(label, face(14.0, 550), Align::Left, x + 46.0, cy, 0.0, k.t1, 1.0);
        self.zone(rect(x - 4.0, cy - 16.0, w + 54.0, 32.0), id, Role::Switch, label, act).on = Some(on);
        w + 46.0
    }

    /// [−  80 ms  +]. Shift takes ten steps at once; the number itself can be typed over.
    pub fn stepper(&mut self, x: f32, y: f32, label: &str, key: &'static str) -> f32 {
        let k = self.look.clone();
        let (min, max, _, unit_, v) = number(key, &self.snap.cfg);
        let w = 148.0;
        let r = rect(x, y, w, 34.0);
        self.pen.round(r, 7.0, k.over, 1.0);
        let slot = Slot::Num(key);
        for (i, (ic, d, at, stop)) in [("minus", -1, x, v <= min), ("plus", 1, x + w - 34.0, v >= max)].into_iter().enumerate() {
            let b = rect(at, y, 34.0, 34.0);
            let id = uid(key, i);
            let (h, dn) = self.feel(id);
            self.pen.round(b.grow(-3.0), 5.0, k.t1, if stop { 0.0 } else { 0.09 * h });
            self.pen.icon(icon(ic), b.cx() - 7.0, b.cy() - 7.0 + dn, 14.0, 2.2, if stop { k.t3 } else { k.t1 }, if stop { 0.45 } else { 1.0 });
            let z = self.zone(b, id, Role::Button, &format!("{} {label}", if d < 0 { "Less" } else { "More" }), Act::Step(key, d));
            z.off = stop;
        }
        let mid = rect(x + 34.0, y, w - 68.0, 34.0);
        if self.edit.as_ref().is_some_and(|e| e.slot == slot) { self.edit_line(mid.grow(-2.0), slot, face(14.0, 550).tnum(), "", true); }
        else {
            let s = if unit_.is_empty() { v.to_string() } else { format!("{v} {unit_}") };
            self.pen.label(&s, face(14.0, 550).tnum(), Align::Mid, mid.cx(), mid.cy(), mid.w, k.t1, 1.0);
            self.zone(mid, uid("edit", slot), Role::Field, label, Act::Edit(slot));
        }
        w
    }
    /// A line and a knob. It says what it is while you drag it, and writes it down when you let go.
    pub fn slider(&mut self, x: f32, y: f32, w: f32, label: &str, key: &'static str, off: bool) {
        let k = self.look.clone();
        let p = self.ap();
        let (min, max, _, unit_, v) = number(key, &self.snap.cfg);
        let v = self.slide.filter(|s| s.0 == key).map_or(v, |s| s.3);
        let id = uid("slider", key);
        let (h, d) = self.feel(id);
        let (cy, o) = (y + 17.0, if off { 0.4 } else { 1.0 });
        let at = x + (v - min) as f32 / (max - min) as f32 * w;
        self.pen.round(rect(x, cy - 2.5, w, 5.0), 2.5, mix(k.over, k.t1, 0.16), o);
        self.pen.round(rect(x, cy - 2.5, at - x, 5.0), 2.5, p.cs, o);
        // Where it starts out: a notch to come back to.
        let home = x + (number(key, &crate::config::Config::default()).4 - min) as f32 / (max - min) as f32 * w;
        self.pen.round(rect(home - 1.0, cy + 9.0, 2.0, 5.0), 1.0, k.t3, 0.8 * o);
        self.pen.disc(at, cy, 8.0 + h * 1.5 - d * 1.5, k.t1, o);
        self.pen.label(&format!("{v}{unit_}"), face(14.0, 550).tnum(), Align::Left, x + w + 22.0, cy, 0.0, k.t1, o);
        self.zone(rect(x - KNOB, y, w + 2.0 * KNOB, 34.0), id, Role::Slider, label, Act::Slide(key)).off = off;
    }
    /// The mouse is at `x` with a knob in its hand.
    pub fn slid(&mut self, x: f32) {
        let Some((key, x0, w, was)) = self.slide else { return };
        let (min, max, step, ..) = number(key, &self.snap.cfg);
        let v = min + (unit((x - x0) / w) * (max - min) as f32 / step as f32).round() as i64 * step;
        if v == was { return; }
        self.slide = Some((key, x0, w, v));
        self.dirty = true;
        super::hud::try_on(key, v as u32);
    }
    pub fn nudge(&mut self, key: &'static str, d: i64) {
        self.bump(key, d);
        let v = number(key, &self.state.cfg.read()).4;
        super::hud::try_on(key, v as u32);
    }

    // ── a colour ──

    /// What the bar is painted with right now, held knob included.
    pub fn overlay_color(&self) -> Rgb {
        if self.dye.is_some() { return tint::unhsv(self.hsv); }
        self.snap.cfg.overlay_color.as_deref().and_then(tint::hex).unwrap_or(self.ap().c)
    }
    pub fn overlay_ink(&self) -> super::look::Ink {
        if self.dye.is_none() && self.snap.cfg.overlay_color.is_none() { return self.ap(); }
        super::look::Ink::dye(super::look::theme(&self.snap.cfg.theme), self.overlay_color())
    }
    /// The square (how much of it, how bright) with the hues under it. `r` is both.
    pub fn picker(&mut self, r: Rect, off: bool) {
        let k = self.look.clone();
        let o = if off { 0.4 } else { 1.0 };
        let now = self.overlay_color();
        // The knobs follow the colour, but grey has no hue and black has nothing: there they stay where they were.
        if self.dye.is_none() && tint::code(tint::unhsv(self.hsv)) != tint::code(now) {
            let n = tint::hsv(now);
            self.hsv = [if n[1] > 0.0 { n[0] } else { self.hsv[0] }, if n[2] > 0.0 { n[1] } else { self.hsv[1] }, n[2]];
        }
        let [h, s, v] = self.hsv;
        let (sq, st) = (rect(r.x, r.y, r.w, r.h - 26.0), rect(r.x, r.bottom() - 14.0, r.w, 14.0));
        let full = tint::unhsv([h, 1.0, 1.0]);
        self.pen.clip_round(sq, 7.0);
        self.pen.fill(sq, full, o);
        self.pen.grad(sq, (sq.x, 0.0), (sq.right(), 0.0), &[(0.0, [255.0; 3], o), (1.0, [255.0; 3], 0.0)]);
        self.pen.grad(sq, (0.0, sq.y), (0.0, sq.bottom()), &[(0.0, [0.0; 3], 0.0), (1.0, [0.0; 3], o)]);
        self.pen.unclip();
        self.pen.clip_round(st, 7.0);
        self.pen.grad(st, (st.x, 0.0), (st.right(), 0.0), &std::array::from_fn::<_, 7, _>(|i| { let u = i as f32 / 6.0; (u, tint::unhsv([u, 1.0, 1.0]), o) }));
        self.pen.unclip();
        for (hue, b, x, y, c, name) in [(false, sq, s, 1.0 - v, now, "How strong the color is"), (true, st, h, 0.5, full, "Hue")] {
            let id = uid("dye", hue);
            let (hv, d) = self.feel(id);
            let q = 7.5 + hv * 1.5 - d;
            let (x, y) = (b.x + x * b.w, b.y + y * b.h);
            self.pen.disc(x, y, q + 2.5, [0.0; 3], 0.35 * o);
            self.pen.disc(x, y, q + 1.5, [255.0; 3], o);
            self.pen.disc(x, y, q - 1.0, c, o);
            if self.tabbed && self.focus == Some(id) { self.pen.ring(b.grow(3.0), 10.0, 2.0, k.t1, 1.0); }
            self.zone(b.grow(EDGE), id, Role::Slider, name, Act::Dye(hue)).off = off;
        }
    }
    pub fn dyed(&mut self, x: f32, y: f32) {
        let Some((hue, r)) = self.dye else { return };
        let (u, w) = (unit((x - r.x) / r.w), unit((y - r.y) / r.h));
        if hue { self.hsv[0] = u.min(0.9999); } else { (self.hsv[1], self.hsv[2]) = (u, 1.0 - w); }
        self.dirty = true;
        super::hud::try_color(Some(tint::unhsv(self.hsv)));
    }
    pub fn dye_step(&mut self, hue: bool, d: (f32, f32)) {
        if hue { self.hsv[0] = (self.hsv[0] + d.0 / 72.0).rem_euclid(1.0); } else { (self.hsv[1], self.hsv[2]) = (unit(self.hsv[1] + d.0 * 0.04), unit(self.hsv[2] + d.1 * 0.04)); }
        self.dye_set();
    }
    pub fn dye_set(&mut self) {
        let c = tint::unhsv(self.hsv);
        self.set("overlay_color", json!(tint::code(c)));
        super::hud::try_color(None);
    }

    pub fn bump(&mut self, key: &'static str, d: i64) {
        self.commit();
        let (min, max, step, _, v) = number(key, &self.snap.cfg);
        // Land on round numbers: 7 with a step of 5 goes to 10, not 12.
        let to = if v % step == 0 { v + d * step } else if d > 0 { v.div_euclid(step) * step + d * step } else { v.div_euclid(step) * step + (d + 1) * step };
        let to = to.clamp(min, max);
        if to != v { self.set(key, json!(to * scale(key))); }
    }

    /// A label over whatever comes next. Returns where that goes.
    pub fn over(&mut self, s: &str, x: f32, y: f32) -> f32 { let c = self.look.t3; self.put(s, face(12.0, 550), x, y + 8.0, c); y + 24.0 }
    pub fn head(&mut self, s: &str, x: f32, cy: f32) -> f32 { let c = self.look.t1; self.put(s, face(17.0, 700).track(-0.02), x, cy, c) }
    pub fn rule(&mut self, x: f32, y: f32, w: f32) { let c = self.look.t1; self.pen.fill(rect(x, y, w, 1.0), c, 0.09); }
    /// Small print, as many lines as it needs. Returns its height.
    pub fn small(&mut self, s: &str, x: f32, y: f32, w: f32) -> f32 { let c = self.look.t3; self.pen.text(s, face(13.0, 450).wrap(0, 1.45), x, y, w, c, 1.0).1 }
    pub fn link(&mut self, s: &str, x: f32, cy: f32, act: Act) -> f32 {
        let c = self.ap().cs;
        let id = uid("link", s);
        let (h, _) = self.feel(id);
        let w = self.pen.label(s, face(14.0, 550), Align::Left, x, cy, 0.0, c, 1.0);
        self.pen.fill(rect(x, cy + 8.0, w * h, 1.0), c, 1.0);
        self.zone(rect(x - 3.0, cy - 13.0, w + 6.0, 26.0), id, Role::Link, s, act);
        w
    }
    pub fn url(u: &str) -> Act { Act::Send(json!({ "cmd": "url", "url": u })) }
    pub fn open(what: &str) -> Act { Act::Send(json!({ "cmd": "open", "what": what })) }

    // ── scrolling ──

    /// Start a box that scrolls; `tall` is what's in it. Returns how far down it is.
    pub fn scroll_in(&mut self, key: &'static str, view: Rect, tall: f32) -> f32 {
        let win = view.shift(self.off.0, self.off.1);
        let s = self.scrolls.entry(key).or_insert_with(|| Scroll { at: Spring::new(0.0, 0.2, 1.0), max: 0.0, view });
        s.max = (tall - view.h).max(0.0);
        s.view = view;
        if s.at.to > s.max { let m = s.max; s.at.go(m); }
        let y = s.at.x;
        self.regions.push((key, win));
        self.clip(view);
        y
    }
    pub fn scroll_out(&mut self, key: &'static str) {
        self.unclip();
        let Some((max, y, v)) = self.scrolls.get(key).map(|s| (s.max, s.at.x, s.view)) else { return };
        if max <= 0.5 { return; }
        let h = (v.h * v.h / (v.h + max)).max(28.0);
        let r = rect(v.right() - 11.0, v.y + (v.h - h) * (y / max).clamp(0.0, 1.0), 11.0, h);
        let id = uid("thumb", key);
        let (hot, down) = self.feel(id);
        let w = lerp(4.0, 7.0, hot.max(down));
        let c = self.look.t1;
        self.pen.round(rect(r.right() - 2.0 - w, r.y + 2.0, w, r.h - 4.0), w * 0.5, c, lerp(0.2, 0.42, hot.max(down)));
        self.zone(r, id, Role::Quiet, "", Act::Thumb(key));
    }

    // ── fields ──

    pub fn open_edit(&mut self, slot: Slot) {
        let c = &self.snap.cfg;
        let text = match slot { Slot::ModelDir => if self.snap.active == Some(super::snap::CUSTOM) { c.model_dir.display().to_string() } else { String::new() }, Slot::Bus => c.fbdirector.clone().unwrap_or_default(), Slot::Hwid | Slot::Drop => String::new(), Slot::Dye => tint::code(self.overlay_color()), Slot::Num(k) => number(k, c).4.to_string() };
        let text: Vec<char> = text.chars().collect();
        self.edit = Some(Edit { slot, at: text.len(), from: 0, text, slide: 0.0 });
        self.blink = self.t;
    }
    /// Done typing: what's in the field counts.
    pub fn commit(&mut self) {
        let Some(e) = self.edit.take() else { return };
        let s: String = e.text.iter().collect::<String>().trim().to_owned();
        self.dirty = true;
        match e.slot {
            Slot::Num(k) => { let (min, max, _, _, v) = number(k, &self.snap.cfg); if let Ok(n) = s.parse::<i64>() { let n = n.clamp(min, max); if n != v { self.set(k, json!(n * scale(k))); } } }
            Slot::Bus => if s != self.snap.cfg.fbdirector.clone().unwrap_or_default() { self.set("fbdirector", if s.is_empty() { Value::Null } else { json!(s) }); },
            Slot::Hwid => if !s.is_empty() { let mut v = self.snap.cfg.skip_hwids.clone(); v.push(s); self.set("skip_hwids", json!(v)); },
            Slot::Drop => if !s.is_empty() { let mut v = self.snap.cfg.filter_words.clone(); if !v.iter().any(|w| w.to_lowercase() == s.to_lowercase()) { v.push(s); self.set("filter_words", json!(v)); } },
            Slot::Dye => {
                let c = if s.starts_with('#') { s.clone() } else { format!("#{s}") };
                match tint::hex(&c).filter(|_| c.is_ascii() && matches!(c.len(), 4 | 7)) {
                    Some(c) if tint::code(c) == tint::code(self.overlay_color()) => {}
                    Some(c) => { self.set("overlay_color", json!(tint::code(c))); super::hud::try_color(None); }
                    None => self.note("error", &format!("\u{201c}{s}\u{201d} isn't a color. They look like #ff005d")),
                }
            }
            Slot::ModelDir => {} // that one has a button
        }
    }
    pub fn typed(&mut self, s: &str) {
        let Some(e) = &mut self.edit else { return };
        if matches!(self.mode, crate::state::Mode::Injecting) { return; }
        let num = matches!(e.slot, Slot::Num(_));
        let new: Vec<char> = s.chars().filter(|c| !c.is_control() && (!num || c.is_ascii_digit())).collect();
        if new.is_empty() { return; }
        let (a, b) = (e.at.min(e.from), e.at.max(e.from));
        e.text.splice(a..b, new.iter().copied());
        (e.at, e.from) = (a + new.len(), a + new.len());
        self.blink = self.t;
        self.dirty = true;
    }
    pub fn edit_key(&mut self, vk: u16, shift: bool, ctrl: bool) -> bool {
        self.blink = self.t;
        let Some(e) = &mut self.edit else { return false };
        let n = e.text.len();
        let (a, b) = (e.at.min(e.from), e.at.max(e.from));
        let word = |t: &[char], mut i: usize, on: bool| { if on { while i < t.len() && !t[i].is_alphanumeric() { i += 1; } while i < t.len() && t[i].is_alphanumeric() { i += 1; } } else { while i > 0 && !t[i - 1].is_alphanumeric() { i -= 1; } while i > 0 && t[i - 1].is_alphanumeric() { i -= 1; } } i };
        let to = match vk {
            0x25 => if ctrl { word(&e.text, e.at, false) } else if a != b && !shift { a } else { e.at.saturating_sub(1) },
            0x27 => if ctrl { word(&e.text, e.at, true) } else if a != b && !shift { b } else { (e.at + 1).min(n) },
            0x24 => 0,
            0x23 => n,
            0x08 | 0x2E => {
                let (a, b) = if a != b { (a, b) } else if vk == 0x08 { (if ctrl { word(&e.text, a, false) } else { a.saturating_sub(1) }, a) } else { (a, if ctrl { word(&e.text, a, true) } else { (a + 1).min(n) }) };
                e.text.drain(a..b);
                (e.at, e.from) = (a, a);
                return true;
            }
            0x41 if ctrl => { (e.from, e.at) = (0, n); return true; }
            0x43 | 0x58 if ctrl => {
                let s: String = e.text[a..b].iter().collect();
                if vk == 0x58 { e.text.drain(a..b); (e.at, e.from) = (a, a); }
                if !s.is_empty() { let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(s)); }
                return true;
            }
            0x56 if ctrl => { if let Ok(s) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) { self.typed(s.trim()); } return true; }
            0x0D => { if e.slot == Slot::ModelDir { let s: String = e.text.iter().collect(); self.send(json!({ "cmd": "model_dir", "path": s })); } self.commit(); return true; }
            0x1B => { self.edit = None; return true; }
            0x09 => { self.commit(); return false; }
            _ => return !ctrl, // it's a letter: WM_CHAR has it
        };
        e.at = to;
        if !shift { e.from = to; }
        true
    }
    pub fn caret_to(&mut self, slot: Slot, keep: bool) {
        let Some(z) = self.zones.iter().rev().find(|z| z.id == uid("edit", slot)).map(|z| z.r) else { return };
        let Some((s, slide)) = self.edit.as_ref().filter(|e| e.slot == slot).map(|e| (e.text.iter().collect::<String>(), e.slide)) else { return };
        let mono = !matches!(slot, Slot::Num(_));
        let f = if mono { face(13.0, 400).mono() } else { face(14.0, 550).tnum() };
        let pad = if mono { 12.0 } else { (z.w - self.pen.wide(&s, f)) * 0.5 };
        let u = self.pen.letter_at(&s, f, 0.0, self.mouse.0 - z.x - pad + slide, 5.0) as usize;
        let at = s.chars().scan(0, |n, c| { let was = *n; *n += c.len_utf16(); Some(was) }).take_while(|n| *n < u).count();
        if let Some(e) = &mut self.edit { e.at = at.min(e.text.len()); if !keep { e.from = e.at; } }
        self.blink = self.t;
    }

    /// A box to type in.
    pub fn field(&mut self, r: Rect, slot: Slot, label: &str, hint: &str) {
        let k = self.look.clone();
        let c = self.ap().cs;
        let on = self.edit.as_ref().is_some_and(|e| e.slot == slot);
        self.pen.round(r, 7.0, k.over, 1.0);
        if on { self.pen.ring(r, 7.0, 2.0, c, 1.0); self.edit_line(r, slot, face(13.0, 400).mono(), hint, false); return; }
        let text = match slot { Slot::Bus => self.snap.cfg.fbdirector.clone().unwrap_or_default(), Slot::Dye => tint::code(self.overlay_color()), Slot::ModelDir if self.snap.active == Some(super::snap::CUSTOM) => self.snap.cfg.model_dir.display().to_string(), _ => String::new() };
        let (s, c) = if text.is_empty() { (hint, k.t3) } else { (text.as_str(), k.t1) };
        self.pen.label(s, face(13.0, 400).mono(), Align::Left, r.x + 12.0, r.cy(), r.w - 24.0, c, 1.0);
        self.zone(r, uid("edit", slot), Role::Field, label, Act::Edit(slot));
    }
    fn edit_line(&mut self, r: Rect, slot: Slot, f: Face, hint: &str, mid: bool) {
        let k = self.look.clone();
        let c = self.ap().c;
        let Some((text, at, from, slide)) = self.edit.as_ref().map(|e| (e.text.clone(), e.at, e.from, e.slide)) else { return };
        let s: String = text.iter().collect();
        let u = |n: usize| text[..n.min(text.len())].iter().map(|c| c.len_utf16() as u32).sum::<u32>();
        let w = self.pen.wide(&s, f);
        let inner = rect(r.x + 10.0, r.y, r.w - 20.0, r.h);
        let cx = if at == 0 { 0.0 } else { self.pen.letters(&s, f, 0.0, 0, u(at)).w };
        let slide = if mid { 0.0 } else { slide.clamp(cx - inner.w + 4.0, cx.max(4.0) - 4.0).max(0.0) };
        if let Some(e) = &mut self.edit { e.slide = slide; }
        let x = if mid { r.cx() - w * 0.5 } else { r.x + 12.0 - slide };
        self.clip(rect(inner.x, r.y, inner.w, r.h));
        if at != from {
            let (a, b) = (at.min(from), at.max(from));
            let x0 = if a == 0 { 0.0 } else { self.pen.letters(&s, f, 0.0, 0, u(a)).w };
            let x1 = self.pen.letters(&s, f, 0.0, 0, u(b)).w;
            self.pen.round(rect(x + x0, r.cy() - 10.0, x1 - x0, 20.0), 2.0, c, 0.4);
        }
        if s.is_empty() { self.pen.label(hint, f, Align::Left, x, r.cy(), 0.0, k.t3, 1.0); } else { self.pen.label(&s, f, Align::Left, x, r.cy(), 0.0, k.t1, 1.0); }
        if ((self.t - self.blink) * 1.9) as i64 % 2 == 0 { self.pen.fill(rect(x + cx, r.cy() - 9.0, 1.5, 18.0), k.t1, 1.0); }
        self.unclip();
        self.zone(r, uid("edit", slot), Role::Field, hint, Act::Edit(slot));
    }

    // ── what floats ──

    pub fn toggle_pop(&mut self, at: Rect, menu: Menu) {
        if self.pop.as_ref().is_some_and(|p| p.menu == menu) { self.pop = None; return; }
        let s = self.snap.clone();
        let item = |label: String, on: bool, act: Act| Item { label, cover: None, on, act };
        let model = |id: &'static str, on: bool, act: Act| Item { label: s.name(id), cover: Some(id), on, act };
        let (have, _) = self.shelves();
        let cfg = &s.cfg;
        let items = match menu {
            Menu::Themes => vec![],
            Menu::Models => have.iter().map(|id| model(id, s.active == Some(*id), if *id == super::snap::CUSTOM { Act::Shut } else { Act::Use(id, (at.cx() - self.main().x, at.cy() - TOP)) })).collect(),
            Menu::Langs => LANGS.iter().map(|(k, n)| item((*n).into(), cfg.language == *k, Act::Set("language", json!(k)))).collect(),
            Menu::Mics => std::iter::once(item("Windows' default".into(), cfg.input_device.is_none(), Act::Set("input_device", Value::Null)))
                .chain(self.mics.iter().map(|m| item(m.clone(), cfg.input_device.as_ref() == Some(m), Act::Set("input_device", json!(m))))).collect(),
            Menu::FilesModel => std::iter::once(item("Same as dictation".into(), cfg.files_model == "active", Act::Set("files_model", json!("active"))))
                .chain(have.iter().filter(|x| **x != super::snap::CUSTOM).map(|id| model(id, cfg.files_model == *id, Act::Set("files_model", json!(id))))).collect(),
            Menu::FilesOrder => [("name", "By name"), ("modified", "By file date"), ("added", "As dropped")].iter().map(|(k, n)| item((*n).into(), json!(cfg.files_order) == json!(k), Act::Set("files_order", json!(k)))).collect(),
            Menu::BenchModels => {
                let b = self.bench.models.clone();
                std::iter::once(item("The active model".into(), b == "active", Act::Bench(super::bench::Do::Models("active".into()))))
                    .chain(have.iter().map(|id| model(id, b == *id, Act::Bench(super::bench::Do::Models((*id).into())))))
                    .chain((have.len() > 1).then(|| item(format!("All {} of them", have.len()), b == "all", Act::Bench(super::bench::Do::Models("all".into()))))).collect()
            }
            Menu::Log => ["error", "warn", "info", "debug", "trace"].iter().map(|l| item((*l).into(), cfg.log_level == *l, Act::Set("log_level", json!(l)))).collect(),
        };
        let mut open = Spring::new(0.0, 0.26, 0.8);
        open.go(1.0);
        if let Some(x) = self.scrolls.get_mut("pop") { x.at.jump(0.0); }
        self.pop = Some(Popped { menu, at, open, items });
        if self.tabbed { self.focus = None; }
    }

    fn popped(&mut self) {
        let Some(mut p) = self.pop.take() else { return };
        self.moving |= p.open.step(self.dt);
        // Everything behind it is one big "never mind", to a mouse and to a screen reader.
        self.pen.said.clear();
        self.zone(rect(0.0, 0.0, self.w, self.h), 3, Role::Quiet, "", Act::Shut);
        let k = self.look.clone();
        let cs = self.ap().cs;
        let grid = p.menu == Menu::Themes;
        let f = face(14.0, 500);
        let (w, tall) = if grid { (5.0 * 122.0 + 30.0, self.theme_rows().last().map_or(0.0, |r| r.1) + 20.0) } else {
            let w = p.items.iter().map(|i| self.pen.wide(&i.label, face(14.0, 700)) + if i.cover.is_some() { 80.0 } else { 40.0 }).fold(p.at.w.max(140.0), f32::max);
            (w.min(460.0), p.items.iter().map(|i| if i.cover.is_some() { 46.0 } else { 34.0 }).sum::<f32>() + 12.0)
        };
        let room = (self.h - p.at.bottom() - 18.0, p.at.y - 14.0);
        let up = tall > room.0 && room.1 > room.0;
        let h = tall.min(if up { room.1 } else { room.0 }).min(620.0);
        let x = p.at.x.min(self.w - w - 8.0).max(8.0);
        let r = rect(x, if up { p.at.y - h - 6.0 } else { p.at.bottom() + 6.0 }, w, h);
        let o = p.open.x;
        self.pen.around(p.at.cx().clamp(r.x, r.right()), if up { r.bottom() } else { r.y }, lerp(0.92, 1.0, o), lerp(0.92, 1.0, o), 0.0);
        self.pen.fade = unit(o * 2.0);
        self.pen.shadow(r, 8.0, 40.0, 0.45);
        self.pen.round(r, 8.0, k.over, 1.0);
        self.pen.ring(r, 8.0, 1.0, k.t1, 0.1);
        self.zone(r, 4, Role::Quiet, "", Act::Nil);
        let y0 = self.scroll_in("pop", r.grow(-1.0), tall - 2.0);
        self.shift(r.x, r.y - y0);
        if grid { self.theme_grid(r.h, y0); } else {
            let mut y = 6.0;
            for (i, it) in p.items.iter().enumerate() {
                let ih = if it.cover.is_some() { 46.0 } else { 34.0 };
                let b = rect(6.0, y, w - 12.0, ih);
                y += ih;
                if b.bottom() < y0 || b.y > y0 + r.h { continue; }
                let id = uid("item", i);
                let (hot, _) = self.feel(id);
                self.pen.round(b, 5.0, k.t1, 0.07 * hot);
                let mut tx = b.x + 12.0;
                if let Some(t) = it.cover.and_then(|c| self.thumb(c, 36.0, 1.0)) { self.pen.pic(&t, rect(b.x + 5.0, b.cy() - 18.0, 36.0, 36.0), 4.0, 1.0); tx = b.x + 53.0; }
                self.pen.label(&it.label, if it.on { face(14.0, 700) } else { f }, Align::Left, tx, b.cy(), b.right() - tx - 10.0, if it.on { cs } else { k.t1 }, 1.0);
                self.zone(b, id, Role::Radio, &it.label, it.act.clone()).on = Some(it.on);
            }
        }
        self.unshift();
        self.scroll_out("pop");
        self.pen.fade = 1.0;
        self.pen.unturn();
        self.pop = Some(p);
    }

    /// (group title or theme, y) for the grid: rows of five under their titles.
    fn theme_rows(&self) -> Vec<(Result<Vec<&'static look::Theme>, &'static str>, f32)> {
        let mut y = 12.0;
        let mut v = vec![];
        for (mode, title) in GROUPS {
            v.push((Err(title), y));
            y += 26.0;
            let all: Vec<_> = look::themes().iter().filter(|t| t.mode == mode).collect();
            for row in all.chunks(5) { v.push((Ok(row.to_vec()), y)); y += 142.0; }
            y += 4.0;
        }
        v.push((Err(""), y));
        v
    }
    fn theme_grid(&mut self, h: f32, y0: f32) {
        let k = self.look.clone();
        let cs = self.ap().cs;
        let wish = self.snap.wish();
        let now = look::theme(&self.snap.cfg.theme).id.clone();
        for (row, y) in self.theme_rows() {
            if y > y0 + h || y + 142.0 < y0 { continue; }
            let row = match row { Err(t) => { self.put(t, face(12.0, 550), 16.0, y + 10.0, k.t3); continue; } Ok(r) => r };
            for (i, t) in row.into_iter().enumerate() {
                let b = rect(12.0 + i as f32 * 122.0, y, 118.0, 138.0);
                let id = uid("skin", &t.id);
                let (hot, d) = self.feel(id);
                self.pen.round(b, 6.0, k.t1, 0.07 * hot);
                // Previewed as the cover you're looking at, in that theme's ink.
                let key = uid("theme", &t.id);
                let have = (uid(wish, (key, 240_u32)), 424_u32);
                let pic = if self.thumbs.contains_key(&have) { self.thumb_in(wish, &k.inks[0], key, 106.0, 1.0) } else { let l = look::Look::new(t); self.thumb_in(wish, l.ink(wish), key, 106.0, 1.0) };
                let c = rect(b.x + 6.0, b.y + 6.0, 106.0, 106.0).grow(-d * 3.0);
                if let Some(pic) = pic { self.pen.pic(&pic, c, 4.0, 1.0); }
                let on = t.id == now;
                if on { self.pen.ring(c.grow(4.0), 7.0, 2.0, cs, 1.0); }
                self.pen.label(&t.name, face(12.0, if on { 700 } else { 550 }), Align::Left, b.x + 6.0, b.y + 125.0, 106.0, if on { cs } else { k.t1 }, 1.0);
                self.zone(b, id, Role::Radio, &t.name, Act::Theme(t.id.clone())).on = Some(on);
            }
        }
    }

    pub fn overlays(&mut self) {
        self.popped();
        let k = self.look.clone();
        // A note, over the bar.
        if let Some((kind, text, until)) = self.toast.as_ref().map(|t| (t.kind.clone(), t.text.clone(), t.until)) {
            let a = self.on_spring(uid("toast", 0), until - self.t > 0.25 || calm());
            let f = face(14.0, 550).wrap(3, 1.4);
            let (tw, th) = self.pen.size(&text, f, 460.0);
            let r = rect(self.w * 0.5 - tw * 0.5 - 30.0, self.h - 116.0 - th - 22.0 + (1.0 - a) * 16.0, tw + 48.0, th + 20.0);
            self.pen.fade = unit(a);
            self.pen.shadow(r, 8.0, 24.0, 0.35);
            self.pen.round(r, 8.0, k.over, 1.0);
            self.pen.ring(r, 8.0, 1.0, k.t1, 0.1);
            let c = match kind.as_str() { "error" => mix(k.err, k.t1, 0.1), "ok" => k.ok, _ => k.t3 };
            self.pen.disc(r.x + 17.0, r.y + 10.0 + 9.8, 4.0, c, 1.0);
            self.pen.text(&text, f, r.x + 31.0, r.y + 10.0, 460.0, k.t1, 1.0);
            self.pen.fade = 1.0;
            self.zone(r, 5, Role::Quiet, &text, Act::Nil);
        } else { let id = uid("toast", 0); let t = self.t; let f = self.feel_of(id, 0.0); f.0.jump(0.0); f.2 = t; }
        // Files on their way in.
        if let Some(n) = self.drag {
            let p = self.ap();
            let r = rect(0.0, 0.0, self.w, self.h);
            self.pen.fill(r, p.deep, 0.94);
            self.pen.ring(r.grow(-16.0), 12.0, 3.0, p.c, 1.0);
            let big = if n == 0 { "No audio in there".into() } else { format!("Drop to transcribe {}", super::snap::count(n, "file")) };
            self.pen.label(&big, face(56.0, 800).track(-0.05), Align::Mid, self.w * 0.5, self.h * 0.5 - 10.0, 0.0, p.text, 1.0);
            self.pen.label("Everything stays on this machine", face(16.0, 500), Align::Mid, self.w * 0.5, self.h * 0.5 + 40.0, 0.0, p.dim, 1.0);
        }
        // What this thing is, or why it's grey.
        if self.tip_up() {
            if let Some((r, tip)) = self.zones.iter().rev().find(|z| Some(z.id) == self.hot && !z.tip.is_empty()).map(|z| (z.r, z.tip.clone())) {
                let f = face(12.5, 500).wrap(6, 1.4);
                let (tw, th) = self.pen.size(&tip, f, 300.0);
                let w = tw + 20.0;
                let y = if r.bottom() + th + 26.0 > self.h { r.y - th - 20.0 } else { r.bottom() + 7.0 };
                let b = rect((r.cx() - w * 0.5).clamp(8.0, (self.w - w - 8.0).max(8.0)), y, w, th + 12.0);
                self.pen.shadow(b, 6.0, 14.0, 0.3);
                self.pen.round(b, 6.0, k.t1, 1.0);
                self.pen.text(&tip, f, b.x + 10.0, b.y + 6.0, 300.0, k.base, 1.0);
            }
        }
        let _ = Page::Core;
    }
}
