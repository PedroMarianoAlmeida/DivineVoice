// SPDX-License-Identifier: GPL-2.0-or-later
// pages.rs: the pages with a narrow head: Output, Files, Audio, Perf, Speed, History,
// Advanced. No boxes round things. A heading, some air, a hairline: enough.

use serde_json::{json, Value};

use super::app::{ago, uid, Act, App, Page, Role, Slot};
use super::bits::{Kind, Menu};
use super::draw::{face, rect, Align, Path};
use super::snap::{bytes, clock_len, count, dev_called, dev_name, gist, hour, millis, num, speed, Meas};
use super::spring::{calm, lerp, unit};
use super::tint::{self, mix, Rgb};
use crate::config::{InjectMode, OverlayStyle};
use crate::perf;
use crate::transcribe::{Format, Phase};

const DRIVER: &str = "https://github.com/oblitum/Interception/releases";

impl App {
    pub fn page_body(&mut self) {
        if self.v[3].to < 0.5 { return; } // on its way out: only the head fades
        let m = self.main();
        let (hh, pad) = (self.hero_h(), self.pad());
        let y = self.scroll_in("page", rect(0.0, hh, m.w, (m.h - hh).max(0.0)), self.tall[3]);
        self.shift(pad, hh - y);
        let w = m.w - pad * 2.0;
        let h = match self.page {
            Page::Overlay => self.overlay(w), Page::Output => self.output(w), Page::Filters => self.filters(w), Page::Files => self.files(w), Page::Audio => self.audio(w), Page::Perf => self.perf(w), Page::Bench => self.bench(w),
            Page::Speed => self.speed(w), Page::History => self.history(w), Page::Advanced => self.advanced(w), Page::About => self.about(w), Page::Core | Page::Models => 0.0,
        };
        self.unshift();
        self.scroll_out("page");
        self.grown(3, h + 28.0);
    }

    /// Does this stretch of the page show? No: don't bother.
    pub fn shows(&self, y: f32, h: f32) -> bool { let m = self.main(); let y = y + self.off.1; y + h > m.y && y < m.bottom() }

    // ── output ──

    fn output(&mut self, w: f32) -> f32 {
        let k = self.look.clone();
        let p = self.ap();
        let s = self.snap.clone();
        // One line of somebody else's window, being filled the way you picked.
        let demo = "Push the kernel fix before standup.";
        let r = rect(0.0, 22.0, w, 64.0);
        self.pen.round(r, 8.0, k.over, 1.0);
        let hot = [InjectMode::Paste, InjectMode::Unicode, InjectMode::PastePlain, InjectMode::Type].into_iter().find(|m| self.hot == Some(uid("out", *m as u32))).unwrap_or(s.cfg.inject_mode);
        let n = demo.chars().count();
        let t = ((self.t - self.since_page) % 3.6) as f32;
        let shown = if calm() { n } else { match hot { InjectMode::Paste | InjectMode::PastePlain => if t > 0.6 { n } else { 0 }, _ => (((t - 0.6) * 34.0).max(0.0) as usize).min(n) } };
        let text: String = demo.chars().take(shown).collect();
        let x = 20.0 + self.pen.label(&text, face(18.0, 550), Align::Left, 20.0, r.cy(), 0.0, k.t1, 1.0);
        if (self.t * 1.9) as i64 % 2 == 0 || calm() { self.pen.fill(rect(x + 2.0, r.cy() - 11.0, 2.0, 22.0), p.cs, 1.0); }
        if shown == n { self.pen.label(match hot { InjectMode::Paste => "Ctrl+V", InjectMode::PastePlain => "Ctrl+Shift+V", InjectMode::Unicode => "SendInput", InjectMode::Type => "Key by key" }, face(13.0, 450), Align::Right, r.right() - 20.0, r.cy(), 0.0, k.t3, 1.0); }

        let mut y = 104.0;
        let all = [
            (InjectMode::Paste, "Paste", "Clipboard and Ctrl+V. Your clipboard is put back after.", "The one to start with. Any language, instantly."),
            (InjectMode::Unicode, "Unicode", "Sends each character to Windows. The clipboard is never touched.", "Any language, for windows that block pasting."),
            (InjectMode::PastePlain, "Paste plain", "Clipboard and Ctrl+Shift+V.", "For terminals, where Ctrl+V means something else."),
            (InjectMode::Type, "Type", "Real key presses through the Interception driver. US keyboard only.", "Gets through Parsec and hardware KVMs."),
        ];
        for (m, name, how, who) in all {
            let r = rect(-12.0, y, w + 24.0, 76.0);
            let id = uid("out", m as u32);
            let (h, _) = self.feel(id);
            let on = s.cfg.inject_mode == m;
            self.pen.round(r, 6.0, k.t1, 0.06 * h);
            let v = self.on_spring(uid("outr", m as u32), on);
            self.pen.hoop(10.0, r.cy(), 9.0, 1.6, mix(k.t3, p.cs, unit(v)), 1.0);
            self.pen.disc(10.0, r.cy(), 5.0 * v, p.cs, 1.0);
            let nw = self.pen.label(name, face(17.0, 650).track(-0.015), Align::Left, 40.0, r.cy() - 12.0, 0.0, if on { p.cs } else { k.t1 }, 1.0);
            let no = m == InjectMode::Type && !s.driver;
            if m == InjectMode::Type { self.pen.label(if s.driver { "driver on" } else { "driver off, falls back to Unicode" }, face(13.0, 550), Align::Left, 52.0 + nw, r.cy() - 11.0, 0.0, if s.driver { k.ok } else { k.warn }, 1.0); }
            self.pen.label(&format!("{how} {who}"), face(14.0, 450), Align::Left, 40.0, r.cy() + 12.0, w - 40.0 - if no { 120.0 } else { 0.0 }, k.t2, 1.0);
            self.zone(r, id, Role::Radio, name, Act::Set("inject_mode", json!(m))).on = Some(on);
            if no { let lw = self.pen.wide("Get the driver", face(14.0, 550)); self.link("Get the driver", w - lw, r.cy() + 12.0, App::url(DRIVER)); }
            y += 76.0;
        }
        y += 14.0;
        self.rule(0.0, y, w);
        self.typing(0.0, y + 20.0, w)
    }
    // ── what gets taken out ──

