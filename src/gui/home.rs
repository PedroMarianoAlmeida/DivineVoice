// SPDX-License-Identifier: GPL-2.0-or-later
// home.rs: Core, Models, and a model's own page. The two pages with the big cover:
// the list slides up under it, the cover shrinks to a strip, the words shrink with it.

use serde_json::json;

use super::app::{ago, uid, Act, App, Page, Role, Slot};
use super::art;
use super::bits::{icon, lang_name, Kind, Menu};
use super::draw::{face, rect, Align, Rect};
use super::snap::{bytes, dev_name, gist, CUSTOM};
use super::spring::{calm, lerp, unit};
use super::stage::COMPACT;
use super::tint::{mix, Rgb};
use super::wave;
use crate::config::HotkeyMode;
use crate::dsp::{unpack, Band};
use crate::models::Engine;
use crate::state::ModelStatus;

/// One line of the Core list: something you said, or, with history off, that you said something.
struct Said { id: u64, copy: Option<u64>, text: String, wave: Vec<Band>, audio_ms: f64, ms: Option<f64> }

impl App {
    /// How far into `r` the mouse is, 0..1. None: it isn't, or something's in front.
    pub fn over_x(&self, r: Rect) -> Option<f32> {
        if self.pop.is_some() || self.drag.is_some() { return None; }
        let w = r.shift(self.off.0, self.off.1);
        let (x, y) = self.mouse;
        (w.has(x, y) && self.fenced().has(x, y)).then(|| ((x - w.x) / w.w).clamp(0.0, 1.0))
    }
    pub fn pad(&self) -> f32 { if self.w < 1080.0 { 24.0 } else { 32.0 } }

    // ── core ──

    fn said(&self) -> Vec<Said> {
        let s = &self.snap;
        if s.cfg.history {
            // History has the words, perf has the clock. Same clip, two diaries.
            return s.history.iter().take(60).map(|h| Said {
                id: h.id, copy: Some(h.id), text: h.text.replace('\n', " "), wave: unpack(&h.wave), audio_ms: h.audio_ms as f64,
                ms: s.perf.iter().find(|p| (p.audio_ms - h.audio_ms as f64).abs() < 1.5 && h.id.abs_diff(p.id) < 120_000).map(|p| p.total_ms),
            }).collect();
        }
        s.perf.iter().filter(|p| p.words > 0).take(30).map(|p| Said {
            id: p.id, copy: None, text: super::snap::count(p.words as usize, "word"), wave: self.talk.waves.get(&p.id).map(|w| w.to_vec()).unwrap_or_default(), audio_ms: p.audio_ms, ms: Some(p.total_ms),
        }).collect()
    }

    pub fn core_body(&mut self) {
        let k = self.look.clone();
        let m = self.main();
        let (hc, hh, pad) = (self.hc(), self.hero_h(), self.pad());
        let view = rect(0.0, hh, m.w, (m.h - hh).max(0.0));
        let y = self.scroll_in("core", view, self.tall[0] + hc - hh);
        self.regions.push(("core", m));
        self.shift(0.0, hc - y);
        let bottom = self.strip(pad, m.w - pad * 2.0);
        self.rule(pad, bottom, m.w - pad * 2.0);

        let mut y0 = bottom + 18.0;
        self.head("Dictations", pad, y0 + 11.0);
        if !self.snap.cfg.history {
            let w = self.pen.wide("Keep what I say", face(14.0, 550)) + 46.0;
            self.switch(m.w - pad - w, y0 + 11.0, false, "Keep what I say", Act::Set("history", json!(true)));
        }
        y0 += 30.0;
        let all = self.said();
        if all.is_empty() {
            let keys = self.snap.cfg.hotkey.to_string().replace('+', " + ");
            let t = if self.snap.active.is_none() { "Get a model first, then talk. The words go wherever your cursor is.".to_owned() } else { format!("Nothing yet. {} {keys} in any window and say something.", if self.hold() { "Hold" } else { "Press" }) };
            self.pen.text(&t, face(15.0, 450).wrap(0, 1.45), pad, y0 + 8.0, m.w - pad * 2.0, k.t2, 1.0);
            y0 += 60.0;
        }
        let top = self.off.1;
        let (lo, hi) = (hh + self.main().y - top, self.main().bottom() - top);
        let slide = self.fresh_row.x;
        for (i, s) in all.iter().enumerate() { y0 += self.track(i, s, pad, y0 + slide, m.w - pad * 2.0, (lo, hi)); }
        self.unshift();
        self.scroll_out("core");
        self.grown(0, y0 + 24.0);
    }
    /// How tall page `i` came out. If that's news, paint again: the scrollbar was guessing.
    pub fn grown(&mut self, i: usize, h: f32) { if (self.tall[i] - h).abs() > 0.5 { self.tall[i] = h; self.dirty = true; } }
    fn hold(&self) -> bool { self.snap.cfg.hotkey_mode == HotkeyMode::Hold }

