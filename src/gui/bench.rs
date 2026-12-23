// SPDX-License-Identifier: GPL-2.0-or-later
// bench.rs: the benchmark page. The same recording through any model on any device, or
// your own voice reading the script. The verdict comes in word by word, wrong ones marked.

use serde_json::{json, Value};

use super::app::{uid, Act, App, Page, Role};
use super::bits::{Kind, Menu};
use super::draw::{face, rect, Align, Face};
use super::snap::{count, dev_called, dev_name, gist, millis, num};
use super::spring::{calm, lerp, unit, Spring};
use super::tint::mix;
use crate::clips;
use crate::config::Device;
use crate::state::Mode;
use crate::wer::Op;

#[derive(Clone, Debug)]
pub enum Do { Clip(String), Models(String), Dev(Device), Run, Stop, Arm, Disarm, View(String), Take, Along, Mute, Listen }

/// One contender, or your own reading.
#[derive(Clone, Default)]
pub struct Lane {
    pub id: String, pub model: String, pub name: String, pub device: String, pub phase: String, pub run: u64, pub of: u64,
    pub ms: f64, pub load_ms: f64, pub xrt: f64, pub ops: Vec<Op>, pub words: usize, pub errors: usize, pub wer: f64, pub scored: bool, pub error: Option<String>, pub note: String,
}

pub struct Bench {
    pub clips: Vec<clips::Clip>, pub clip: String, pub models: String, pub devs: Vec<Device>,
    pub armed: bool, pub along: bool, pub running: bool, pub audio_ms: f64,
    pub lanes: Vec<Lane>, pub take: Option<Lane>, pub view: String,
    pub shown: f32, pub rate: f32, pub stamped: bool, pub stamp: Spring, pub rec0: Option<f64>,
}
impl Default for Bench {
    fn default() -> Self { Bench { clips: vec![], clip: String::new(), models: "active".into(), devs: vec![], armed: false, along: false, running: false, audio_ms: 0.0, lanes: vec![], take: None, view: String::new(), shown: 0.0, rate: 30.0, stamped: true, stamp: Spring::new(1.0, 0.35, 0.5), rec0: None } }
}

fn grade(wer: f64) -> &'static str { if wer == 0.0 { "S" } else if wer < 0.02 { "A" } else if wer < 0.05 { "B" } else if wer < 0.10 { "C" } else if wer < 0.20 { "D" } else { "F" } }

fn lane(v: &Value) -> Lane {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
    let sc = &v["score"];
    let w = |o: &Value, k: &str| o[k].as_str().unwrap_or("").to_owned();
    Lane {
        id: s("id"), model: s("model"), name: s("name"), device: s("device"), ms: v["ms"].as_f64().or(v["asr_ms"].as_f64()).unwrap_or(0.0), load_ms: v["load_ms"].as_f64().unwrap_or(0.0), xrt: v["xrt"].as_f64().unwrap_or(0.0),
        ops: sc["ops"].as_array().into_iter().flatten().map(|o| match o["op"].as_str() { Some("sub") => Op::Sub { r: w(o, "r"), h: w(o, "h") }, Some("del") => Op::Del { r: w(o, "r") }, Some("ins") => Op::Ins { h: w(o, "h") }, _ => Op::Ok { w: w(o, "w") } }).collect(),
        words: sc["ref_words"].as_u64().unwrap_or(0) as usize, errors: sc["errors"].as_u64().unwrap_or(0) as usize, wer: sc["wer"].as_f64().unwrap_or(0.0), scored: sc.is_object(), error: v["error"].as_str().map(str::to_owned), ..Lane::default()
    }
}