    fn filters(&mut self, w: f32) -> f32 {
        const SAID: &str = "Uh, so we were at the the lake and, you know, it was um really cold. I I went in anyway.";
        let s = self.snap.clone();
        let c = &s.cfg;
        let (k, p) = (self.look.clone(), self.ap());
        self.switch(0.0, 36.0, c.filters, "Clean up what I say", Act::Set("filters", json!(!c.filters)));
        let mut y = 62.0;
        y += self.small("Between the model and your cursor. A list of rules, no AI, nothing leaves this machine and it takes microseconds. Off, the text goes straight through. The benchmark always gets the raw words.", 0.0, y, w.min(620.0)) + 20.0;
        // What it does to a sentence, with a line through what goes.
        let r = rect(0.0, y, w, 116.0);
        self.pen.round(r, 8.0, k.over, 1.0);
        let f = crate::filters::Filters::of(c).unwrap_or_default();
        let clean = crate::filters::clean(SAID, &f).into_owned();
        let face_ = face(16.0, 500);
        let (mut x, mut ly) = (20.0, y + 28.0);
        let space = 4.6;
        for (i, (word, gone)) in crate::filters::marks(SAID, &f).into_iter().enumerate() {
            let ww = self.pen.wide(word, face_);
            if x + ww > w - 20.0 { x = 20.0; ly += 24.0; }
            let v = unit(self.on_spring(uid("cross", i), gone));
            self.pen.label(word, face_, Align::Left, x, ly, 0.0, mix(k.t1, k.t3, v), 1.0);
            self.pen.fill(rect(x - 1.0, ly + 0.5, (ww + 2.0) * v, 2.0), p.cs, 1.0);
            x += ww + space;
        }
        self.pen.label(&clean, face(16.0, 650), Align::Left, 20.0, r.bottom() - 26.0, w - 40.0, k.t1, 1.0);
        y = r.bottom() + 20.0;
        let all = [("filter_sounds", c.filter_sounds, "Sounds", "uh, uhm, erm, and um when you're speaking English. In Portuguese um is a word, so it stays."),
            ("filter_stutters", c.filter_stutters, "Stutters", "the the, I I, it's it's. Small words only: many, many people keeps both."),
            ("filter_padding", c.filter_padding, "Padding", "you know, I mean and like, when they stand between commas.")];
        for (key, on, name, how) in all {
            if !c.filters { self.pen.fade = 0.45; }
            self.switch(0.0, y + 16.0, on, name, Act::Set(key, json!(!on)));
            self.pen.fade = 1.0;
            if !c.filters { if let Some(z) = self.zones.last_mut() { z.off = true; } }
            y += 36.0;
            y += self.small(how, 46.0, y, w - 46.0) + 14.0;
        }
        y += 6.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("Your own", 0.0, y + 10.0);
        y += 30.0;
        y += self.small("A word or a few, taken out wherever they turn up.", 0.0, y, w) + 12.0;
        for (i, word) in c.filter_words.iter().enumerate() {
            self.pen.label(word, face(14.0, 550), Align::Left, 0.0, y + 15.0, w.min(420.0) - 50.0, k.t1, 1.0);
            let rest: Vec<_> = c.filter_words.iter().enumerate().filter(|x| x.0 != i).map(|x| x.1.clone()).collect();
            self.icon_button(w.min(420.0) - 30.0, y + 15.0, "close", &format!("Remove {word}"), Act::Set("filter_words", json!(rest)));
            y += 32.0;
        }
        self.field(rect(0.0, y, w.min(420.0), 36.0), Slot::Drop, "Add a word to take out", "basically, then Enter");
        y + 44.0
    }

    // ── the bar over the taskbar ──

    fn overlay(&mut self, w: f32) -> f32 {
        let s = self.snap.clone();
        let c = &s.cfg;
        let off = !c.overlay;
        let k = self.look.clone();
        let p = self.ap();
        let ink_deep = p.deep;
        self.switch(0.0, 36.0, c.overlay, "Show it while you talk", Act::Set("overlay", json!(off)));
        if !off { let bw = self.pen.wide("Show me", face(14.0, 650)) + 32.0; self.button(w - bw, 36.0, false, "Show me", Kind::Ghost, false, Act::Look); }
        let mut y = 62.0;
        y += self.small("Your voice in the middle of the main screen, over the taskbar. Clicks go through it and your cursor stays where it is. It stays away while this window is in front: that shows the same thing bigger.", 0.0, y, w.min(620.0)) + 20.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("Style", 0.0, y + 10.0);
        y += 34.0;
        let ink = self.overlay_ink();
        let cw = (w - 24.0) / 3.0;
        let all = [(OverlayStyle::Flow, "Flow", "Round. Your voice bends its edge."), (OverlayStyle::Blocks, "Blocks", "Square. Cells that click into place."), (OverlayStyle::Orb, "Orb", "A circle with your voice around it.")];
        for (i, (st, name, how)) in all.into_iter().enumerate() {
            let r = rect(i as f32 * (cw + 12.0), y, cw, 172.0);
            let id = uid("overlay_style", i);
            let (h, _) = self.feel(id);
            let on = c.overlay_style == st;
            self.pen.round(r, 8.0, mix(k.over, k.t1, 0.04 * h), 1.0);
            // The one under the mouse says something.
            let run = self.cards.0[i];
            self.cards.0[i] = if self.hot == Some(id) && !calm() { self.dirty = true; run + self.dt } else { run };
            let box_ = rect(r.x + 6.0, r.y + 6.0, r.w - 12.0, 100.0);
            self.pen.round(box_, 5.0, k.well, 1.0);
            self.pen.clip(box_);
            super::skins::sample(&mut self.pen, st, &ink, box_, run);
            self.pen.unclip();
            let v = self.on_spring(uid("ovst", i), on);
            self.pen.hoop(r.x + 21.0, r.y + 125.0, 7.0, 1.6, mix(k.t3, p.cs, unit(v)), 1.0);
            self.pen.disc(r.x + 21.0, r.y + 125.0, 4.0 * v, p.cs, 1.0);
            self.pen.label(name, face(15.0, 650).track(-0.01), Align::Left, r.x + 37.0, r.y + 125.0, 0.0, if on { p.cs } else { k.t1 }, 1.0);
            self.pen.label(how, face(13.0, 450), Align::Left, r.x + 14.0, r.y + 150.0, r.w - 28.0, k.t3, 1.0);
            if on { self.pen.ring(r, 8.0, 2.0, p.cs, 1.0); }
            self.zone(r, id, Role::Radio, name, Act::Set("overlay_style", json!(st))).on = Some(on);
        }
        y += 192.0;
        let half = (w - 32.0) * 0.5;
        let long = (half - 96.0).min(300.0);
        self.over("Size", 0.0, y);
        self.slider(8.0, y + 20.0, long, "Size", "overlay_size", off);
        self.over("Background", 0.0, y + 76.0);
        self.slider(8.0, y + 96.0, long, "How solid the background is", "overlay_back", off);
        self.small("0% is no background at all: only your voice and the words. Move anything here and it shows up over the taskbar.", 0.0, y + 140.0, half - 20.0);
        let x = half + 32.0;
        self.over("Color", x, y);
        let own = c.overlay_color.clone();
        let theme = self.ap().c;
        const PAINTS: [(&str, &str); 9] = [("Red", "#ff3b30"), ("Orange", "#ff8a00"), ("Yellow", "#ffd60a"), ("Green", "#30d158"), ("Teal", "#00c7be"), ("Blue", "#0a84ff"), ("Violet", "#8e5cff"), ("Pink", "#ff2d92"), ("White", "#ffffff")];
        let gap = ((half - 26.0) / 9.0).min(34.0);
        for i in 0..=PAINTS.len() {
            let (name, act, on, dot) = match i.checked_sub(1) { None => ("Same as the theme", Value::Null, own.is_none(), theme), Some(j) => (PAINTS[j].0, json!(PAINTS[j].1), own.as_deref() == Some(PAINTS[j].1), tint::hex(PAINTS[j].1).unwrap_or(theme)) };
            let id = uid("paint", i);
            let (h, d) = self.feel(id);
            let (cx, cy) = (x + 13.0 + i as f32 * gap, y + 35.0);
            let v = self.on_spring(uid("painton", i), on && self.dye.is_none());
            self.pen.disc(cx, cy, 10.0 + h - d, dot, if off { 0.4 } else { 1.0 });
            // The theme's own: half of it is the window it came from.
            if i == 0 { self.pen.clip(rect(cx, cy - 12.0, 12.0, 24.0)); self.pen.disc(cx, cy, 10.0 + h - d, ink_deep, 1.0); self.pen.unclip(); }
            self.pen.hoop(cx, cy, 9.5 + h - d, 1.0, k.t1, 0.22);
            self.pen.hoop(cx, cy, 10.0 + 3.5 * unit(v), 2.0 * unit(v), k.t1, unit(v));
            let z = self.zone(rect(cx - gap * 0.5, cy - 15.0, gap, 30.0), id, Role::Radio, name, Act::Set("overlay_color", act));
            z.on = Some(on);
            z.tip = name.into();
            z.off = off;
        }
        self.picker(rect(x, y + 62.0, half - 126.0, 122.0), off);
        self.field(rect(half + 32.0 + half - 108.0, y + 62.0, 108.0, 36.0), Slot::Dye, "Color as #rrggbb", "#ff005d");
        self.small("Or type one.", x + half - 108.0, y + 104.0, 108.0);
        y += 208.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("When you let go", 0.0, y + 10.0);
        self.switch(0.0, y + 48.0, c.overlay_words, "The words", Act::Set("overlay_words", json!(!c.overlay_words)));
        self.switch(0.0, y + 84.0, c.overlay_stats, "The time and the speed", Act::Set("overlay_stats", json!(!c.overlay_stats)));
        y + 110.0 + self.small("Release to text, how many words, and how many a second the model makes at that pace. Of a long dictation you see the last two lines.", 0.0, y + 110.0, w.min(620.0))
    }