    /// Shortcut, device, model, language. Wraps to two rows when it has to.
    fn strip(&mut self, x: f32, w: f32) -> f32 {
        let k = self.look.clone();
        let s = self.snap.clone();
        let gap = if w < 800.0 { 22.0 } else { 36.0 };
        let small = face(12.0, 450);
        let hold = self.hold();
        let y = 18.0;
        let mut cx = x;
        self.over("Shortcut", cx, y - 1.0);
        let sw = self.seg(cx, y + 22.0, "hold", &[("Hold", hold, None, Act::Set("hotkey_mode", json!("hold"))), ("Toggle", !hold, None, Act::Set("hotkey_mode", json!("toggle")))]);
        self.button(cx + sw + 4.0, y + 39.0, false, if self.learning { "Cancel" } else { "Change keys" }, Kind::Quiet, false, Act::Learn);
        let bw = self.pen.wide("Change keys", face(14.0, 650)) + 20.0; // the rest stays put while you pick a key
        let (why, c) = match &self.learn_err { Some(e) => (e.clone(), k.err), None => (if hold { "Let go to send." } else { "Press to start, press to send." }.to_owned(), k.t3) };
        self.pen.label(&why, small, Align::Left, cx, y + 71.0, sw + bw + gap, c, 1.0);
        cx += sw + bw + gap;

        self.over("Device", cx, y - 1.0);
        let engine = s.engine();
        let devs: Vec<_> = s.all_devices().into_iter().map(|d| (dev_name(d), d == s.cfg.device, s.misfit(d, engine), Act::Set("device", json!(d)))).collect();
        let dw = self.seg(cx, y + 22.0, "device", &devs);
        // Where it really runs, if that isn't where you asked. Else why the grey one is grey.
        let (why, c) = match &s.status {
            ModelStatus::Ready { note: Some(n), .. } => (gist(n).to_owned(), k.warn),
            _ => (devs.iter().find_map(|d| d.2.as_ref().map(|why| format!("{}: {}", d.0, gist(why)))).unwrap_or_else(|| if s.devices.is_none() { "Looking for GPUs".into() } else { "Same words either way. Only the speed differs.".into() }), k.t3),
        };
        self.pen.label(&why, small, Align::Left, cx, y + 71.0, (x + w - cx).min(dw + gap - 6.0), c, 1.0);
        cx += dw + gap;

        // Third column: beside, or under if there's no room.
        let need = 300.0;
        let (px, py, bottom) = if x + w - cx >= need { (cx, y, y + 92.0) } else { (x, y + 92.0, y + 92.0 + 70.0) };
        self.over("Model and language", px, py - 1.0);
        let wish = s.wish();
        let picky = matches!(engine, Some(Engine::Nemotron | Engine::Cohere));
        let lw = self.pen.wide(&lang_name(&s.cfg.language), face(14.0, 550)) + 44.0;
        let pw = self.pick(px, py + 22.0, (x + w - px - lw - 8.0).min(300.0), "Model", &s.name(wish), Some(wish), Menu::Models);
        self.pick(px + pw + 8.0, py + 22.0, 160.0, "Language", &lang_name(&s.cfg.language), None, Menu::Langs);
        if !picky && s.active.is_some() && s.cfg.language != "auto" { self.pen.label("This model works out the language itself.", small, Align::Left, px, py + 71.0, x + w - px, k.t3, 1.0); }
        bottom + 6.0
    }