impl App {
    fn the_clip(&self) -> Option<&clips::Clip> { self.bench.clips.iter().find(|c| c.id == self.bench.clip).or(self.bench.clips.first()) }
    fn bench_devs(&self) -> Vec<Device> {
        let ok = |d: &Device| self.snap.misfit(*d, None).is_none();
        let v: Vec<_> = self.bench.devs.iter().copied().filter(ok).collect();
        if !v.is_empty() { v } else if ok(&self.snap.cfg.device) { vec![self.snap.cfg.device] } else { vec![Device::Cpu] }
    }
    fn verdict(&self) -> Option<&Lane> { if self.bench.view == "take" { self.bench.take.as_ref() } else { self.bench.lanes.iter().find(|l| l.id == self.bench.view) }.filter(|l| l.scored) }

    pub fn bench_news(&mut self, ev: &str, d: &Value) {
        let b = &mut self.bench;
        let id = d["id"].as_str().unwrap_or("").to_owned();
        match ev {
            "race_start" => {
                b.lanes = d["lineup"].as_array().into_iter().flatten().map(lane).collect();
                (b.audio_ms, b.running, b.view, b.stamped) = (d["audio_ms"].as_f64().unwrap_or(0.0), true, String::new(), true);
                if b.along { let c = b.clip.clone(); self.player.clip(u64::MAX, c); }
            }
            "race_step" => if let Some(l) = b.lanes.iter_mut().find(|l| l.id == id) { l.phase = d["phase"].as_str().unwrap_or("").into(); l.run = d["run"].as_u64().unwrap_or(0); l.of = d["of"].as_u64().unwrap_or(1); },
            "race_result" => {
                let first = !b.lanes.iter().any(|l| l.scored);
                let mut done = lane(d);
                if let Some(l) = b.lanes.iter_mut().find(|l| l.id == id) { done.note = format!("loaded in {}", millis(done.load_ms)); *l = done; if first && l.scored { b.view.clone_from(&id); self.reveal(); } }
                self.player.beep(&[(1320.0, 0.0, 40.0, 0.05)]);
            }
            "race_end" => { b.running = false; if self.player.what() == Some(u64::MAX) { self.player.stop(); }
                if d["cancelled"] != json!(true) && b.lanes.len() > 1 { self.player.beep(&[(784.0, 0.0, 120.0, 0.06), (988.0, 80.0, 120.0, 0.06), (1175.0, 160.0, 120.0, 0.06), (1568.0, 240.0, 240.0, 0.06)]); } }
            "bench_take" => {
                let mut l = lane(d);
                l.name = d["model"].as_str().unwrap_or("").into();
                l.note = format!("{} after you stopped, you read at {} wpm", millis(d["latency_ms"].as_f64().unwrap_or(0.0)), num(d["wpm"].as_f64().unwrap_or(0.0)));
                b.audio_ms = d["audio_ms"].as_f64().unwrap_or(0.0);
                l.xrt = b.audio_ms / l.ms.max(0.1);
                b.take = Some(l);
                b.view = "take".into();
                b.rec0 = None;
                self.reveal();
            }
            _ => {}
        }
    }
    fn reveal(&mut self) {
        let n = self.verdict().map_or(1, |l| l.ops.len()).max(1) as f32;
        let b = &mut self.bench;
        b.shown = if calm() { 1e9 } else { 0.0 };
        b.rate = 1.0 / (2.8 / n).clamp(0.014, 0.045);
        b.stamped = false;
    }

    pub fn bench_rec(&mut self, t: f64) { if self.bench.armed { self.bench.rec0 = Some(t); self.player.stop(); self.player.beep(&[(880.0, 0.0, 70.0, 0.08)]); } }