    fn typing(&mut self, x: f32, y: f32, w: f32) -> f32 {
        self.head("Timing", x, y + 10.0);
        let y = y + 34.0;
        let c = ((w - 32.0) * 0.5).min(420.0);
        self.over("Between keys", x, y);
        self.stepper(x, y + 23.0, "Between keys", "type_delay_ms");
        let a = self.small("For Unicode and Type. 0 is as fast as it goes, 5 survives a hardware KVM.", x, y + 65.0, c);
        self.over("Clipboard comes back after", x + c + 32.0, y);
        self.stepper(x + c + 32.0, y + 23.0, "Clipboard comes back after", "paste_settle_ms");
        let b = self.small("For Paste. Raise it if a slow program pastes your old clipboard.", x + c + 32.0, y + 65.0, c);
        y + 65.0 + a.max(b)
    }

    // ── files ──

    fn files(&mut self, w: f32) -> f32 {
        let k = self.look.clone();
        let p = self.ap();
        let s = self.snap.clone();
        let c = &s.cfg;
        let jobs = &s.jobs;
        let none = jobs.is_empty();
        // Where they land.
        let dh = if none { 150.0 } else { 64.0 };
        let r = rect(0.0, 22.0, w, dh);
        let id = uid("drop", 0);
        let (h, _) = self.feel(id);
        self.pen.round(r, 8.0, mix(k.over, p.c, 0.1 * h), 1.0);
        self.zone(r, id, Role::Button, "Choose files", Act::Send(json!({ "cmd": "files_browse" })));
        if none {
            self.pen.label("Drop voice notes here", face(28.0, 750).track(-0.035), Align::Mid, r.cx(), r.cy() - 22.0, 0.0, k.t1, 1.0);
            self.pen.label("or click to choose. WhatsApp, Telegram, mp3, wav, m4a, flac, ogg, webm. Folders too.", face(14.0, 450), Align::Mid, r.cx(), r.cy() + 16.0, w - 40.0, k.t2, 1.0);
        } else {
            self.pen.label("Drop more here, or click to choose", face(15.0, 600), Align::Left, 20.0, r.cy(), 0.0, k.t1, 1.0);
            let total: f64 = jobs.iter().map(|j| j.audio_ms).sum();
            self.pen.label(&format!("{}, {}", count(jobs.len(), "file"), clock_len(total)), face(14.0, 450).tnum(), Align::Right, r.right() - 20.0, r.cy(), 0.0, k.t2, 1.0);
        }
        // What reads them.
        let mut y = r.bottom() + 16.0;
        self.over("Model", 0.0, y);
        let (name, cover) = if c.files_model == "active" { ("Same as dictation".to_owned(), s.active) } else { let id = super::app::known(&c.files_model); (s.name(id), Some(id)) };
        let pw = self.pick(0.0, y + 23.0, 300.0, "Model", &name, cover, Menu::FilesModel);
        self.over("Device", pw + 28.0, y);
        let engine = if c.files_model == "active" { s.engine() } else { crate::models::find(&c.files_model).map(|m| m.engine) };
        let mut devs = vec![("Same", c.files_device.is_none(), None, Act::Set("files_device", Value::Null))];
        devs.extend(s.all_devices().into_iter().map(|d| (dev_name(d), c.files_device == Some(d), s.misfit(d, engine), Act::Set("files_device", json!(d)))));
        self.seg(pw + 28.0, y + 23.0, "fdev", &devs);
        y += 74.0;
        if none { return y + self.small("They use their own copy of the model, so dictation keeps working while they run.", 0.0, y, w); }

        self.rule(0.0, y, w);
        y += 18.0;
        self.head("Files", 0.0, y + 11.0);
        if s.files_on { self.button(w, y + 11.0, true, "Stop", Kind::Ghost, false, Act::Send(json!({ "cmd": "files_stop" }))); }
        else { self.sure_button(w + 10.0, y + 11.0, true, "fclear", "Clear the list", "Really clear it?", Act::Send(json!({ "cmd": "files_clear" }))); }
        y += 34.0;
        let mut done = 0;
        for j in jobs {
            let ok = j.phase == Phase::Done;
            done += usize::from(ok);
            let text = j.text.replace('\n', " ");
            let f = face(14.0, 450).wrap(2, 1.4);
            let tw = w - 168.0;
            let th = if ok { self.pen.size(&text, f, tw).1 } else { 20.0 };
            let h = 42.0 + th + 12.0;
            if self.shows(y, h) {
                let row = rect(-12.0, y, w + 24.0, h);
                let hot = self.over_x(row).is_some();
                let hv = self.on_spring(uid("job", j.id), hot);
                self.pen.round(row, 6.0, k.t1, 0.06 * unit(hv));
                let nw = self.pen.label(&j.name, face(15.0, 650).track(-0.01), Align::Left, 0.0, y + 21.0, tw * 0.62, k.t1, 1.0);
                let mut facts = vec![j.folder.clone(), if j.audio_ms > 0.0 { clock_len(j.audio_ms) } else { bytes(j.bytes) }];
                if ok { facts.push(format!("{} in {}", dev_called(&j.device), millis(j.asr_ms))); }
                self.pen.label(&facts.join(", "), face(13.0, 450).tnum(), Align::Left, nw + 12.0, y + 21.5, tw - nw - 12.0, k.t3, 1.0);
                let b = |cmd: &str| Act::Send(json!({ "cmd": cmd, "id": j.id }));
                match j.phase {
                    Phase::Done => { self.pen.text(&text, f, 0.0, y + 38.0, tw, if text.is_empty() { k.t3 } else { k.t2 }, 1.0); if text.is_empty() { self.pen.text("Nobody said anything in this one", f, 0.0, y + 38.0, tw, k.t3, 1.0); } }
                    Phase::Failed => { self.pen.label(gist(j.error.as_deref().unwrap_or("It didn't work")), face(14.0, 450), Align::Left, 0.0, y + 48.0, tw, k.err, 1.0); }
                    Phase::Running | Phase::Decoding => {
                        let q = if j.of > 0 { j.done as f32 / j.of as f32 } else { 0.0 };
                        let q = { let t = self.t; let f = self.feel_of(uid("jobp", j.id), 0.0); f.2 = t; if f.0.to != q { f.0.go(q); self.dirty = true; } unit(self.feel_of(uid("jobp", j.id), 0.0).0.x) };
                        self.pen.round(rect(0.0, y + 46.0, tw - 90.0, 4.0), 2.0, k.t1, 0.15);
                        self.pen.round(rect(0.0, y + 46.0, (tw - 90.0) * q, 4.0), 2.0, p.cs, 1.0);
                        self.pen.label(&if j.phase == Phase::Decoding { "Opening".into() } else { format!("{:.0}%", q * 100.0) }, face(13.0, 550).tnum(), Align::Left, tw - 78.0, y + 48.0, 0.0, k.t2, 1.0);
                    }
                    Phase::Queued => { self.pen.label("Waiting its turn", face(14.0, 450), Align::Left, 0.0, y + 48.0, 0.0, k.t3, 1.0); }
                    Phase::Stopped => { self.pen.label("Stopped", face(14.0, 450), Align::Left, 0.0, y + 48.0, 0.0, k.t3, 1.0); }
                }
                let cy = y + 21.0;
                let playing = self.player.what() == Some(j.id);
                self.icon_button_in(w - 30.0, cy, "close", "Take it off the list", k.t3, b("files_remove"));
                self.icon_button_in(w - 62.0, cy, "folder", "Show the file", k.t3, b("files_reveal"));
                if ok { self.icon_button_in(w - 94.0, cy, "copy", "Copy the text", k.t3, b("files_copy")); } else if matches!(j.phase, Phase::Failed | Phase::Stopped) { self.icon_button_in(w - 94.0, cy, "retry", "Try again", k.t3, b("files_retry")); }
                self.icon_button_in(w - 126.0, cy, if playing { "stop" } else { "play" }, if playing { "Stop" } else { "Listen" }, if playing { p.cs } else { k.t3 }, Act::Play(j.id));
                if playing { let q = self.player.at(); self.pen.fill(rect(0.0, y + h - 2.0, w * q, 2.0), p.cs, 1.0); }
            }
            y += h;
        }
        if done == 0 { return y; }
        // What comes out.
        y += 12.0;
        self.rule(0.0, y, w);
        y += 18.0;
        self.head("Text", 0.0, y + 11.0);
        let sw = self.button(w, y + 11.0, true, "Save", Kind::Solid, false, Act::Send(json!({ "cmd": "files_save" })));
        self.button(w - sw - 8.0, y + 11.0, true, "Copy all", Kind::Ghost, false, Act::Send(json!({ "cmd": "files_copy" })));
        y += 42.0;
        let mut x = 0.0;
        let fmt = |f: Format, n: &'static str| (n, c.files_format == f, None, Act::Set("files_format", json!(f)));
        x += self.seg(x, y, "ffmt", &[fmt(Format::Txt, "Text"), fmt(Format::Md, "Markdown"), fmt(Format::Srt, "Subtitles")]) + 10.0;
        x += self.seg(x, y, "fmerge", &[("One document", c.files_merge, None, Act::Set("files_merge", json!(true))), ("One each", !c.files_merge, None, Act::Set("files_merge", json!(false)))]) + 10.0;
        let ord = ["By name", "By file date", "As dropped"][match json!(c.files_order).as_str() { Some("modified") => 1, Some("added") => 2, _ => 0 }];
        x += self.pick(x, y, 150.0, "Order", ord, None, Menu::FilesOrder) + 20.0;
        let sw = self.pen.wide("File names", face(14.0, 550)) + 46.0;
        if x + sw > w { x = 0.0; y += 44.0; }
        self.switch(x, y + 17.0, c.files_headers, "File names", Act::Set("files_headers", json!(!c.files_headers)));
        y += 48.0;
        let text: String = s.preview.chars().take(4000).collect();
        let f = face(13.0, 400).mono().wrap(24, 1.5);
        let th = self.pen.size(&text, f, w - 32.0).1;
        self.pen.round(rect(0.0, y, w, th + 28.0), 8.0, k.over, 1.0);
        self.pen.text(&text, f, 16.0, y + 14.0, w - 32.0, k.t2, 1.0);
        y + th + 28.0
    }