    /// One dictation. Returns how tall it is; paints only if any of it shows.
    fn track(&mut self, i: usize, s: &Said, x: f32, y: f32, w: f32, (lo, hi): (f32, f32)) -> f32 {
        let k = self.look.clone();
        let p = self.ap();
        let slim = self.w < 1080.0;
        let ww = if slim { 130.0 } else { 190.0 };
        let right = x + w;
        let (cb, ms, dur) = (right - 30.0, right - 46.0, right - 120.0);
        let wx = if slim { ms - 72.0 - ww } else { dur - 62.0 - ww };
        let (tx, first) = (x + 58.0, i == 0);
        let f = if first { face(17.0, 550).track(-0.012).wrap(3, 1.38) } else { face(15.0, 450).wrap(2, 1.38) };
        let tw = wx - 16.0 - tx;
        let (_, th) = self.pen.size(&s.text, f, tw);
        let h = (th + 16.0).max(60.0);
        if y + h < lo || y > hi { return h; }
        let row = rect(x - 12.0, y, w + 24.0, h);
        let cy = row.cy();
        let hot = self.over_x(row).is_some();
        let hv = self.on_spring(uid("track", s.id), hot);
        self.pen.round(row, 6.0, k.t1, 0.06 * unit(hv));
        self.pen.label(&ago(s.id), face(13.0, 450).tnum(), Align::Left, x, cy, 54.0, k.t3, 1.0);

        // Run the mouse along the sound: the words it was light up.
        let wr = rect(wx, cy - 20.0, ww, 40.0);
        let scrub = if s.wave.is_empty() || s.copy.is_none() { None } else { self.over_x(wr) };
        let age = (self.t - self.talk.land) as f32;
        let base = if first && age < 3.2 && !calm() { mix(p.cs, k.t1, unit((age - 1.4) / 1.8)) } else if first || hot { k.t1 } else { k.t2 };
        let ty = cy - th * 0.5;
        self.pen.text(&s.text, f, tx, ty, tw, if scrub.is_some() { k.t3 } else { base }, 1.0);
        if let Some(q) = scrub {
            let n = s.text.chars().count() as f32 * q;
            let (mut c, mut u) = (0.0, 0_u32);
            for word in s.text.split(' ') {
                let (len, us) = (word.chars().count() as f32 + 1.0, word.encode_utf16().count() as u32);
                if c + len > n { let b = self.pen.letters(&s.text, f, tw, u, u + us).shift(tx, ty); self.pen.clip(b.grow(0.5)); self.pen.text(&s.text, f, tx, ty, tw, k.t1, 1.0); self.pen.unclip(); break; }
                c += len;
                u += us + 1;
            }
        }
        let ink: [(Rgb, f32); 3] = if hot || first { [(p.c, 0.42), (p.c, 1.0), (if k.light { p.pale } else { mix(p.pale, k.t1, 0.0) }, 1.0)] } else { [(k.t1, 0.2), (k.t1, 0.32), (k.t1, 0.45)] };
        if s.wave.len() > 1 { wave::draw(&self.pen, &s.wave, wr, 0.0, s.wave.len() as f32 - 1.0, &ink, |_, _| 1.0); } else { wave::flat(&self.pen, wr, k.t1, 0.16); }
        if let Some(q) = scrub { self.pen.fill(rect(wr.x + q * wr.w - 0.75, wr.y, 1.5, wr.h), k.t1, 1.0); }
        if !slim { self.pen.label(&format!("{:.1} s", s.audio_ms / 1000.0), face(13.0, 450).tnum(), Align::Right, dur, cy, 0.0, k.t3, 1.0); }
        if let Some(v) = s.ms {
            let uw = self.pen.label("ms", face(12.0, 450), Align::Right, ms, cy + 0.5, 0.0, k.t3, 1.0);
            self.pen.label(&format!("{v:.0}"), face(14.0, 600).tnum(), Align::Right, ms - uw - 4.0, cy, 0.0, k.t1, 1.0);
        }
        if let Some(id) = s.copy {
            let done = self.talk.copied.is_some_and(|c| c.0 == id && c.1 > self.t);
            self.icon_button_in(cb, cy, if done { "check" } else { "copy" }, if done { "Copied" } else { "Copy" }, if done { k.ok } else { k.t3 }, Act::Row(id));
        }
        h
    }