    pub fn bench_step(&mut self) -> bool {
        if self.page != Page::Bench { return false; }
        let dt = self.dt;
        let mut mv = self.bench.stamp.step(dt);
        if let Some((n, wer)) = self.verdict().map(|l| (l.ops.len() as f32, l.wer)) {
            let was = self.bench.shown;
            if was < n {
                self.bench.shown = (was + dt * self.bench.rate).min(n);
                if self.bench.shown as usize > was as usize {
                    let bad = self.verdict().and_then(|l| l.ops.get(was as usize)).is_some_and(|o| !matches!(o, Op::Ok { .. }));
                    self.player.beep(if bad { &[(150.0, 0.0, 90.0, 0.09)] } else { &[(2300.0, 0.0, 14.0, 0.02)] });
                }
                mv = true;
            } else if !self.bench.stamped {
                self.bench.stamped = true;
                self.bench.stamp.put(3.0, 0.0);
                self.bench.stamp.go(1.0);
                let good = wer < 0.02;
                self.player.beep(if good { &[(523.0, 0.0, 160.0, 0.07), (659.0, 90.0, 160.0, 0.07), (784.0, 180.0, 160.0, 0.07), (1047.0, 270.0, 260.0, 0.07)] } else { &[(392.0, 0.0, 180.0, 0.07), (330.0, 110.0, 180.0, 0.07), (262.0, 220.0, 240.0, 0.07)] });
                mv = true;
            }
        }
        mv || self.bench.running || self.player.busy()
    }

    /// Somewhere else now: the hotkey dictates again.
    pub fn bench_leave(&mut self) {
        if std::mem::take(&mut self.bench.armed) { self.state.disarm_bench(); }
        self.bench.rec0 = None;
        self.player.stop();
    }

    pub fn bench_do(&mut self, d: Do) {
        self.pop = None;
        match d {
            Do::Clip(id) => { let b = &mut self.bench; if b.clip != id { b.clip = id; b.view = String::new(); b.lanes.clear(); b.take = None; }
                if b.armed { self.bench_do(Do::Arm); } self.player.stop(); }
            Do::Models(m) => self.bench.models = m,
            Do::Dev(d) => { let mut v = self.bench_devs(); if let Some(i) = v.iter().position(|x| *x == d) { if v.len() > 1 { v.remove(i); } } else { v.push(d); } self.bench.devs = v; }
            Do::Run | Do::Take => {
                let m = &self.bench.models;
                let models = match m.as_str() { "all" => json!("all"), "active" => json!("active"), id => json!([id]) };
                let mut v = json!({ "cmd": "race", "models": models, "devices": self.bench_devs() });
                if matches!(d, Do::Run) { let Some(c) = self.the_clip() else { return }; v["clip"] = json!(c.id); }
                self.send(v);
            }
            Do::Stop => self.send(json!({ "cmd": "race_cancel" })),
            Do::Arm => { let Some(c) = self.the_clip().map(|c| c.script.clone()) else { return }; self.bench.armed = true; self.bench.view = String::new(); self.send(json!({ "cmd": "bench_arm", "reference": c })); self.player.beep(&[(660.0, 0.0, 80.0, 0.07), (990.0, 70.0, 90.0, 0.07)]); }
            Do::Disarm => { self.bench.armed = false; self.bench.rec0 = None; self.send(json!({ "cmd": "bench_disarm" })); }
            Do::View(id) => { self.bench.view = id; self.reveal(); }
            Do::Along => self.bench.along = !self.bench.along,
            Do::Mute => self.player.mute = !self.player.mute,
            Do::Listen => if self.player.busy() { self.player.stop(); } else if let Some(c) = self.the_clip().map(|c| c.id.clone()) { self.player.clip(u64::MAX, c); },
        }
    }