    // ── audio ──

    fn audio(&mut self, w: f32) -> f32 {
        let k = self.look.clone();
        let p = self.ap();
        let s = self.snap.clone();
        let mut y = 22.0;
        self.over("Microphone", 0.0, y);
        let name = s.cfg.input_device.clone().unwrap_or_else(|| "Windows' default".into());
        let pw = self.pick(0.0, y + 23.0, 460.0, "Microphone", &name, None, Menu::Mics);
        self.button(pw + 8.0, y + 40.0, false, "Look again", Kind::Quiet, false, Act::Send(json!({ "cmd": "mics" })));
        y += 78.0;
        // The meter is the wave itself: hold the key and this is what we hear.
        let rec = self.mode == crate::state::Mode::Recording;
        let r = rect(0.0, y, w, 150.0);
        self.pen.round(r, 8.0, p.deep, 1.0);
        self.clip(r);
        let n = 64;
        let step = (w - 40.0) / n as f32;
        for i in 0..n {
            let v = self.talk.lv_at(i as f32 / 40.0);
            let h = 3.0 + unit(v) * 104.0;
            let x = r.right() - 20.0 - (i as f32 + 0.5) * step;
            let c = if v > 0.97 { mix(k.err, p.text, 0.2) } else { p.c };
            self.pen.round(rect(x - step * 0.3, r.cy() - h * 0.5, step * 0.6, h), step * 0.3, if rec || v > 0.004 { c } else { p.text }, if rec || v > 0.004 { 1.0 } else { 0.25 });
        }
        self.unclip();
        let keys = s.cfg.hotkey.to_string().replace('+', " + ");
        let msg = if rec { if self.talk.lv > 0.03 { "That's you." } else { "Listening. Nothing's coming in yet." }.to_owned() } else { format!("{} {keys} and talk. If this stays flat, it's the wrong microphone.", if s.cfg.hotkey_mode == crate::config::HotkeyMode::Hold { "Hold" } else { "Press" }) };
        self.pen.label(&msg, face(14.0, 550), Align::Left, 0.0, y + 172.0, w, k.t2, 1.0);
        y += 200.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("Length", 0.0, y + 10.0);
        y += 34.0;
        let c = ((w - 32.0) * 0.5).min(420.0);
        self.over("Ignore clips under", 0.0, y);
        self.stepper(0.0, y + 23.0, "Ignore clips under", "min_ms");
        let a = self.small("A brushed key isn't speech.", 0.0, y + 65.0, c);
        self.over("Stop listening after", c + 32.0, y);
        self.stepper(c + 32.0, y + 23.0, "Stop listening after", "max_ms");
        let b = self.small(&format!("That's {}. In case something is lying on the key.", clock_len(f64::from(s.cfg.max_ms))), c + 32.0, y + 65.0, c);
        y + 65.0 + a.max(b)
    }