    pub fn core_head(&mut self) {
        let p = *self.look.ink(self.snap.wish());
        let k = self.look.clone();
        let hc = self.hc();
        let c = unit(self.scrolls.get("core").map_or(0.0, |s| s.at.x) / (hc - COMPACT));
        let o = unit(1.0 - c * 2.6);
        let s = self.snap.clone();
        // Who's listening, where, in what.
        let name = s.name(s.wish());
        let w = self.pen.label(&name, face(14.0, 650), Align::Left, 34.0, 35.0, 0.0, p.text, o);
        let rest = if s.active.is_some() { format!("on {}, {}", self.where_it_runs(), if s.cfg.language == "auto" { "auto-detect".into() } else { lang_name(&s.cfg.language) }) } else { "is the one to get first".into() };
        self.pen.label(&rest, face(14.0, 550), Align::Left, 34.0 + w + 5.0, 35.0, 0.0, p.dim, o);

        // The word, shrinking into the strip as the list comes up.
        let fs = self.fs_core();
        let word = self.model_word().1;
        let y = lerp(hc - 60.0 - 22.0 - fs * 0.92, 23.0, c);
        let sc = lerp(1.0, 40.0 / fs, c);
        self.mega(word, fs, 32.0, y, sc, p.text, 1.0);

        // How to start.
        if o > 0.0 {
            let cy = hc - 45.0 - c * 60.0;
            let f = face(16.0, 500);
            if self.snap.active.is_none() { self.button_in(34.0, cy, false, "Pick a model", Kind::Solid, true, p.c, p.on, Act::Go(Page::Models)); return; }
            if self.learning {
                self.pen.label("Press your new shortcut. Esc keeps the old one.", face(16.0, 650), Align::Left, 34.0, cy, 0.0, p.ci, o);
                return;
            }
            let mut x = 34.0;
            x += self.pen.label(if self.hold() { "Hold" } else { "Press" }, f, Align::Left, x, cy, 0.0, p.dim, o) + 9.0;
            let keys = s.cfg.hotkey.to_string();
            let id = uid("keys", 0);
            let (hot, dn) = self.feel(id);
            let talking = if self.mode == crate::state::Mode::Recording { 1.0 } else { dn.max(0.0) };
            let x0 = x;
            for key in keys.split('+').map(str::trim) {
                let kw = self.pen.wide(key, face(14.0, 600)) + 24.0;
                let r = rect(x, cy - 17.0 + 3.0 * talking, kw, 34.0);
                self.pen.round(rect(x, cy - 14.0, kw, 34.0), 6.0, mix(p.deep, [0.0; 3], if k.light { 0.25 } else { 0.45 }), o);
                self.pen.round(r, 6.0, mix(mix(p.deep, p.text, 0.16 + 0.08 * hot), p.c, unit(talking)), o);
                self.pen.label(key, face(14.0, 600), Align::Mid, r.cx(), r.cy(), 0.0, mix(p.text, p.on, unit(talking)), o);
                x += kw + 4.0;
            }
            if c < 0.4 { self.zone(rect(x0, cy - 17.0, x - x0 - 4.0, 37.0), id, Role::Button, "Change the shortcut", Act::Learn).tip = "Change the shortcut".into(); }
            self.pen.label(if self.hold() { "and talk. Let go to send." } else { "and talk. Press again to send." }, f, Align::Left, x + 5.0, cy, 0.0, p.dim, o);
        }
    }

    /// A big word placed like CSS would: `y` is the top of a .92 line.
    pub fn mega(&mut self, s: &str, fs: f32, x: f32, y: f32, sc: f32, c: Rgb, a: f32) {
        self.pen.around(x, y, sc, sc, 0.0);
        self.pen.text(s, face(fs, 800).track(-0.055).float(), x, y - fs * 0.19, 0.0, c, a);
        self.pen.unturn();
    }
    fn fit(&mut self, s: &str, max: f32, room: f32) -> f32 { let w = self.pen.wide(s, face(100.0, 800).track(-0.055)); (room / w.max(1.0) * 100.0).min(max).floor().max(20.0) }

    // ── models ──

    /// Left edges of the columns: name, languages, size, accuracy, speed; and where the buttons end.
    fn columns(&self) -> [f32; 6] {
        let slim = self.w < 1080.0;
        let (g, l, z, p, a) = if slim { (12.0, 72.0, 62.0, 56.0, 136.0) } else { (16.0, 80.0, 66.0, 62.0, 156.0) };
        let right = self.main().w - 32.0;
        let sp = right - a - g - p;
        let ac = sp - g - p;
        let si = ac - g - z;
        let la = si - g - l;
        [32.0 + 56.0 + g, la, si, ac, sp, right]
    }

