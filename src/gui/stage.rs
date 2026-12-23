// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * stage.rs
 *
 * Version: @(#)stage.rs 0.7.0 2026
 *
 * Description: The Show.
 *              Title bar, rail, the big cover on top, the bar at the bottom.
 *              Cover fly from list to wall and back, never blink, never copied.
 *              Man talk: bar grow until it is whole window. Man stop: word jump
 *              out of sound. Then bar go small again.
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

use std::f32::consts::{PI, TAU};

use super::app::{uid, Act, App, Page, Role, Wash, BAR, GAP, TOP};
use super::art::{self, Life};
use super::bits::{icon, Menu};
use super::draw::{face, rect, Align, Path, Pic, Rect};
use super::look::Ink;
use super::snap::{bytes, dev_called, dev_name};
use super::spring::{calm, lerp, unit};
use super::talk::{climb, WORDS};
use super::tint::{mix, Rgb};
use super::wave;
use crate::state::{Mode, ModelStatus};

pub const COMPACT: f32 = 84.0;
/// The head of the other nine pages.
pub const HEAD: f32 = 116.0;

/// A cover's place: a rectangle, and `k`: 1 bleeds across the whole hero, 0 is a square.
#[derive(Clone, Copy, Default)]
pub struct Place { pub r: Rect, pub k: f32 }

impl App {
    // ── where things go ──

    pub fn feat(&self) -> &'static str { self.detail.unwrap_or_else(|| self.snap.wish()) }
    pub fn hc(&self) -> f32 { (self.main().h * 0.5).clamp(226.0, 330.0).round() }
    pub fn hm(&self) -> f32 { (self.main().h * 0.4).clamp(208.0, 256.0).round() }
    fn at(&self, key: &str) -> f32 { self.scrolls.get(key).map_or(0.0, |s| s.at.x) }
    fn cc(&self) -> f32 { unit(self.at("core") / (self.hc() - COMPACT)) }
    fn cm(&self) -> f32 { unit(self.at("models") / (self.hm() - COMPACT)) }
    pub fn hero_h(&self) -> f32 { self.hero.x - self.v[0].x * self.cc() * (self.hc() - COMPACT) - self.v[1].x * self.cm() * (self.hm() - COMPACT) }
    pub fn measure(&mut self) {
        let to = if self.detail.is_some() { self.main().h } else { match self.page { Page::Core => self.hc(), Page::Models => self.hm(), _ => HEAD } };
        self.hero.go(to);
    }
    pub fn detail_s(&self) -> f32 { let m = self.main(); (m.h * 0.46).min(m.w * 0.34).min(340.0).round() }

    /// The models in the order the page lists them: yours first, then the ones to get.
    pub fn shelves(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        let mut have: Vec<_> = self.snap.models.iter().filter(|m| m.installed).map(|m| m.spec.id).collect();
        if self.snap.active == Some(super::snap::CUSTOM) { have.insert(0, super::snap::CUSTOM); }
        (have, self.snap.models.iter().filter(|m| !m.installed).map(|m| m.spec.id).collect())
    }
    /// y of every row under the hero, and where the second list's title goes.
    pub fn row_tops(&self) -> (Vec<(&'static str, f32)>, f32) {
        let (have, get) = self.shelves();
        let mut y = 50.0;
        let mut v = vec![];
        for id in &have { v.push((*id, y)); y += 72.0; }
        if have.is_empty() { y = 0.0; }
        let second = y + if have.is_empty() { 20.0 } else { 22.0 };
        y = second + 30.0;
        for id in &get { v.push((*id, y)); y += 72.0; }
        (v, second)
    }
    pub fn settle_rows(&mut self, jump: bool) { for (id, y) in self.row_tops().0 { if let Some(r) = self.rows.get_mut(id) { if jump || r.y.x == 0.0 { r.y.jump(y) } else { r.y.go(y) } } } }
    fn row_place(&self, id: &str) -> Place {
        let i = self.row_tops().0.iter().position(|r| r.0 == id).unwrap_or(0) as f32;
        let y = self.rows.get(id).map_or(0.0, |r| r.y.x);
        Place { r: rect(32.0, self.hm() + y + 8.0 - self.at("models") + self.row_shift(i), 56.0, 56.0), k: 0.0 }
    }
    pub fn row_shift(&self, i: f32) -> f32 { (1.0 - self.v[1].x) * (46.0 + i * 26.0) }
    fn feat_place(&self) -> Place {
        let m = self.main();
        if self.detail.is_some() { let s = self.detail_s(); return Place { r: rect(m.w - 32.0 - s, 32.0, s, s), k: 0.0 }; }
        if self.page == Page::Models { let c = self.cm(); let (h, s) = (lerp(self.hm(), COMPACT, c), lerp(self.hm() - 56.0, 56.0, c)); return Place { r: rect(m.w - 32.0 - s, (h - s) * 0.5, s, s), k: 0.0 }; }
        Place { r: rect(0.0, 0.0, m.w, self.hero_h()), k: 1.0 }
    }
    fn place(&self, id: &str) -> Place {
        let Some(r) = self.rows.get(id) else { return Place::default() };
        let t = if r.feat { self.feat_place() } else { self.row_place(id) };
        let f = |i: usize| r.fly[i].x;
        Place { r: rect(t.r.x + f(0), t.r.y + f(1), (t.r.w + f(2)).max(0.0), (t.r.h + f(3)).max(0.0)), k: t.k + f(4) }
    }

    /// Before anything changes places: where every cover is right now.
    pub fn before(&self) -> (Vec<(&'static str, Place)>, &'static str, bool) { (self.rows.keys().map(|id| (*id, self.place(id))).collect(), self.feat(), self.page != Page::Models) }
    /// After: every cover keeps its place and its speed, and springs to wherever it belongs now.
    pub fn after(&mut self, (was, f0, core0): (Vec<(&'static str, Place)>, &'static str, bool), from: Option<(f32, f32)>) {
        let (f1, core1) = (self.feat(), self.page != Page::Models);
        self.measure();
        if f1 != f0 {
            let r = was.iter().find(|w| w.0 == f1).map_or(Rect::default(), |w| w.1.r);
            let from = from.unwrap_or(if core0 { (self.main().w * 0.75, self.hc() * 0.5) } else { (r.cx(), r.cy()) });
            let mut p = super::spring::Spring::new(0.0, 0.75, 1.0);
            p.go(1.0);
            self.wash.push(Wash { id: f1, p, from });
            if calm() { self.wash.drain(..self.wash.len() - 1); }
        }
        for (id, p) in was {
            let feat = id == f1;
            let had = self.rows.get(id).is_some_and(|r| r.feat);
            if let Some(r) = self.rows.get_mut(id) { r.feat = feat; }
            let t = if feat { self.feat_place() } else { self.row_place(id) };
            let Some(r) = self.rows.get_mut(id) else { continue };
            // It wasn't on screen, or it's about to not be: it fades, it doesn't fly.
            if (core0 && !had) || (core1 && !feat) { for s in &mut r.fly { s.jump(0.0); } let on = if feat { 1.0 } else { 0.0 }; r.a.jump(on); continue; }
            for (s, d) in r.fly.iter_mut().zip([p.r.x - t.r.x, p.r.y - t.r.y, p.r.w - t.r.w, p.r.h - t.r.h, p.k - t.k]) { let v = s.v; s.go(0.0); s.put(d, v); }
            r.a.jump(1.0);
        }
    }
    /// The model dictation runs on changed: the covers swap places, the colour wipes across.
    pub fn change_active(&mut self, was: &'static str, from: (f32, f32)) {
        let mut old = self.before();
        old.1 = was;
        self.after(old, Some(from));
        self.tint_a = *self.look.ink(was);
        self.tint_t.put(0.0, 0.0);
        self.tint_t.go(1.0);
    }
    /// The colours of the bar: the active model's, or on their way there.
    pub fn ap(&self) -> Ink { let i = *self.look.ink(self.snap.wish()); if self.tint_t.x < 1.0 { self.tint_a.toward(&i, self.tint_t.x.clamp(0.0, 1.0)) } else { i } }

    // ── the frame ──

    pub fn paint(&mut self) {
        let look = self.look.clone();
        let p = self.ap();
        self.zones.clear();
        self.regions.clear();
        self.pen.rough = if look.light { 0.4 } else { 1.0 };
        self.pen.begin(mix(look.well, p.deep, 0.16));
        self.title_bar(&p);
        let e = self.talk.ex.x;
        if e < 0.995 { self.rail(&p); self.main_panel(); }
        self.deck(&p);
        self.overlays();
        if self.tabbed { if let Some(r) = self.focus.and_then(|f| self.zones.iter().rev().find(|z| z.id == f)).map(|z| z.r) { self.pen.ring(r.grow(3.0), 8.0, 2.0, look.t1, 1.0); } }
        self.point();
        let t = self.t;
        if self.thumbs.len() > 160 { self.thumbs.retain(|_, x| t - x.1 < 3.0); }
    }

    fn title_bar(&mut self, p: &Ink) {
        let k = self.look.clone();
        let id = uid("rail", 0);
        let r = rect(23.0, 5.0, 30.0, 30.0);
        if self.w >= 1040.0 {
            let (h, d) = self.feel(id);
            self.pen.round(r, 6.0, k.t1, 0.06 * h);
            self.pen.around(r.cx(), r.cy(), 1.0 - d * 0.12, 1.0 - d * 0.12, 0.0);
            self.pen.icon(icon("fold"), r.x + 7.0, r.y + 7.0, 16.0, 1.7, mix(k.t3, k.t1, h), 1.0);
            self.pen.unturn();
            let open = self.mini.to < 0.5;
            self.zone(r, id, Role::Button, if open { "Collapse the sidebar" } else { "Expand the sidebar" }, Act::Rail);
        }
        let mut x = if self.w >= 1040.0 { 65.0 } else { 23.0 };
        for h in [6.0, 13.0, 16.0, 9.0, 5.0] { self.pen.round(rect(x, 20.0 - h * 0.5, 2.5, h), 1.25, p.cs, 1.0); x += 4.5; }
        self.pen.label("DivineVoice", face(13.0, 650).track(-0.01), Align::Left, x + 7.0, 20.0, 0.0, k.t1, 1.0);

        // Caption buttons, 46 wide, like every other window on the machine.
        let mut x = self.w;
        for (i, (name, act)) in [("Close", Act::Close), ("Maximize", Act::Max), ("Minimize", Act::Min)].into_iter().enumerate() {
            x -= 46.0;
            let id = uid("cap", i);
            let (h, _) = self.feel(id);
            let r = rect(x, 0.0, 46.0, TOP);
            let (bg, fg) = if i == 0 { ([196.0, 43.0, 28.0], mix(k.t1, [255.0; 3], h)) } else { (k.t1, k.t1) };
            self.pen.fill(r, bg, if i == 0 { h } else { h * 0.08 });
            let (cx, cy) = (r.cx(), r.cy());
            match i {
                0 => { self.pen.line(cx - 4.5, cy - 4.5, cx + 4.5, cy + 4.5, 1.0, fg, 1.0); self.pen.line(cx + 4.5, cy - 4.5, cx - 4.5, cy + 4.5, 1.0, fg, 1.0); }
                1 => self.pen.ring(rect(cx - 5.0, cy - 5.0, 10.0, 10.0), 1.5, 1.0, fg, 1.0),
                _ => self.pen.fill(rect(cx - 5.0, cy, 10.0, 1.0), fg, 1.0),
            }
            self.zone(r, id, Role::Button, name, act);
        }
        // The theme's own button.
        let name = super::look::theme(&self.snap.cfg.theme).name.clone();
        let f = face(12.0, 500);
        let w = self.pen.wide(&name, f) + 42.0;
        let r = rect(x - 10.0 - w, 6.0, w, 28.0);
        let id = uid("theme", 0);
        let (h, d) = self.feel(id);
        let on = self.pop.as_ref().is_some_and(|p| p.menu == Menu::Themes);
        self.pen.round(r, 6.0, k.t1, 0.07 * if on { 1.0 } else { h });
        self.pen.shift(0.0, d * 0.6);
        let c = rect(r.x + 11.0, r.cy() - 6.0, 12.0, 12.0);
        self.pen.round(c, 3.0, p.c, 1.0);
        self.pen.clip_round(c, 3.0);
        self.pen.path(&Path::new().m(c.right(), c.y).l(c.right(), c.bottom()).l(c.x, c.bottom()).z(), k.over, 1.0);
        self.pen.unclip();
        self.pen.label(&name, f, Align::Left, r.x + 31.0, r.cy(), 0.0, mix(k.t2, k.t1, h), 1.0);
        self.pen.unturn();
        self.zone(r, id, Role::Button, "Theme", Act::Pop(r, Menu::Themes)).on = None;
    }

    fn rail(&mut self, p: &Ink) {
        let k = self.look.clone();
        let m = self.mini.x;
        let r = rect(GAP, TOP, self.rail_w(), self.main().h);
        self.pen.round(r, 8.0, k.base, 1.0);
        self.shift(r.x, r.y);
        self.clip(rect(0.0, 0.0, r.w, r.h));
        let words = unit(1.0 - m * 2.2);
        let mut y = 8.0;
        // A short window: the rows move up a little so the covers still fit under them.
        let row = ((r.h - self.shelf_tall(m) - 113.0) / (Page::ALL.len() - 2) as f32).clamp(25.0, 34.0);
        let ids = ["core", "models", "overlay", "output", "filters", "files", "audio", "perf", "bench", "speed", "history", "advanced", "about"];
        for (i, page) in Page::ALL.into_iter().enumerate() {
            let big = i < 2;
            if i == 2 { self.pen.fill(rect(lerp(20.0, 16.0, m), y + 7.0, r.w - lerp(40.0, 32.0, m), 1.0), k.t1, 0.09); y += 15.0; }
            let h = if big { 44.0 } else { row };
            let b = rect(8.0, y, r.w - 16.0, h);
            y += h;
            let id = uid("nav", i);
            let (hot, down) = self.feel(id);
            let on = self.page == page;
            let ink = if on { k.t1 } else { mix(k.t2, k.t1, hot) };
            self.pen.round(b, 6.0, k.t1, 0.06 * hot);
            let mark = self.on_spring(uid("mark", i), on);
            self.pen.round(rect(b.x, b.cy() - 9.0 * mark, 3.0, 18.0 * mark), 1.5, p.cs, unit(mark * 3.0));
            let s = if big { 20.0 } else { 18.0 };
            let ix = lerp(b.x + if big { 11.0 } else { 12.0 }, b.cx() - s * 0.5, m);
            self.pen.around(ix + s * 0.5, b.cy(), 1.0 - down * 0.18, 1.0 - down * 0.18, 0.0);
            self.pen.icon(icon(ids[i]), ix, b.cy() - s * 0.5, s, 1.7, if on { p.cs } else { ink }, 1.0);
            self.pen.unturn();
            let f = if big { face(17.0, 650).track(-0.02) } else { face(14.0, 500) };
            self.pen.label(page.name(), f, Align::Left, b.x + if big { 44.0 } else { 43.0 }, b.cy(), 0.0, ink, words);
            let z = self.zone(b, id, Role::Tab, page.name(), Act::Go(page));
            z.on = Some(on);
            if m > 0.5 { z.tip = page.name().into(); }
        }
        if r.h - self.shelf_tall(m) >= y { self.shelf(p, r.w, r.h, m); }
        self.unclip();
        self.unshift();
    }

    /// What's downloaded, small, one press away.
    fn shelf_tall(&self, m: f32) -> f32 {
        let n = if m > 0.5 { 1 } else { self.shelves().0.len() };
        let lines = n.div_ceil(4) as f32;
        lines * 44.0 + (lines - 1.0) * 14.0 + lerp(54.0, 22.0, m)
    }
    fn shelf(&mut self, p: &Ink, w: f32, h: f32, m: f32) {
        let k = self.look.clone();
        let have = self.shelves().0;
        if have.is_empty() { return; }
        let wish = self.snap.wish();
        let shown: Vec<_> = if m > 0.5 { have.iter().copied().filter(|x| *x == wish).collect() } else { have };
        let top = h - self.shelf_tall(m);
        self.pen.fill(rect(0.0, top, w, 1.0), k.t1, 0.09);
        let hot = shown.iter().find(|x| self.hot == Some(uid("shelf", *x))).map(|x| self.snap.name(x));
        self.pen.label(hot.as_deref().unwrap_or("Downloaded"), face(12.0, 550), Align::Left, 16.0, top + 21.0, w - 32.0, k.t3, unit(1.0 - m * 2.2));
        for (i, id) in shown.into_iter().enumerate() {
            let zid = uid("shelf", id);
            let (hv, down) = self.feel(zid);
            let on = id == wish;
            let (x, y) = (lerp(16.0, 8.0, m) + (i % 4) as f32 * 52.0, top + lerp(38.0, 10.0, m) + (i / 4) as f32 * 58.0);
            let r = rect(x, y - if on { 0.0 } else { hv * 4.0 }, 44.0, 44.0).grow(-down * 2.0);
            if let Some(t) = self.thumb(id, 44.0, 1.0) { self.pen.pic(&t, r, 4.0, 1.0); }
            let bar = self.on_spring(uid("bar", id), on);
            self.pen.round(rect(x + 22.0 - 22.0 * bar, y + 48.0, 44.0 * bar, 2.0), 1.0, p.cs, unit(bar * 3.0));
            let main = self.main();
            let name = self.snap.name(id);
            let z = self.zone(rect(x, y, 44.0, 44.0), zid, Role::Radio, &name, if on { Act::Go(Page::Models) } else { Act::Use(id, (x - main.x + GAP, y + 22.0)) });
            z.on = Some(on);
        }
    }

    /// A cover, baked small. `ink`: how much of it is printed.
    pub fn thumb(&mut self, id: &'static str, side: f32, ink: f32) -> Option<Pic> { let p = *self.look.ink(id); self.thumb_in(id, &p, 0, side, ink) }
    pub fn thumb_in(&mut self, id: &'static str, p: &Ink, theme: u64, side: f32, ink: f32) -> Option<Pic> {
        let n = art::count(self.snap.langs(id));
        let key = (uid(id, (theme, (unit(ink) * 240.0) as u32)), (side * 4.0) as u32);
        let t = self.t;
        if let Some(x) = self.thumbs.get_mut(&key) { x.1 = t; return Some(x.0.clone()); }
        let b = self.pen.bake(side, |pen| {
            pen.fill(rect(0.0, 0.0, side, side), mix(p.blank, p.ground, unit(ink)), 1.0);
            art::draw(pen, id, n, p, side * 0.5, side * 0.5, side, &Life { t: 0.0, lv: &|_| 0.0, ink: unit(ink) });
            if side > 50.0 { pen.grain(rect(0.0, 0.0, side, side)); }
        })?;
        self.thumbs.insert(key, (b.clone(), t));
        Some(b)
    }

    // ── the panel ──

    fn main_panel(&mut self) {
        let k = self.look.clone();
        let m = self.main();
        self.pen.round(m, 8.0, k.base, 1.0);
        self.pen.clip_round(m, 8.0);
        self.shift(m.x, m.y);
        self.fence(rect(0.0, 0.0, m.w, m.h));
        // Lists first, the wall over them, words over the wall.
        for (i, s) in self.v.map(|s| s.x).into_iter().enumerate() {
            let o = unit(s * 1.6 - 0.6);
            if o <= 0.002 || i == 2 { continue; }
            self.pen.fade = o;
            let live = s > 0.6;
            if !live { self.fence(Rect::default()); }
            self.shift(0.0, if i == 1 { 0.0 } else { (1.0 - s) * if i == 0 { 90.0 } else { 40.0 } });
            match i { 0 => self.core_body(), 1 => self.models_body(), _ => self.page_body() }
            self.unshift();
            if !live { self.unfence(); }
        }
        self.pen.fade = 1.0;
        self.covers();
        // The hero isn't see-through for the mouse.
        let hh = self.hero_h();
        self.zone(rect(0.0, 0.0, m.w, hh), 1, Role::Quiet, "", Act::Nil);
        for (i, s) in self.v.map(|s| s.x).into_iter().enumerate() {
            let o = unit(s * 2.0 - 1.0);
            if o <= 0.002 { continue; }
            self.pen.fade = o;
            let live = s > 0.6;
            if !live { self.fence(Rect::default()); }
            self.shift((1.0 - s) * if i == 0 || (i == 1 && self.detail.is_some()) { -36.0 } else { 36.0 }, 0.0);
            match i { 0 => self.core_head(), 1 => self.models_head(), 2 => self.detail_page(), _ => self.page_head() }
            self.unshift();
            if !live { self.unfence(); }
        }
        self.pen.fade = 1.0;
        self.unfence();
        self.unshift();
        self.pen.unclip();
    }

    fn life(&self) -> f32 { if calm() { 0.0 } else { self.t as f32 } }

    /// One cover, wherever it is between the wall and its row.
    fn cover(&mut self, id: &'static str, at: Place, a: f32, disc: Option<(f32, f32, f32)>) {
        if a < 0.01 || at.r.w < 1.0 || at.r.h < 1.0 { return; }
        let p = *self.look.ink(id);
        let n = art::count(self.snap.langs(id));
        let (k, r) = (unit(at.k), at.r);
        let (pop, ink) = self.rows.get(id).map_or((1.0, 1.0), |x| (x.pop.x, x.ink));
        let fade = self.pen.fade;
        self.pen.fade = fade * a;
        if let Some((x, y, d)) = disc { self.pen.clip_disc(x, y, d); }
        self.pen.around(r.cx(), r.cy(), pop, pop, 0.0);
        if k > 0.99 { self.pen.clip(r); } else { self.pen.clip_round(r, lerp(5.0, 0.0, k)); }
        if k < 1.0 { self.pen.fade = fade * a * (1.0 - k); self.pen.fill(r, mix(p.blank, p.ground, ink), 1.0); self.pen.fade = fade * a; }
        let rose = art::form_of(id) == 3;
        let u = lerp(r.w, (r.h * 1.38).max(300.0), k);
        let (cx, cy) = (lerp(r.cx(), r.right() - u * 0.5, k), lerp(r.cy(), r.bottom() - u * 0.5 + if rose { u * 0.22 } else { 0.0 }, k));
        let t = self.life();
        art::draw(&mut self.pen, id, n, &p, cx, cy, u, &Life { t, lv: &|_| 0.0, ink });
        if k > 0.0 {
            // Under the words the colour closes in, so they read.
            let w = lerp(self.word_r(), self.head_r(), self.v[3].x);
            let x1 = w + 150.0;
            self.pen.grad(r, (r.x, 0.0), (x1, 0.0), &[(0.0, p.deep, k), (unit(w * 0.6 / x1), p.deep, 0.96 * k), (unit((w + 6.0) / x1), p.deep, 0.74 * k), (1.0, p.deep, 0.0)]);
        }
        if r.w > 90.0 { self.pen.grain(r); }
        self.pen.unclip();
        self.pen.unturn();
        if disc.is_some() { self.pen.unclip(); }
        self.pen.fade = fade;
    }

    fn covers(&mut self) {
        let m = self.main();
        let hh = self.hero_h();
        let (f, core) = (self.feat(), self.page != Page::Models);
        let big = m.w.hypot(m.h);
        self.pen.clip(rect(0.0, 0.0, m.w, hh));
        let mut top = None;
        for i in 0..self.wash.len() {
            let (id, from, p) = (self.wash[i].id, self.wash[i].from, self.wash[i].p.x.max(0.0));
            if i > 0 { self.pen.clip_disc(from.0, from.1, p * big); }
            let deep = self.look.ink(id).deep;
            self.pen.fill(rect(0.0, 0.0, m.w, hh), deep, 1.0);
            if core && id != f && !self.rows.get(id).is_some_and(|r| r.feat) { self.cover(id, Place { r: rect(0.0, 0.0, m.w, hh), k: 1.0 }, 1.0, None); }
            if i > 0 { self.pen.unclip(); }
            if id == f && i > 0 { top = Some((from.0, from.1, p * big)); }
        }
        self.pen.unclip();
        // Home-bound first, the one on the wall on top.
        let ids: Vec<_> = self.row_tops().0.iter().map(|r| r.0).collect();
        let vm = self.v[1].x;
        for id in ids {
            let Some((parked, a)) = self.rows.get(id).map(|r| (r.parked(), r.a.x)) else { continue };
            if id == f || parked { continue; }
            let at = self.place(id);
            self.cover(id, at, a * unit(vm * 1.6 + if self.page == Page::Models && self.detail.is_none() { 0.4 } else { -0.4 }), None);
        }
        let (at, a) = (self.place(f), self.rows.get(f).map_or(1.0, |r| r.a.x));
        self.cover(f, at, a, if core { top } else { None });
    }

    pub fn fs_core(&self) -> f32 { (self.main().w * 0.106).clamp(72.0, 104.0) }
    fn word_r(&mut self) -> f32 { let f = face(self.fs_core(), 800).track(-0.055); 32.0 + self.pen.wide("Standing by", f) }
    fn head_r(&mut self) -> f32 { let p = self.page; let a = self.pen.wide(p.name(), face(48.0, 800).track(-0.05)); let b = self.pen.wide(p.line(), face(14.0, 500)); 34.0 + a.max(b) }

    pub fn model_word(&self) -> (String, &'static str) {
        match &self.snap.status {
            _ if self.snap.active.is_none() => ("No model yet".into(), "No model yet"),
            ModelStatus::Loading { .. } => (format!("Loading {}", self.snap.name(self.snap.wish())), "Loading"),
            ModelStatus::Parked { .. } => ("Waiting for the race".into(), "Waiting"),
            ModelStatus::Failed { .. } => ("The model didn't load".into(), "Didn't load"),
            _ => ("Standing by".into(), "Standing by"),
        }
    }
    pub fn where_it_runs(&self) -> &'static str { match &self.snap.status { ModelStatus::Ready { device, .. } => dev_called(device), _ => dev_name(self.snap.cfg.device) } }

    fn page_head(&mut self) {
        let p = *self.look.ink(self.snap.wish());
        let page = if self.v[3].to > 0.5 { self.page } else { return };
        self.pen.text(page.name(), face(48.0, 800).track(-0.05).float(), 32.0, 18.0, 0.0, p.text, 1.0);
        self.pen.label(page.line(), face(14.0, 500), Align::Left, 34.0, 90.0, self.main().w - 68.0, p.dim, 1.0);
    }

    // ── the bar, and what it grows into ──

    pub fn wave_place(&self, e: f32) -> Rect {
        let (bw, bh) = (self.w, self.h - TOP);
        let right = if bw < 1080.0 { 330.0 } else { 366.0 };
        rect(lerp(GAP + 98.0, 40.0, e), lerp(bh - GAP - BAR + 37.0, bh * 0.52, e), lerp(bw - GAP * 2.0 - 98.0 - right, bw - 80.0, e), lerp(46.0, bh * 0.3, e))
    }

    fn deck(&mut self, p: &Ink) {
        let (bw, bh) = (self.w, self.h - TOP);
        let e = self.talk.ex.x.clamp(0.0, 1.02);
        self.shift(0.0, TOP);
        let y = lerp(bh - GAP - BAR, 0.0, e);
        let b = rect(GAP, y, bw - GAP * 2.0, bh - GAP - y);
        self.pen.round(b, 8.0, p.deep, 1.0);
        if e > 0.02 { self.zone(b, 2, Role::Quiet, "", if e > 0.5 { Act::Unfold } else { Act::Nil }); }
        self.pen.clip_round(b, 8.0);
        let r = self.wave_place(e);
        let id = self.snap.wish();
        if e > 0.01 {
            // The cover, risen behind the wave, moving with your voice.
            let u = bh * if bw < 1080.0 { 0.72 } else { 0.8 };
            let cy = r.cy() - u * 0.5 + if art::form_of(id) == 3 { u * 0.42 } else { 0.0 } + (1.0 - e) * 60.0;
            let (t, n) = (self.life(), art::count(self.snap.langs(id)));
            let hist = self.talk.hist;
            let still = calm();
            self.pen.fade = unit(e * 1.4 - 0.2);
            art::draw(&mut self.pen, id, n, p, bw - GAP - u * 0.5, cy, u, &Life { t, lv: &|k| if still { 0.0 } else { hist[((k * 40.0) as usize).min(63)] }, ink: 1.0 });
            let tl = unit(1.0 - self.talk.word.x) * unit(e * 2.0 - 1.0);
            self.pen.grad(rect(0.0, y, bw, bh), (bw - u * 1.15, 0.0), (bw - u * lerp(0.55, 0.12, tl), 0.0), &[(0.0, p.deep, 1.0), (0.5, p.deep, lerp(0.5, 0.86, tl)), (1.0, p.deep, 0.0)]);
            self.pen.grad(rect(0.0, y, bw, bh), (0.0, r.cy() - r.h * 0.72), (0.0, r.cy() - r.h * 0.1), &[(0.0, p.deep, 0.0), (1.0, p.deep, 1.0)]);
            if e > 0.4 { self.pen.grain(rect(b.x, y, b.w, r.cy() - y)); }
            self.pen.fade = 1.0;
        }
        self.voice(p, r, e);
        self.now_words(p, e, bw, bh);
        self.bar_bits(p, e, bw, bh);
        self.pen.unclip();
        self.unshift();
    }

    fn voice(&mut self, p: &Ink, r: Rect, e: f32) {
        let (rec, now) = (self.mode == Mode::Recording, self.t);
        let hot: [(Rgb, f32); 3] = [(mix(p.deep, p.c, 0.46), 1.0), (p.c, 1.0), (p.pale, 1.0)];
        let cold: [(Rgb, f32); 3] = [(mix(p.deep, p.text, 0.12), 1.0), (mix(p.deep, p.text, 0.2), 1.0), (mix(p.deep, p.text, 0.32), 1.0)];
        self.pen.fill(rect(r.x, r.cy() - 0.5, r.w, 1.0), p.text, 0.16);
        let k = &self.talk;
        let pa = k.prev_a.x;
        if pa > 0.01 { wave::draw(&self.pen, &k.prev, r, 0.0, k.prev.len().max(1) as f32 - 1.0, &cold, |_, _| pa); }
        let live = rec || self.mode == Mode::Transcribing;
        let env = if live { &k.env } else { &k.last };
        let (mut a, mut b) = (k.a.x, k.b.x);
        let still = calm();
        let since = ((now - k.land) * 1000.0) as f32;
        let head = k.head;
        if rec { b = head; a = head - 5.2 * wave::HZ; }
        let t = now as f32;
        let amp = |u: f32, s: f32| -> f32 {
            if rec { if still { return 1.0; } let g = ((head - s) / wave::HZ).max(0.0); return 1.0 - (-g * 13.0).exp() * (g * 26.0).cos(); }
            if since < 1500.0 && !k.dips.is_empty() {
                // Where a word left, the wave sags and comes back.
                return k.dips.iter().fold(1.0, |g, d| { let q = (u - d.0).abs() / d.1.max(0.001); let s = (since - d.2) / 1000.0; if q < 1.0 && s > 0.0 { g * (1.0 - 0.9 * (1.0 - q * q) * (-s * 3.2).exp() * (s * 30.0).min(1.0)) } else { g } });
            }
            if still || !self.awake { return 1.0; }
            0.94 + 0.11 * (u * 7.0 - t * 1.25).sin() * (u * 2.3 + t * 0.4).sin()
        };
        let loading = matches!(self.snap.status, ModelStatus::Loading { .. });
        let cut = if self.mode == Mode::Transcribing { k.scan } else if loading { let s = (now - k.load0) as f32; 1.0 - (-s / 1.4).exp() } else { 1.0 };
        if cut < 0.999 {
            wave::draw(&self.pen, env, r, a, b, &cold, amp);
            self.pen.clip(rect(r.x, r.y - 40.0, r.w * cut, r.h + 80.0));
            wave::draw(&self.pen, env, r, a, b, &hot, amp);
            self.pen.unclip();
            self.pen.fill(rect(r.x + r.w * cut - 1.0, r.y, 2.0, r.h), p.text, 1.0);
        } else { wave::draw(&self.pen, env, r, a, b, &hot, amp); }
        if rec {
            // The mouth of the wave.
            let h = r.h * (0.1 + unit(self.talk.lv) * 0.46);
            self.pen.round(rect(r.right() - 1.5, r.cy() - h, 4.0, h * 2.0), 2.0, p.text, 1.0);
        }
        let bh = self.h - TOP;
        if (e > 0.02 || self.talk.lv > 0.01) && !still {
            // The ring round the mic is the last half second, wrapped.
            let (mx, my) = (GAP + 48.0, bh - GAP - BAR + 46.0);
            let path = (0..=96).fold(Path::new(), |path, i| {
                let q = i as f32 / 96.0;
                let v = self.talk.hist[((((q * 2.0) % 2.0 - 1.0).abs() * 46.0) as usize).min(63)];
                let (s, c) = (q * TAU - PI * 0.5).sin_cos();
                path.l(mx + c * (32.0 + v * 13.0), my + s * (32.0 + v * 13.0))
            });
            self.pen.path(&path.z(), p.c, 0.4 * e.max(unit(self.talk.lv * 2.0)));
        }
    }

    fn now_words(&mut self, p: &Ink, e: f32, bw: f32, bh: f32) {
        if e <= 0.02 { return; }
        let o = unit(e * 2.2 - 1.2);
        let w = self.talk.word;
        let title = self.talk.title;
        let fs = (bw * 0.114).clamp(88.0, 136.0);
        self.pen.text(title, face(fs, 800).track(-0.06).float(), 36.0, 14.0 + (1.0 - e) * bh * 0.5 - if w.to > 0.5 { 0.0 } else { (1.0 - w.x) * 60.0 }, 0.0, p.text, unit(w.x * 1.5 - 0.3) * o);
        if self.talk.said.is_empty() { return; }
        self.lay_words(self.wave_place(1.0), bw);
        let (dy, size, land) = ((1.0 - e) * bh * 0.62, self.talk.size, self.talk.land);
        let words = std::mem::take(&mut self.talk.words);
        for w in &words {
            let s = ((self.t - land) * 1000.0) as f32 - w.at;
            if s < 0.0 && !calm() { continue; }
            let (g, sx, sy) = climb(if calm() { 1.0 } else { s / 430.0 });
            self.pen.shift(w.from.0 * g.0, w.from.1 * g.1 + dy);
            self.pen.around(w.r.cx(), w.r.cy(), sx, sy, 0.0);
            self.pen.text(&w.s, WORDS(size).float(), w.r.x, w.r.y, 0.0, p.text, o);
            self.pen.unturn();
            self.pen.unturn();
        }
        self.talk.words = words;
    }

    /// The bar's own furniture: the mic, the line of text, the time, the model.
    fn bar_bits(&mut self, p: &Ink, e: f32, bw: f32, bh: f32) {
        let top = bh - GAP - BAR;
        let rec = self.mode == Mode::Recording;
        let id = uid("mic", 0);
        let (h, _) = self.feel(id);
        let s = self.talk.mic.x + if rec && !calm() { self.talk.lv * 0.09 } else { 0.0 };
        let (mx, my) = (GAP + 48.0, top + 46.0);
        self.pen.disc(mx, my, 30.0 * s, mix(p.c, p.text, 0.12 * h), 1.0);
        self.pen.around(mx, my, s, s, 0.0);
        self.pen.icon(icon("mic"), mx - 13.0, my - 13.0, 26.0, 1.9, p.on, 1.0);
        self.pen.unturn();
        let hold = self.snap.cfg.hotkey_mode == crate::config::HotkeyMode::Hold;
        let z = self.zone(rect(mx - 30.0, my - 30.0, 60.0, 60.0), id, Role::Button, if rec { "Listening" } else if hold { "Hold to talk" } else { "Talk" }, Act::Talk);
        z.on = Some(rec);
        if !rec && e < 0.01 { z.tip = if hold { "Hold and talk to try it here".into() } else { "Press and talk to try it here".into() }; }

        // Small: what it's doing, and the last thing you said.
        let o = unit(1.0 - e * 8.0);
        if o > 0.0 {
            let right = if bw < 1080.0 { 330.0 } else { 366.0 };
            let (x, cy, wide) = (GAP + 98.0, top + 23.0, bw - GAP * 2.0 - 98.0 - right);
            let state = match self.mode { Mode::Recording => "Listening".into(), Mode::Transcribing => "Transcribing".into(), Mode::Injecting => "Typing".into(), Mode::Idle => self.model_word().0 };
            let w = self.pen.label(&state, face(14.0, 700), Align::Left, x, cy, 0.0, p.ci, o);
            let text = match &self.snap.status {
                ModelStatus::Failed { error, .. } => super::snap::gist(error).to_owned(),
                ModelStatus::Loading { .. } => format!("on {}", dev_name(self.snap.cfg.device)),
                _ if self.snap.active.is_none() => "Get one on Models. Everything runs on this machine.".into(),
                _ if !self.talk.text.is_empty() => self.talk.text.replace('\n', " "),
                _ if self.talk.ms.is_some() && !self.snap.cfg.history => "History is off, so your words aren't kept".into(),
                _ => String::new(),
            };
            self.pen.label(&text, face(14.0, 500), Align::Left, x + w + 9.0, cy, (wide - w - 9.0).max(40.0), p.text, o);
        }
        // Big: how long you've been talking, and what to do next.
        let o = unit(e * 2.5 - 1.5);
        if o > 0.0 {
            let secs = if rec { (self.t - self.talk.t0) as f32 } else { self.talk.env.len() as f32 / wave::HZ };
            let w = self.pen.label(&format!("{secs:.1}"), face(40.0, 700).track(-0.04).tnum(), Align::Left, GAP + 100.0, top + 46.0, 0.0, p.text, o);
            let foot = self.talk.foot.clone();
            self.pen.label(&foot, face(15.0, 500), Align::Left, GAP + 100.0 + w.max(78.0) + 16.0, top + 52.0, 0.0, p.dim, o);
        }
        // The odometer.
        let lx = bw - GAP - if bw < 1080.0 { 218.0 } else { 248.0 };
        let digits: Vec<f32> = self.talk.digits.iter().map(|d| d.x).collect();
        if self.talk.ms.is_some() {
            let f = face(38.0, 700).track(-0.04).tnum().float();
            let dw = self.pen.wide("0", f) - 1.2;
            self.pen.clip(rect(lx - 140.0, top + 17.0, 140.0, 38.0));
            let listen = std::mem::take(&mut self.pen.listen); // its button says the number; wheels are for eyes
            for (i, d) in digits.iter().rev().enumerate() {
                let n = d.floor();
                for q in [n, n + 1.0] { self.pen.label(&format!("{}", (q as i32).rem_euclid(10)), f, Align::Right, lx - i as f32 * dw, top + 36.0 + (q - d) * 38.0, 0.0, p.text, 1.0); }
            }
            self.pen.unclip();
            self.pen.listen = listen;
            self.pen.label("ms to text", face(12.0, 500), Align::Right, lx, top + 64.0, 0.0, p.dim, 1.0);
            let ms = self.talk.ms.unwrap_or(0);
            self.zone(rect(lx - 100.0, top + 14.0, 104.0, 60.0), uid("lat", 0), Role::Button, &format!("{ms} milliseconds from letting go to text"), Act::Go(Page::Perf)).tip = "From letting go of the key to the text being there".into();
        }
        // Who's listening.
        let id = uid("nowm", 0);
        let (h, d) = self.feel(id);
        let w = if bw < 1080.0 { 190.0 } else { 212.0 };
        let r = rect(bw - GAP - 14.0 - w, top + 14.0, w, 64.0);
        self.pen.round(r, 6.0, p.text, 0.09 * h);
        let wish = self.snap.wish();
        let ink = self.rows.get(wish).map_or(1.0, |r| r.ink);
        if let Some(t) = self.thumb(wish, 56.0, ink) { self.pen.pic(&t, rect(r.x + 4.0, r.y + 4.0, 56.0, 56.0).grow(-d * 2.5), 4.0, 1.0); }
        let name = self.snap.name(wish);
        let f = face(14.0, 650).track(-0.01).wrap(2, 1.25);
        let (_, nh) = self.pen.size(&name, f, w - 76.0);
        let y0 = r.cy() - (nh + 16.0) * 0.5;
        self.pen.text(&name, f, r.x + 72.0, y0, w - 76.0, p.text, 1.0);
        let sub = if self.snap.active.is_some() { format!("{}, {}", self.where_it_runs(), self.snap.langs(wish)) } else { "Not downloaded".into() };
        self.pen.label(&sub, face(12.0, 500), Align::Left, r.x + 72.0, y0 + nh + 9.0, w - 76.0, p.dim, 1.0);
        self.zone(r, id, Role::Button, &format!("{name}, open Models"), Act::Go(Page::Models));
    }

    /// Size on disk and all that, in one line.
    pub fn about_model(&self, id: &str) -> String {
        let load = match &self.snap.status { ModelStatus::Ready { load_ms, device, .. } if self.snap.active == Some(super::app::known(id)) => format!(", loaded on {} in {}", dev_called(device), super::snap::millis(*load_ms as f64)), _ => String::new() };
        self.snap.model(id).map_or_else(|| self.snap.cfg.model_dir.display().to_string(), |m| format!("{}, {}{load}", m.spec.langs, bytes(m.size)))
    }
}