    // ── perf ──

    /// A big number with what it is under it.
    pub fn stat(&mut self, x: f32, y: f32, w: f32, v: &str, unit_: &str, what: &str, big: bool) {
        let k = self.look.clone();
        let c = if big { self.ap().cs } else { k.t1 };
        let vw = self.pen.label(v, face(34.0, 700).track(-0.04).tnum(), Align::Left, x, y + 20.0, 0.0, c, 1.0);
        self.pen.label(unit_, face(14.0, 500), Align::Left, x + vw + 5.0, y + 26.0, 0.0, k.t2, 1.0);
        self.pen.text(what, face(13.0, 450).wrap(2, 1.35), x, y + 44.0, w - 12.0, k.t3, 1.0);
    }
    pub fn stats(&mut self, w: f32, y: f32, all: &[(String, &str, &str)]) -> f32 {
        let per = if w / all.len() as f32 >= 126.0 { all.len() } else { all.len().div_ceil(2) };
        let cw = w / per as f32;
        for (i, (v, u, what)) in all.iter().enumerate() { self.stat((i % per) as f32 * cw, y + (i / per) as f32 * 96.0, cw, v, u, what, i == 0); }
        all.len().div_ceil(per) as f32 * 96.0
    }

    fn perf(&mut self, w: f32) -> f32 {
        let k = self.look.clone();
        let p = self.ap();
        let s = self.snap.clone();
        let (es, sum) = (&s.perf, &s.sum);
        if es.is_empty() {
            self.pen.text("Nothing measured yet", face(28.0, 750).track(-0.035), 0.0, 24.0, 0.0, k.t1, 1.0);
            return 70.0 + self.pen.text("Dictate something and every stage of it shows up here, to a tenth of a millisecond.", face(15.0, 450).wrap(0, 1.45), 0.0, 68.0, w, k.t2, 1.0).1;
        }
        let mut all = vec![
            (num(sum.p50_total_ms), "ms", "usual wait, letting go to text"), (num(sum.p95_total_ms), "ms", "on a bad one (95th percentile)"),
            (num(sum.p50_xrt), "×", "faster than you talk"), (num(sum.p50_wps), "words/s", "coming out of the model"), (num(sum.p50_wpm), "wpm", "how fast you talk"),
        ];
        if let Some(c) = sum.cold_tax_ms { all.push((format!("{}{}", if c > 0.0 { "+" } else { "" }, num(c)), "ms", "extra on the first one after a load")); }
        let mut y = 22.0;
        y += self.stats(w, y, &all) + 4.0;
        self.rule(0.0, y, w);
        y += 18.0;
        self.head(&format!("Last {}", count(es.len(), "run")), 0.0, y + 11.0);
        y += 32.0;
        y += self.perf_chart(es, sum.p50_total_ms, w, y) + 16.0;

        // Where the wait goes, by the median run of each stage.
        let med = |f: fn(&perf::Entry) -> f64| { let mut v: Vec<f64> = es.iter().map(f).collect(); v.sort_by(f64::total_cmp); v[v.len() / 2] };
        let parts = [("Resample", med(|e| e.resample_ms)), ("Waiting", med(|e| e.queue_ms)), ("Model", med(|e| e.asr_ms)), ("Delivery", med(|e| e.inject_ms))];
        let total: f64 = parts.iter().map(|x| x.1).sum::<f64>().max(0.1);
        self.head("Where the wait goes", 0.0, y + 11.0);
        y += 34.0;
        let inks = [mix(p.c, k.base, 0.55), mix(k.t1, k.base, 0.45), p.c, mix(k.t1, k.base, 0.15)];
        let mut x = 0.0;
        for ((_, v), c) in parts.iter().zip(inks) { let pw = (w * (v / total) as f32).max(2.0); self.pen.fill(rect(x, y, (pw - 2.0).max(1.0), 18.0), c, 1.0); x += pw; }
        y += 34.0;
        let mut x = 0.0;
        for ((n, v), c) in parts.iter().zip(inks) {
            self.pen.round(rect(x, y - 5.0, 10.0, 10.0), 2.0, c, 1.0);
            let a = self.put(n, face(14.0, 550), x + 17.0, y, k.t1);
            let b = self.put(&format!("{} ms, {:.0}%", num(*v), v / total * 100.0), face(14.0, 450).tnum(), x + 23.0 + a, y, k.t2);
            x += 17.0 + a + b + 34.0;
        }
        y += 28.0;
        self.rule(0.0, y, w);
        y += 18.0;
        self.head("Every run", 0.0, y + 11.0);
        self.sure_button(w + 10.0, y + 11.0, true, "pclear", "Clear", "Really clear it?", Act::Send(json!({ "cmd": "perf_clear" })));
        y += 32.0;
        let cols = [("When", 0.0, Align::Left), ("Words", 0.17, Align::Right), ("Spoken", 0.27, Align::Right), ("Resample", 0.39, Align::Right), ("Waiting", 0.5, Align::Right), ("Model", 0.6, Align::Right), ("Delivery", 0.71, Align::Right), ("Total", 0.82, Align::Right), ("Speed", 0.93, Align::Right)];
        for (n, q, a) in cols { self.pen.label(n, face(12.0, 550), a, if q == 0.0 { 0.0 } else { w * q }, y + 8.0, 0.0, k.t3, 1.0); }
        y += 24.0;
        for e in es {
            if self.shows(y, 32.0) {
                let row = rect(-12.0, y, w + 24.0, 32.0);
                if self.over_x(row).is_some() { self.pen.round(row, 5.0, k.t1, 0.06); }
                let cells = [ago(e.id), e.words.to_string(), format!("{:.1} s", e.audio_ms / 1000.0), num(e.resample_ms), num(e.queue_ms), num(e.asr_ms), num(e.inject_ms), num(e.total_ms), format!("{}×", num(e.audio_ms / e.asr_ms.max(0.1)))];
                for (i, ((_, q, a), v)) in cols.iter().zip(&cells).enumerate() { self.pen.label(v, face(14.0, if i == 7 { 650 } else { 450 }).tnum(), *a, if *q == 0.0 { 0.0 } else { w * q }, y + 16.0, 0.0, if i == 7 { k.t1 } else { k.t2 }, 1.0); }
                if e.cold { self.pen.label("first", face(12.0, 550), Align::Right, w, y + 16.0, 0.0, k.warn, 1.0); }
            }
            y += 32.0;
        }
        y += 18.0;
        self.over("Keep the last", 0.0, y);
        self.stepper(0.0, y + 23.0, "Keep the last", "perf_max");
        y + 60.0
    }