    pub fn models_body(&mut self) {
        let k = self.look.clone();
        let m = self.main();
        let (hm, hh) = (self.hm(), self.hero_h());
        let view = rect(0.0, hh, m.w, (m.h - hh).max(0.0));
        let y = self.scroll_in("models", view, self.tall[1] + hm - hh);
        self.regions.push(("models", m));
        self.shift(0.0, hm - y);
        let (have, _) = self.shelves();
        let (tops, second) = self.row_tops();
        let cols = self.columns();
        let hy = if have.is_empty() { second + 11.0 } else { 31.0 };
        for (x, s) in cols[1..5].iter().zip(["Languages", "Size", "Accuracy", "Speed"]) { self.put(s, face(12.0, 550), *x, hy, k.t3); }
        if !have.is_empty() { self.head("Downloaded", 32.0, 31.0); }
        if have.len() < tops.len() { let sy = second + self.second_y(second); self.head("Available", 32.0, sy + 11.0); }
        let mut last = 0.0_f32;
        for (i, (id, to)) in tops.iter().enumerate() {
            let y = self.rows.get(id).map_or(*to, |r| r.y.x);
            self.model_row(id, rect(20.0, y + self.row_shift(i as f32), m.w - 40.0, 72.0), &cols);
            last = last.max(to + 72.0);
        }
        // Your own export, by path.
        let y0 = last + 22.0;
        self.head("Your own", 32.0, y0 + 11.0);
        let bw = self.pen.wide("Open folder", face(14.0, 650)) + 32.0;
        let uw = self.pen.wide("Use", face(14.0, 650)) + 32.0;
        let fw = m.w - 64.0 - bw - uw - 16.0;
        self.field(rect(32.0, y0 + 32.0, fw, 36.0), Slot::ModelDir, "Folder with an ONNX export", "C:\\models\\my-parakeet");
        let typed: String = self.edit.as_ref().filter(|e| e.slot == Slot::ModelDir).map(|e| e.text.iter().collect()).unwrap_or_default();
        self.button(32.0 + fw + 8.0, y0 + 50.0, false, "Use", Kind::Ghost, false, if typed.trim().is_empty() { Act::Say("Type a folder first") } else { Act::Send(json!({ "cmd": "model_dir", "path": typed })) });
        self.button(32.0 + fw + 16.0 + uw, y0 + 50.0, false, "Open folder", Kind::Quiet, false, App::open("models"));
        let nh = self.small("A folder with an encoder, a decoder and a vocabulary from any Parakeet, Nemotron or Cohere export. Its cover is a hand.", 32.0, y0 + 78.0, m.w - 64.0);
        self.unshift();
        self.scroll_out("models");
        self.grown(1, y0 + 78.0 + nh + 28.0);
    }
    /// The second title rides with the first row under it.
    fn second_y(&self, second: f32) -> f32 {
        let get = self.shelves().1;
        let Some(id) = get.first() else { return 0.0 };
        self.rows.get(id).map_or(0.0, |r| r.y.x - (second + 30.0))
    }

    /// Five little bars and the number.
    fn pips(&mut self, x: f32, cy: f32, n: u8, c: Rgb) {
        let t1 = self.look.t1;
        for i in 0..5 { let on = i < n; self.pen.round(rect(x + f32::from(i) * 7.0, cy - 8.0, 4.0, 16.0), 2.0, if on { c } else { t1 }, if on { 1.0 } else { 0.15 }); }
        self.pen.label(&n.to_string(), face(14.0, 600).tnum(), Align::Left, x + 40.0, cy, 0.0, t1, 1.0);
    }