    pub fn bench(&mut self, w: f32) -> f32 {
        if self.bench.clips.is_empty() { self.bench.clips = clips::list(); self.bench.clip = self.bench.clips.first().map(|c| c.id.clone()).unwrap_or_default(); }
        let k = self.look.clone();
        let p = self.ap();
        let mut y = 22.0;
        let go = |d: Do| Act::Bench(d);
        let Some(clip) = self.the_clip().cloned() else {
            self.pen.text("No recordings to test with", face(28.0, 750).track(-0.035), 0.0, 24.0, 0.0, k.t1, 1.0);
            return 70.0 + self.small(&format!("Put an audio file and a .txt with the same name, saying exactly what it says, in {}.", clips::user_dir().display()), 0.0, 68.0, w);
        };
        let tabs: Vec<_> = self.bench.clips.iter().map(|c| (c.title.clone(), c.id == clip.id, c.id.clone())).collect();
        let tabs: Vec<_> = tabs.iter().map(|(t, on, id)| (t.as_str(), *on, None, go(Do::Clip(id.clone())))).collect();
        let sw = self.seg(0.0, y, "bclip", &tabs);
        self.pen.label(&count(clip.words, "word"), face(14.0, 450), Align::Left, sw + 14.0, y + 17.0, 0.0, k.t3, 1.0);
        let mute = self.player.mute;
        self.icon_button_in(w - 30.0, y + 17.0, if mute { "mute" } else { "sound" }, if mute { "Turn the sounds on" } else { "Turn the sounds off" }, k.t3, go(Do::Mute));
        let playing = self.player.busy();
        self.button(w - 36.0, y + 17.0, true, if playing { "Stop" } else { "Listen to it" }, Kind::Quiet, false, go(Do::Listen));
        y += 50.0;

        // The script. Then, word by word, what was heard.
        let v = self.verdict().cloned();
        let words: Vec<(String, u8, String)> = match &v {
            Some(l) => l.ops.iter().map(|o| match o { Op::Ok { w } => (w.clone(), 0, String::new()), Op::Sub { r, h } => (h.clone(), 1, format!("It said \"{r}\"")), Op::Del { r } => (r.clone(), 2, "Missed".into()), Op::Ins { h } => (h.clone(), 3, "Nobody said this".into()) }).collect(),
            None => clip.script.split_whitespace().map(|w| (w.to_owned(), 9, String::new())).collect(),
        };
        let f: Face = face(17.0, 500).track(-0.005);
        let sp = 5.0;
        let (mut x, mut row, lh) = (20.0, 0.0, 29.0);
        let top = y + 18.0;
        let shown = if v.is_some() { self.bench.shown } else { 1e9 };
        let mut at = vec![];
        for (s, kind, tip) in &words { let ww = self.pen.wide(s, f); if x + ww > w - 20.0 { x = 20.0; row += 1.0; } at.push((x, top + row * lh, ww, s, *kind, tip)); x += ww + sp; }
        let bh = (row + 1.0) * lh + 34.0;
        self.pen.round(rect(0.0, y, w, bh), 8.0, k.over, 1.0);
        for (i, (x, wy, ww, s, kind, tip)) in at.into_iter().enumerate() {
            let q = unit(shown - i as f32);
            let c = match kind { 0 => k.t1, 1 => k.err, 2 => k.t3, 3 => k.warn, _ => k.t2 };
            let c = if kind == 1 { super::tint::readable(k.err, &[k.over], k.t1) } else { c };
            if q <= 0.0 { self.pen.text(s, f, x, wy, 0.0, k.t3, 0.35); continue; }
            self.pen.text(s, f, x, wy - (1.0 - q) * 5.0, 0.0, c, lerp(0.3, 1.0, q));
            match kind {
                // Never by colour alone: wrong is underlined, missed is struck out, made up is boxed.
                1 => self.pen.fill(rect(x, wy + 21.0, ww * q, 2.0), c, 1.0),
                2 => self.pen.fill(rect(x, wy + 11.5, ww * q, 1.5), c, 1.0),
                3 => self.pen.ring(rect(x - 2.0, wy, ww + 4.0, 23.0), 3.0, 1.0, c, q),
                _ => {}
            }
            if !tip.is_empty() { self.zone(rect(x, wy, ww, 24.0), uid("op", i), Role::Quiet, s, Act::Nil).tip = tip.clone(); }
        }
        // How far along: your reading against the script, or the clip being played.
        let q = if let Some(t0) = self.bench.rec0.filter(|_| self.mode == Mode::Recording) { Some(((self.t - t0) as f32 / (clip.words as f32 / 2.5)).min(1.0)) } else if playing { Some(self.player.at()) } else { None };
        if let Some(q) = q { self.pen.round(rect(8.0, y + bh - 6.0, (w - 16.0) * q, 3.0), 1.5, p.cs, 1.0); }
        y += bh + 14.0;

        // What to run it through.
        if self.bench.armed {
            let rec = self.mode == Mode::Recording;
            let keys = self.snap.cfg.hotkey.to_string().replace('+', " + ");
            let s = match self.mode { Mode::Recording => format!("Listening, {:.1} s. Read it out loud.", self.bench.rec0.map_or(0.0, |t| self.t - t)), Mode::Transcribing => "Marking it".into(), _ => format!("{} {keys} and read it out loud. It comes here, not to your cursor.", if self.snap.cfg.hotkey_mode == crate::config::HotkeyMode::Hold { "Hold" } else { "Press" }) };
            if rec { self.pen.disc(6.0, y + 17.0, 5.0 + self.talk.lv * 4.0, k.err, 1.0); }
            self.pen.label(&s, face(15.0, 600), Align::Left, if rec { 20.0 } else { 0.0 }, y + 17.0, w - 260.0, k.t1, 1.0);
            let dw = self.button(w, y + 17.0, true, "Done reading", Kind::Ghost, false, go(Do::Disarm));
            if self.bench.take.as_ref().is_some_and(|t| t.scored) && !self.bench.running { self.button(w - dw - 8.0, y + 17.0, true, "Race my reading", Kind::Solid, false, go(Do::Take)); }
        } else if self.bench.running {
            let done = self.bench.lanes.iter().filter(|l| l.scored || l.error.is_some()).count();
            self.pen.label(&format!("Racing, {done} of {} done", self.bench.lanes.len()), face(15.0, 600).tnum(), Align::Left, 0.0, y + 17.0, 0.0, k.t1, 1.0);
            self.button(w, y + 17.0, true, "Stop", Kind::Ghost, false, go(Do::Stop));
        } else {
            let m = self.bench.models.clone();
            let have = self.shelves().0;
            let (name, cover) = match m.as_str() { "active" => ("The active model".to_owned(), self.snap.active), "all" => (format!("All {} of them", have.len()), None), id => { let id = super::app::known(id); (self.snap.name(id), Some(id)) } };
            let mut x = self.pick(0.0, y, 260.0, "Models", &name, cover, Menu::BenchModels) + 8.0;
            let on = self.bench_devs();
            // More than one at once is the point, so these are toggles, not one of a few.
            for d in self.snap.all_devices() {
                let bad = self.snap.misfit(d, None);
                let sel = on.contains(&d);
                let f = face(14.0, 550);
                let cw = self.pen.wide(dev_name(d), f) + 26.0;
                let r = rect(x, y, cw, 34.0);
                let id = uid("bdev", dev_name(d));
                let (h, _) = self.feel(id);
                self.pen.round(r, 7.0, if sel { k.t1 } else { mix(k.over, k.t1, 0.09 * h) }, 1.0);
                self.pen.label(dev_name(d), f, Align::Mid, r.cx(), r.cy(), 0.0, if sel { k.base } else if bad.is_some() { k.t3 } else { k.t2 }, 1.0);
                if bad.is_some() { self.pen.fill(rect(r.x + 13.0, r.cy(), cw - 26.0, 1.0), k.t3, 1.0); }
                let z = self.zone(r, id, Role::Switch, dev_name(d), go(Do::Dev(d)));
                z.on = Some(sel);
                if let Some(b) = bad { z.off = true; z.tip = b; }
                x += cw + 6.0;
            }
            x += 6.0;
            x += self.button(x, y + 17.0, false, if self.bench.lanes.is_empty() { "Run" } else { "Run again" }, Kind::Solid, false, if self.snap.active.is_none() { Act::Say("Download a model first") } else { go(Do::Run) }) + 16.0;
            let aw = self.pen.wide("Play it too", face(14.0, 550)) + 46.0;
            let rw = self.pen.wide("Read it myself", face(14.0, 550));
            if x + aw + rw + 24.0 > w { x = 0.0; y += 44.0; }
            self.switch(x, y + 17.0, self.bench.along, "Play it too", go(Do::Along));
            self.link("Read it myself", w - rw, y + 17.0, go(Do::Arm));
        }
        y += 50.0;
        if let Some(e) = self.bench.take.as_ref().and_then(|t| t.error.clone()) { y += self.pen.text(&e, face(14.0, 450).wrap(3, 1.4), 0.0, y, w, k.err, 1.0).1 + 10.0; }

        // The verdict.
        if let Some(l) = &v {
            let done = self.bench.shown >= l.ops.len() as f32;
            self.pen.fade = if done { 1.0 } else { 0.25 };
            self.rule(0.0, y, w);
            y += 18.0;
            let all = [(format!("{:.1}", (1.0 - l.wer.min(1.0)) * 100.0), "%", format!("right, {} of {} words", l.words.saturating_sub(l.errors), l.words)), (l.errors.to_string(), "", format!("mistakes, {:.1}% of the words", l.wer * 100.0)), (num(l.ms), "ms", l.note.clone()), (num(l.xrt), "×", "faster than it was said".into())];
            let gw = 110.0;
            let all: Vec<_> = all.iter().map(|a| (a.0.clone(), a.1, a.2.as_str())).collect();
            let sh = self.stats(w - gw, y, &all);
            let g = grade(l.wer);
            let c = match g { "S" | "A" => p.cs, "B" | "C" => k.t1, "D" => k.warn, _ => super::tint::readable(k.err, &[k.base], k.t1) };
            let s = if done { self.bench.stamp.x.max(0.2) } else { 1.0 };
            if done { self.pen.around(w - 40.0, y + 34.0, s, s, -0.1); self.pen.label(g, face(84.0, 800).float(), Align::Mid, w - 40.0, y + 34.0, 0.0, c, unit(2.2 - s * 0.9)); self.pen.unturn(); }
            y += sh;
            self.pen.fade = 1.0;
        }
        // Everybody's.
        if !self.bench.lanes.is_empty() {
            self.rule(0.0, y, w);
            y += 18.0;
            let running = self.bench.running;
            self.head(if running { "The race" } else { "How they did" }, 0.0, y + 11.0);
            for (s, x) in [("Time", w - 190.0), ("Speed", w - 100.0), ("Mistakes", w)] { self.pen.label(s, face(12.0, 550), Align::Right, x, y + 12.0, 0.0, k.t3, 1.0); }
            y += 32.0;
            let mut lanes = self.bench.lanes.clone();
            if !running { lanes.sort_by(|a, b| b.scored.cmp(&a.scored).then(a.wer.total_cmp(&b.wer)).then(a.ms.total_cmp(&b.ms))); }
            let cpu = |l: &Lane, all: &[Lane]| all.iter().find(|x| x.model == l.model && x.device == "cpu" && x.ms > 0.0 && l.device != "cpu").map(|x| x.ms / l.ms.max(0.1));
            for (i, l) in lanes.iter().enumerate() {
                let r = rect(-12.0, y, w + 24.0, 52.0);
                let id = uid("lane", &l.id);
                let (h, _) = self.feel(id);
                let on = self.bench.view == l.id;
                self.pen.round(r, 6.0, k.t1, if on { 0.09 } else { 0.06 * h });
                if l.scored { self.zone(r, id, Role::Button, &format!("What {} on {} heard", l.name, dev_called(&l.device)), go(Do::View(l.id.clone()))); }
                let mid = super::app::known(&l.model);
                if let Some(t) = self.thumb(mid, 36.0, 1.0) { self.pen.pic(&t, rect(24.0, y + 8.0, 36.0, 36.0), 4.0, 1.0); }
                if !running && l.scored { self.pen.label(&(i + 1).to_string(), face(14.0, 600).tnum(), Align::Left, 0.0, r.cy(), 0.0, if i == 0 { p.cs } else { k.t3 }, 1.0); }
                let nw = self.pen.label(&l.name, face(15.0, 600), Align::Left, 72.0, r.cy(), w - 480.0, if i == 0 && !running { p.cs } else { k.t1 }, 1.0);
                self.pen.label(&format!("on {}", dev_called(&l.device)), face(14.0, 450), Align::Left, 78.0 + nw, r.cy(), 0.0, k.t3, 1.0);
                let sx = w - 400.0;
                if let Some(e) = &l.error { self.pen.label(gist(e), face(13.0, 450), Align::Left, sx, r.cy(), 400.0, super::tint::readable(k.err, &[k.base], k.t1), 1.0); }
                else if l.scored {
                    if let Some(q) = cpu(l, &lanes) { self.pen.label(&if q >= 1.0 { format!("{q:.1}× the CPU") } else { format!("{:.1}× slower than CPU", 1.0 / q) }, face(13.0, 450).tnum(), Align::Left, sx, r.cy(), 140.0, k.t2, 1.0); }
                    let f = face(14.0, 600).tnum();
                    self.pen.label(&millis(l.ms), f, Align::Right, w - 190.0, r.cy(), 0.0, k.t1, 1.0);
                    self.pen.label(&format!("{}×", num(l.xrt)), f, Align::Right, w - 100.0, r.cy(), 0.0, k.t1, 1.0);
                    self.pen.label(&format!("{:.1}%", l.wer * 100.0), f, Align::Right, w, r.cy(), 0.0, k.t1, 1.0);
                } else if !l.phase.is_empty() {
                    let to = match l.phase.as_str() { "load" => 0.15, "warm" => 0.3, _ => 0.3 + 0.7 * (l.run.saturating_sub(1) as f32 / l.of.max(1) as f32) };
                    let q = { let t = self.t; let f = self.feel_of(uid("lanep", &l.id), 0.0); f.2 = t; if f.0.to != to { f.0.go(to); } unit(f.0.x) };
                    self.pen.round(rect(sx, r.cy() - 2.0, 280.0, 4.0), 2.0, k.t1, 0.15);
                    self.pen.round(rect(sx, r.cy() - 2.0, 280.0 * q, 4.0), 2.0, p.cs, 1.0);
                    self.pen.label(&match l.phase.as_str() { "load" => "Loading".into(), "warm" => "Warming up".into(), _ => format!("Run {} of {}", l.run, l.of) }, face(13.0, 550).tnum(), Align::Right, w, r.cy(), 0.0, k.t2, 1.0);
                } else { self.pen.label("Waiting its turn", face(13.0, 450), Align::Right, w, r.cy(), 0.0, k.t3, 1.0); }
                y += 52.0;
            }
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_race_result_survives_the_trip() {
        let s = crate::wer::align("one two three four", "one too three four five");
        let l = lane(&json!({ "id": "a|cpu", "model": "a", "name": "A", "device": "cpu", "ms": 12.0, "xrt": 30.0, "score": s }));
        assert!(l.scored);
        assert_eq!(l.ops, s.ops);
        assert_eq!((l.words, l.errors), (s.ref_words, s.errors));
        assert!(!lane(&json!({ "id": "x", "error": "no" })).scored);
    }

    #[test]
    fn grades() { assert_eq!([0.0, 0.019, 0.02, 0.05, 0.1, 0.5].map(grade), ["S", "A", "B", "C", "D", "F"]); }
}