    fn perf_chart(&mut self, es: &[perf::Entry], p50: f64, w: f32, y: f32) -> f32 {
        let k = self.look.clone();
        let p = self.ap();
        let (l, h) = (44.0, 132.0);
        let max = es.iter().map(|e| e.total_ms).fold(1.0, f64::max);
        // A ceiling that's a round number.
        let mag = 10_f64.powf(max.log10().floor());
        let top = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|v| *v >= max).unwrap_or(max);
        let at = |v: f64| y + h - (v / top) as f32 * h;
        for i in 0..=4 { let v = top * f64::from(i) / 4.0; self.pen.fill(rect(l, at(v), w - l, 1.0), k.t1, if i == 0 { 0.25 } else { 0.08 }); self.pen.label(&format!("{v:.0}"), face(12.0, 450).tnum(), Align::Right, l - 8.0, at(v), 0.0, k.t3, 1.0); }
        let slot = (w - l) / es.len().max(16) as f32;
        let bw = (slot - 2.0).clamp(2.0, 36.0);
        let grow = |i: usize| if calm() { 1.0 } else { super::art::ease(((self.t - self.since_page) as f32 - i as f32 * 0.008) / 0.45) };
        let mut tip = None;
        for (i, e) in es.iter().rev().enumerate() {
            let x = l + i as f32 * slot + 1.0;
            let y0 = lerp(y + h, at(e.total_ms), grow(i));
            let r = rect(x, y0, bw, (y + h - y0).max(1.0));
            let hot = self.over_x(rect(x - 1.0, y - 6.0, slot, h + 6.0)).is_some();
            let c = if hot { k.t1 } else { p.c };
            if e.cold {
                // The first one after a load: an outline, so it isn't only a colour.
                self.pen.fill(r, c, 0.25);
                self.pen.ring(r, 1.0, 1.0, c, 1.0);
            } else { self.pen.round(rect(r.x, r.y, r.w, r.h), (bw * 0.3).min(3.0), c, 1.0); }
            if hot { tip = Some((x + bw * 0.5, y0, e)); }
        }
        let my = at(p50);
        self.pen.fill(rect(l, my, w - l, 1.0), k.t1, 0.8);
        if let Some((x, y0, e)) = tip {
            let s = format!("{} ms{}\n{}, {:.1} s spoken\nmodel {} ms, waiting {}, delivery {}\n{}", num(e.total_ms), if e.cold { ", first after a load" } else { "" }, count(e.words as usize, "word"), e.audio_ms / 1000.0, num(e.asr_ms), num(e.queue_ms), num(e.inject_ms), hour(e.id));
            self.bubble(&s, x, y0 - 8.0, w);
        } else { let t = format!("usually {} ms", num(p50)); let tw = self.pen.wide(&t, face(12.0, 600)); self.pen.round(rect(w - tw - 12.0, my - 19.0, tw + 12.0, 17.0), 3.0, k.base, 0.85); self.pen.label(&t, face(12.0, 600).tnum(), Align::Right, w - 6.0, my - 10.5, 0.0, k.t1, 1.0); }
        h + 8.0
    }
    /// A few lines about a bar, over it, or under it if there's no room.
    fn bubble(&mut self, s: &str, x: f32, bottom: f32, w: f32) {
        let k = self.look.clone();
        let f = face(12.5, 500).tnum().wrap(8, 1.45);
        let (tw, th) = self.pen.size(s, f, 300.0);
        let y = if bottom - th - 14.0 + self.off.1 < self.main().y + self.hero_h() { bottom + 24.0 } else { bottom - th - 14.0 };
        let r = rect((x - tw * 0.5 - 10.0).clamp(0.0, (w - tw - 20.0).max(0.0)), y, tw + 20.0, th + 14.0);
        self.pen.shadow(r, 6.0, 14.0, 0.3);
        self.pen.round(r, 6.0, k.t1, 1.0);
        self.pen.text(s, f, r.x + 10.0, r.y + 7.0, 300.0, k.base, 1.0);
    }

    // ── speed ──

    fn speed(&mut self, w: f32) -> f32 {
        type Row = (&'static str, &'static str, fn(&Meas) -> f64);
        const M: [Row; 5] = [
            ("A sentence", "Eight phrases, 1.3 to 5.2 seconds, each after a pause. Push to talk as you'd really use it.", |m| m.idle),
            ("Back to back", "The same phrases with no pause, so a GPU never gets to slow down.", |m| m.warm),
            ("40 seconds", "One long monologue. Where a GPU earns its keep.", |m| m.long),
            ("The first one", "Your first sentence after the model loads and warms up.", |m| m.cold),
            ("Loading", "Reading the model from disk, once per start or change of model.", |m| m.load),
        ];
        let k = self.look.clone();
        let p = self.ap();
        let d = speed();
        let names = ["cpu", "directml"];
        let val = |r: &super::snap::Lap, dev: &str, f: fn(&Meas) -> f64| r.dev.get(dev).map_or(0.0, |m| if m.error.is_some() { 0.0 } else { f(m) });
        // The answers people come for. Worked out, never typed in.
        let best = |f: fn(&Meas) -> f64| d.rows.iter().flat_map(|r| names.map(|n| (r, n, val(r, n, f)))).filter(|x| x.2 > 0.0).min_by(|a, b| a.2.total_cmp(&b.2));
        let split = |v: f64| { let s = millis(v); let (a, b) = s.split_once(' ').unwrap_or((&s, "")); (a.to_owned(), if b == "s" { "s" } else { "ms" }) };
        let mut y = 22.0;
        let mut all: Vec<(String, &str, String)> = vec![];
        for (f, what) in [(M[0].2, "quickest sentence"), (M[2].2, "quickest 40 seconds")] { if let Some((r, n, v)) = best(f) { let (a, u) = split(v); all.push((a, u, format!("{what}: {} on {}", r.name, dev_called(n)))); } }
        if let Some(r) = d.rows.iter().min_by(|a, b| a.avg_wer().total_cmp(&b.avg_wer())) { all.push((format!("{:.1}", r.avg_wer()), "% wrong", format!("fewest mistakes: {}", r.name))); }
        let wins = d.rows.iter().filter(|r| { let g = val(r, "directml", M[0].2); g > 0.0 && g < val(r, "cpu", M[0].2) }).count();
        all.push((format!("{wins} of {}", d.rows.len()), "", if wins * 2 < d.rows.len() { "models are quicker on the GPU for one sentence".into() } else { "models want a GPU even for one sentence".into() }));
        let borrowed: Vec<(String, &str, &str)> = all.iter().map(|a| (a.0.clone(), a.1, a.2.as_str())).collect();
        y += self.stats(w, y, &borrowed) + 4.0;
        self.rule(0.0, y, w);
        y += 18.0;
        let m = self.metric.min(4);
        let opts: Vec<_> = M.iter().enumerate().map(|(i, x)| (x.0, i == m, None, Act::Metric(i))).collect();
        self.seg(0.0, y, "metric", &opts);
        let mut x = w;
        for (n, c) in [("DirectML", p.c), ("CPU", mix(k.t1, k.base, 0.4))] { let tw = self.pen.label(n, face(14.0, 550), Align::Right, x, y + 17.0, 0.0, k.t2, 1.0); self.pen.round(rect(x - tw - 17.0, y + 12.0, 10.0, 10.0), 2.0, c, 1.0); x -= tw + 34.0; }
        y += 46.0;
        y += self.small(&format!("{} Shorter is better.", M[m].1), 0.0, y, w) + 12.0;
        let f = M[m].2;
        let mut vs: Vec<f64> = d.rows.iter().flat_map(|r| names.map(|n| val(r, n, f))).filter(|v| *v > 0.0).collect();
        vs.sort_by(f64::total_cmp);
        // A bar past four times the middle is cut, with a break in it, and keeps its real number. A log axis would lie.
        let cap = vs.last().copied().unwrap_or(1.0).min(vs.get(vs.len() / 2).copied().unwrap_or(1.0) * 4.0);
        let t = (self.t - self.since_page) as f32;
        let (nx, bx) = (0.0, if w < 700.0 { 190.0 } else { 230.0 });
        let bmax = w - bx - 230.0;
        let mut rows: Vec<_> = d.rows.iter().collect();
        let low = |r: &super::snap::Lap| names.iter().map(|n| val(r, n, f)).filter(|v| *v > 0.0).fold(f64::MAX, f64::min);
        rows.sort_by(|a, b| low(a).total_cmp(&low(b)));
        self.pen.label("Mistakes", face(12.0, 550), Align::Right, w, y + 6.0, 0.0, k.t3, 1.0);
        y += 20.0;
        let mut tip = None;
        for r in rows {
            let id = super::app::known(&r.id);
            if let Some(t) = self.thumb(id, 36.0, 1.0) { self.pen.pic(&t, rect(nx, y + 6.0, 36.0, 36.0), 4.0, 1.0); }
            self.pen.label(&r.name, face(14.0, 600), Align::Left, nx + 48.0, y + 24.0, bx - 62.0, k.t1, 1.0);
            for (i, n) in names.into_iter().enumerate() {
                let by = y + 8.0 + i as f32 * 18.0;
                let v = val(r, n, f);
                if v <= 0.0 { self.pen.label(&if n == "cpu" { "not measured".into() } else { format!("won't run on {}", dev_called(n)) }, face(12.0, 450), Align::Left, bx, by + 7.0, 0.0, k.t3, 1.0); continue; }
                // Every bar grows for as long as its number says: the slow ones arrive last.
                let q = (v.min(cap) / cap) as f32;
                let g = if calm() { 1.0 } else { unit(t / (0.3 + 1.2 * q)) };
                let bw = (bmax * q * super::art::ease(g)).max(3.0);
                let hot = self.over_x(rect(bx, by - 2.0, bmax + 70.0, 18.0)).is_some();
                self.pen.round(rect(bx, by, bw, 14.0), 3.0, if n == "cpu" { mix(k.t1, k.base, if hot { 0.2 } else { 0.4 }) } else if hot { mix(p.c, k.t1, 0.25) } else { p.c }, 1.0);
                if v > cap && g >= 1.0 { let zx = bx + bw - 26.0; self.pen.path(&Path::new().m(zx, by + 14.0).l(zx + 6.0, by).l(zx + 11.0, by).l(zx + 5.0, by + 14.0).z(), k.base, 1.0); }
                self.pen.label(&millis(v), face(13.0, 550).tnum(), Align::Left, bx + bw + 8.0, by + 7.0, 0.0, if v == low(r) { k.t1 } else { k.t2 }, unit(g * 4.0 - 3.0));
                if hot { tip = Some((r, n, by)); }
            }
            let (c, g) = (val(r, "cpu", f), val(r, "directml", f));
            let (s, col) = if c <= 0.0 || g <= 0.0 { ("CPU only".into(), k.t2) } else { let x = (c / g).max(g / c); if x < 1.1 { ("a tie".into(), k.t2) } else if g < c { (format!("GPU {x:.1}×"), p.cs) } else { (format!("CPU {x:.1}×"), k.t1) } };
            self.pen.label(&s, face(14.0, 600).tnum(), Align::Right, w - 72.0, y + 24.0, 0.0, col, 1.0);
            self.pen.label(&format!("{:.1}%", r.avg_wer()), face(14.0, 450).tnum(), Align::Right, w, y + 24.0, 0.0, k.t2, 1.0);
            y += 52.0;
        }
        y += 10.0;
        let rig = &d.rig;
        y += self.small(&format!("Measured {} on {}, {}, {}, with {} threads. {}", rig.when, rig.cpu, rig.gpu, rig.ram, rig.threads, rig.note), 0.0, y, w) + 12.0;
        self.link("Race them on yours", 0.0, y + 10.0, Act::Go(Page::Bench));
        if let Some((r, n, by)) = tip {
            let m = &r.dev[n];
            let s = format!("{} on {}\na sentence {}, back to back {}\nthe first one {}, loading {}\n40 seconds {}, {}× as fast as talking", r.name, dev_called(n), millis(m.idle), millis(m.warm), millis(m.cold), millis(m.load), millis(m.long), num(m.long_xrt));
            self.bubble(&s, bx + 140.0, by - 6.0, w);
        }
        y + 24.0
    }

    // ── history ──

    fn history(&mut self, w: f32) -> f32 {
        let k = self.look.clone();
        let s = self.snap.clone();
        let mut y = 22.0;
        self.switch(0.0, y + 17.0, s.cfg.history, "Keep what I say", Act::Set("history", json!(!s.cfg.history)));
        if s.cfg.history || !s.history.is_empty() {
            let x = w - 148.0;
            self.stepper(x, y, "How many to keep", "history_max");
            self.pen.label("Keep the last", face(14.0, 450), Align::Right, x - 12.0, y + 17.0, 0.0, k.t2, 1.0);
        }
        y += 48.0;
        if !s.cfg.history {
            y += self.small("Off. Nothing you say is written down anywhere. Turn it on and the text is saved to history.json on this machine, and only there.", 0.0, y, w.min(560.0)) + 14.0;
        }
        if s.history.is_empty() {
            if s.cfg.history { self.pen.text("Nothing yet. Say something.", face(15.0, 450), 0.0, y, 0.0, k.t2, 1.0); y += 24.0; }
            return y;
        }
        self.rule(0.0, y, w);
        y += 18.0;
        self.head(&count(s.history.len(), "dictation"), 0.0, y + 11.0);
        self.sure_button(w + 10.0, y + 11.0, true, "hclear", "Delete all", "Really delete all?", Act::Send(json!({ "cmd": "history_clear" })));
        y += 30.0;
        let mut day = String::new();
        for h in &s.history {
            let d = super::snap::day(h.id);
            if d != day { self.pen.label(&d, face(13.0, 600), Align::Left, 0.0, y + 17.0, 0.0, k.t3, 1.0); day = d; y += 30.0; }
            let f = face(15.0, 450).wrap(0, 1.42);
            let tw = w - 58.0 - 84.0;
            let th = self.pen.size(&h.text, f, tw).1;
            let rh = (th + 20.0).max(48.0);
            if self.shows(y, rh) {
                let row = rect(-12.0, y, w + 24.0, rh);
                if self.over_x(row).is_some() { self.pen.round(row, 6.0, k.t1, 0.06); }
                self.pen.label(&hour(h.id), face(13.0, 450).tnum(), Align::Left, 0.0, y + 21.0, 0.0, k.t3, 1.0);
                self.pen.text(&h.text, f, 58.0, y + 10.0, tw, k.t1, 1.0);
                let done = self.talk.copied.is_some_and(|c| c.0 == h.id && c.1 > self.t);
                self.icon_button_in(w - 62.0, y + 21.0, if done { "check" } else { "copy" }, if done { "Copied" } else { "Copy" }, if done { k.ok } else { k.t3 }, Act::Row(h.id));
                self.icon_button_in(w - 30.0, y + 21.0, "trash", "Delete", k.t3, Act::Send(json!({ "cmd": "history_delete", "id": h.id })));
            }
            y += rh;
        }
        y
    }

    // ── advanced ──

    fn advanced(&mut self, w: f32) -> f32 {
        let k = self.look.clone();
        let s = self.snap.clone();
        let c = &s.cfg;
        let mut y = 22.0;
        self.switch(0.0, y + 14.0, s.autostart, "Start with Windows", Act::Send(json!({ "cmd": "autostart", "on": !s.autostart })));
        y += 46.0;
        self.rule(0.0, y, w);
        y = self.typing(0.0, y + 20.0, w) + 22.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("Processor threads", 0.0, y + 10.0);
        y += 34.0;
        self.stepper(0.0, y, "Processor threads", "intra_threads");
        self.small("0 lets the runtime guess. As many as you have fast cores is usually right. Changing it reloads the model.", 170.0, y - 1.0, w - 170.0);
        y += 56.0;
        self.rule(0.0, y, w);
        y += 20.0;
        let hw = self.head("Interception driver", 0.0, y + 10.0);
        self.pen.label(if s.driver { "on" } else { "not installed" }, face(14.0, 550), Align::Left, hw + 12.0, y + 11.0, 0.0, if s.driver { k.ok } else { k.t3 }, 1.0);
        if !s.driver { let lw = self.pen.wide("Get the driver", face(14.0, 550)); self.link("Get the driver", w - lw, y + 11.0, App::url(DRIVER)); }
        y += 30.0;
        y += self.small("Type never sends keys through these devices. Put your KVM's own keyboard here, or it hears itself.", 0.0, y, w) + 10.0;
        for (i, id) in c.skip_hwids.iter().enumerate() {
            self.pen.label(id, face(13.0, 400).mono(), Align::Left, 0.0, y + 15.0, w - 40.0, k.t1, 1.0);
            let rest: Vec<_> = c.skip_hwids.iter().enumerate().filter(|x| x.0 != i).map(|x| x.1.clone()).collect();
            self.icon_button(w.min(420.0) - 30.0, y + 15.0, "close", &format!("Remove {id}"), Act::Set("skip_hwids", json!(rest)));
            y += 32.0;
        }
        self.field(rect(0.0, y, w.min(420.0), 36.0), Slot::Hwid, "Add a hardware id", "VID_1209&PID_4B4D, then Enter");
        y += 58.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("fbdirector", 0.0, y + 10.0);
        y += 30.0;
        y += self.small("Tells fbdirector the shortcut is ours, so it isn't also sent to the machine on the other end.", 0.0, y, w) + 12.0;
        let on = c.fbdirector.is_some();
        let sw = self.switch(0.0, y + 18.0, on, "Connect", Act::Set("fbdirector", if on { Value::Null } else { json!("127.0.0.1:17879") }));
        if on {
            self.field(rect(sw + 24.0, y, 260.0, 36.0), Slot::Bus, "fbdirector address", "host:port");
            self.pen.label(if s.bus { "connected" } else { "waiting for it" }, face(14.0, 550), Align::Left, sw + 300.0, y + 18.0, 0.0, if s.bus { k.ok } else { k.warn }, 1.0);
        }
        y += 58.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("Log", 0.0, y + 10.0);
        y += 34.0;
        let mut x = self.pick(0.0, y, 160.0, "Log level", &c.log_level, None, Menu::Log) + 12.0;
        x += self.button(x, y + 17.0, false, "Open the logs", Kind::Quiet, false, App::open("logs")) + 4.0;
        self.button(x, y + 17.0, false, "Open config.toml", Kind::Quiet, false, App::open("config"));
        y += 46.0;
        y + self.small("debug also writes down what you say. Takes effect the next time it starts.", 0.0, y, w)
    }

    pub fn logo(&mut self, x: f32, cy: f32, u: f32, c: Rgb) { for (i, h) in [6.0, 13.0, 16.0, 9.0, 5.0].into_iter().enumerate() { self.pen.round(rect(x + i as f32 * 4.5 * u, cy - h * 0.5 * u, 2.5 * u, h * u), 1.25 * u, c, 1.0); } }
}