    fn model_row(&mut self, id: &'static str, r: Rect, cols: &[f32; 6]) {
        let s = self.snap.clone();
        let k = self.look.clone();
        let p = *k.ink(id);
        let on = s.active == Some(id);
        let zid = uid("model", id);
        let (hot, _) = self.feel(zid);
        self.pen.round(r, 6.0, k.t1, 0.06 * hot);
        if self.sure.as_ref().is_some_and(|x| x.0 == format!("del {id}")) { self.pen.round(r, 6.0, k.err, 0.12); }
        let name = s.name(id);
        if s.model(id).is_some() { self.zone(r, zid, Role::Button, &format!("{name}, details"), Act::Detail(id)); }
        let cv = rect(32.0, r.y + 8.0, 56.0, 56.0);
        self.pen.round(cv, 4.0, k.t1, 0.05);
        let (parked, ink) = self.rows.get(id).map_or((true, 1.0), |x| (x.parked(), x.ink));
        let up = self.rows.get(id).is_some_and(|x| x.feat);
        if (parked || (up && !on)) && self.v[2].x < 0.99 {
            let g = 56.0 * (1.0 + 0.05 * hot);
            if let Some(t) = self.thumb(id, 56.0, ink) { let r = rect(cv.cx() - g * 0.5, cv.cy() - g * 0.5, g, g); self.pen.pic(&t, r, 4.0, 1.0); }
        } else if on {
            // Its cover is up on the wall. Here: something moving.
            let t = if calm() { 0.0 } else { self.t as f32 };
            for i in 0..5 { let h = 8.0 + 14.0 * (0.5 + 0.5 * (t * (2.1 + i as f32 * 0.37) + i as f32 * 1.7).sin()); self.pen.round(rect(cv.cx() - 13.5 + i as f32 * 6.0, cv.cy() - h * 0.5, 3.0, h), 1.5, p.cs, 1.0); }
        }
        let cy = r.cy();
        let coming = s.coming(id).map(|d| (d.done, d.total));
        let failed = s.download.as_ref().filter(|d| d.id == id).and_then(|d| d.error.clone());
        let nw = cols[1] - 16.0 - cols[0];
        self.pen.label(&name, face(16.0, 650).track(-0.015), Align::Left, cols[0], cy - 10.5, nw, if on { p.cs } else { k.t1 }, 1.0);
        let (sub, c) = match (&failed, s.model(id)) {
            (Some(e), _) => (gist(e).to_owned(), k.err),
            (_, Some(m)) => (m.spec.facts.by.to_owned(), k.t3),
            _ => (s.cfg.model_dir.display().to_string(), k.t3),
        };
        self.pen.label(&sub, face(14.0, 450), Align::Left, cols[0], cy + 10.5, nw, c, 1.0);
        if let Some(m) = s.model(id) {
            let f = face(14.0, 450).tnum();
            self.pen.label(m.spec.langs.trim_end_matches(" languages"), f, Align::Left, cols[1], cy, 76.0, k.t2, 1.0);
            self.pen.label(&bytes(m.size), f, Align::Left, cols[2], cy, 0.0, k.t2, 1.0);
            self.pips(cols[3], cy, m.spec.accuracy, p.c);
            self.pips(cols[4], cy, m.spec.speed, p.c);
        }
        if let Some((done, total)) = coming { self.pen.round(rect(cols[0], r.bottom() - 5.0, (cols[5] - cols[0]) * (done as f32 / total.max(1) as f32), 2.0), 1.0, p.c, 1.0); }
        self.model_acts(id, cols[5], cy, true, false, coming, failed.is_some());
    }

    /// What you can do with it: get it, stop getting it, use it, throw it away.
    fn model_acts(&mut self, id: &'static str, x: f32, cy: f32, right: bool, big: bool, coming: Option<(u64, u64)>, failed: bool) {
        let s = self.snap.clone();
        let k = self.look.clone();
        let p = *k.ink(id);
        let (tc, sc) = if big { (p.text, p.ci) } else { (k.t1, p.cs) };
        let f = face(if big { 16.0 } else { 14.0 }, 600).tnum();
        let gap = if big { 12.0 } else { 8.0 };
        let dir = if right { -1.0 } else { 1.0 };
        let al = if right { Align::Right } else { Align::Left };
        let Some(m) = s.model(id) else { self.pen.label("Active", f, al, x, cy, 0.0, sc, 1.0); return };
        if let Some((done, total)) = coming {
            let w = self.button_in(x, cy, right, "Cancel", Kind::Ghost, big, p.c, p.on, Act::Send(json!({ "cmd": "model_cancel" })));
            let t = if big { format!("{} of {}", bytes(done), bytes(total)) } else { format!("{}%", (done * 100).checked_div(total).unwrap_or(0)) };
            self.pen.label(&t, f, al, x + dir * (w + gap), cy, 0.0, tc, 1.0);
        } else if !m.installed {
            let label = if failed { "Try again" } else if m.on_disk > 0 { "Resume" } else { "Download" };
            self.button_in(x, cy, right, label, Kind::Ghost, big, p.c, p.on, Act::Send(json!({ "cmd": "model_download", "id": id })));
        } else {
            let key = format!("del {id}");
            let del = Act::Send(json!({ "cmd": "model_delete", "id": id }));
            if self.sure.as_ref().is_some_and(|x| x.0 == key) { let l = format!("Delete {}", bytes(m.size)); self.button_in(x, cy, right, &l, Kind::Warn, big, p.c, p.on, Act::Sure(key, Box::new(del))); return; }
            let w = if s.active == Some(id) { let l = if matches!(s.status, ModelStatus::Loading { .. }) { "Loading" } else if matches!(s.status, ModelStatus::Failed { .. }) { "Didn't load" } else { "Active" }; self.pen.label(l, f, al, x, cy, 0.0, sc, 1.0) } else { self.button_in(x, cy, right, "Use", Kind::Solid, big, p.c, p.on, Act::Use(id, (0.0, 0.0))) };
            if s.active != Some(id) || s.models.iter().filter(|m| m.installed).count() == 1 {
                let bx = x + dir * (w + gap) - if right { 30.0 } else { 0.0 };
                self.icon_button_in(bx, cy, "trash", &format!("Delete {}", s.name(id)), if big { p.dim } else { k.t3 }, Act::Sure(key, Box::new(del)));
            }
        }
    }

    pub fn models_head(&mut self) {
        if self.v[1].to < 0.5 && self.detail.is_none() && self.v[1].x < 0.5 { return; }
        let id = self.snap.wish();
        let p = *self.look.ink(id);
        let (w, hm) = (self.main().w, self.hm());
        let m = unit(self.scrolls.get("models").map_or(0.0, |s| s.at.x) / (hm - COMPACT));
        let o = unit(1.0 - m * 2.6);
        let name = self.snap.name(id);
        let fs = self.fit(&name, (hm * 0.3).clamp(54.0, 76.0), w - 64.0 - (hm - 56.0) - 28.0);
        let tight = hm < 235.0;
        let y0 = if tight { 50.0 } else { 60.0 };
        self.pen.label(if self.snap.active.is_some() { "Dictating with" } else { "Get this one first" }, face(14.0, 550), Align::Left, 34.0, if tight { 30.0 } else { 35.0 }, 0.0, p.dim, o);
        self.mega(&name, fs, 32.0, lerp(y0, 24.0, m), lerp(1.0, (38.0 / fs).min(1.0), m), p.text, 1.0);
        let blurb = self.snap.model(id).map_or("Your own export, from your own folder.", |m| m.spec.blurb);
        self.pen.text(blurb, face(16.0, 500).wrap(3, 1.4), 34.0, y0 + fs * 0.92 + if tight { 9.0 } else { 16.0 } - m * 50.0, (w - hm - 24.0).min(if tight { 600.0 } else { 520.0 }), p.text, o);
        let sub = match &self.snap.status { ModelStatus::Failed { error, .. } => gist(error).to_owned(), _ => self.about_model(id) };
        self.pen.label(&sub, face(15.0, 500), Align::Left, 34.0, hm - if tight { 28.0 } else { 38.0 } - m * 70.0, w - hm - 24.0, p.dim, o);
    }

    // ── one model ──

    pub fn detail_page(&mut self) {
        let Some(id) = self.detail.or(self.last_detail) else { return };
        self.last_detail = Some(id);
        let Some((spec, size)) = self.snap.model(id).map(|m| (m.spec, m.size)) else { return };
        let p = *self.look.ink(id);
        let m = self.main();
        let ds = self.detail_s();
        let w = m.w - ds - 72.0;
        let y = self.scroll_in("detail", rect(0.0, 0.0, m.w - ds - 40.0, m.h), self.tall[2]);
        self.shift(0.0, -y);
        let bid = uid("back", id);
        let (h, _) = self.feel(bid);
        let bw = self.pen.wide("Models", face(14.0, 600)) + 41.0;
        self.pen.round(rect(24.0, 22.0, bw, 30.0), 15.0, p.text, 0.12 * h);
        self.pen.icon(icon("back"), 32.0 - 3.0 * h, 30.0, 14.0, 1.8, p.dim, 1.0);
        self.pen.label("Models", face(14.0, 600), Align::Left, 53.0, 37.0, 0.0, p.dim, 1.0);
        self.zone(rect(24.0, 22.0, bw, 30.0), bid, Role::Button, "Back to Models", Act::Back);

        let (name, sub) = spec.name.split_once(" · ").map_or((spec.name, None), |(a, b)| (a, Some(b)));
        let two = name.chars().count() > 16;
        let fs = self.fit(name, 68.0, (w - 40.0) * if two { 1.75 } else { 1.0 });
        let f = face(fs, 800).track(-0.05).wrap(2, 0.98);
        let (nw, nh) = self.pen.text(name, f, 32.0, 72.0, w - 32.0, p.text, 1.0);
        if let Some(s) = sub { self.pen.text(s, face(fs * 0.5, 650).track(-0.03), 32.0 + nw + 12.0, 72.0 + nh - fs * 0.78, 0.0, p.dim, 1.0); }
        let mut y = 72.0 + nh + 10.0;
        y += self.pen.text(spec.blurb, face(16.0, 450).wrap(0, 1.42), 32.0, y, (w - 32.0).min(520.0), p.text, 1.0).1 + 20.0;
        let coming = self.snap.coming(id).map(|d| (d.done, d.total));
        let err = self.snap.download.as_ref().filter(|d| d.id == id).and_then(|d| d.error.clone());
        self.model_acts(id, 32.0, y + 22.0, false, true, coming, err.is_some());
        y += 44.0 + 22.0;
        if let Some(e) = err { y += self.pen.text(&e, face(14.0, 500).wrap(3, 1.4), 32.0, y - 10.0, w - 32.0, p.text, 1.0).1 + 6.0; }
        let cw = (w - 32.0 - 24.0) * 0.5;
        let mut tall = 0.0_f32;
        for (i, (t, s)) in [("Pick it if", spec.facts.pick), ("Skip it if", spec.facts.skip)].into_iter().enumerate() {
            let x = 32.0 + i as f32 * (cw + 24.0);
            self.pen.label(t, face(14.0, 700), Align::Left, x, y + 10.0, 0.0, p.ci, 1.0);
            tall = tall.max(self.pen.text(s, face(14.0, 450).wrap(0, 1.45), x, y + 23.0, cw, p.text, 1.0).1);
        }
        y += 23.0 + tall + 20.0;
        for (t, s) in [("Engine", spec.facts.arch), ("Speaks", spec.facts.languages), ("Published", spec.facts.published), ("Measured", spec.facts.ours)] { y += self.fact(t, s, 32.0, y, 92.0, w - 32.0, &p); }
        let ly = y + 16.0;
        let c = p.ci;
        let lid = uid("card", id);
        let (h, _) = self.feel(lid);
        let lw = self.pen.label("Model card", face(14.0, 600), Align::Left, 32.0, ly, 0.0, c, 1.0);
        self.pen.fill(rect(32.0, ly + 8.0, lw * h, 1.0), c, 1.0);
        self.zone(rect(29.0, ly - 13.0, lw + 6.0, 26.0), lid, Role::Link, "Model card", App::url(spec.facts.card));
        self.unshift();
        self.scroll_out("detail");
        self.grown(2, ly + 30.0);

        // Under the cover: what the cover is, then the numbers.
        let x = m.w - 32.0 - ds;
        let mut y = 32.0 + ds + 12.0;
        self.pen.clip(rect(x, y, ds, (m.h - y).max(0.0)));
        y += self.pen.text(art::rule(id), face(14.0, 450).wrap(2, 1.4), x, y, ds, p.dim, 1.0).1 + 10.0;
        for (i, (t, n)) in [("Accuracy", spec.accuracy), ("Speed", spec.speed)].into_iter().enumerate() {
            let cy = y + 11.0 + i as f32 * 24.0;
            self.pen.label(t, face(14.0, 450), Align::Left, x, cy, 0.0, p.dim, 1.0);
            for i in 0..5 { let on = i < n; self.pen.round(rect(x + 92.0 + f32::from(i) * 7.0, cy - 8.0, 4.0, 16.0), 2.0, if on { p.c } else { p.text }, if on { 1.0 } else { 0.2 }); }
            self.pen.label(&n.to_string(), face(14.0, 600), Align::Left, x + 132.0, cy, 0.0, p.text, 1.0);
        }
        y += 50.0;
        let sz = bytes(size);
        for (t, s) in [("Languages", spec.langs.trim_end_matches(" languages")), ("Size", sz.as_str()), ("Weights", spec.facts.params), ("Released", spec.facts.released), ("Licence", spec.facts.license), ("Made by", spec.facts.by)] { y += self.fact(t, s, x, y, 78.0, ds, &p); }
        self.pen.unclip();
    }
    fn fact(&mut self, t: &str, s: &str, x: f32, y: f32, lead: f32, w: f32, p: &super::look::Ink) -> f32 {
        let f = face(14.0, 450).wrap(0, 1.4);
        self.pen.text(t, f, x, y, 0.0, p.dim, 1.0);
        self.pen.text(s, f, x + lead + 14.0, y, w - lead - 14.0, p.text, 1.0).1 + 5.0
    }

    pub fn is_custom(&self) -> bool { self.snap.active == Some(CUSTOM) }
}
