// SPDX-License-Identifier: GPL-2.0-or-later
// about.rs: who made it, what it's made of, where it keeps things. And the cat.

use super::app::App;
use super::draw::{face, rect, Align, Pic};
use super::spring::calm;

pub enum Mascot { Here(Pic, f32), Gone }

impl App {
    pub fn about(&mut self, w: f32) -> f32 {
        let k = self.look.clone();
        let p = self.ap();
        if self.mascot.is_none() {
            self.mascot = Some(super::shell::png(include_bytes!("../../icons/mascot.png")).and_then(|(pw, ph, px)| Some(Mascot::Here(self.pen.photo(pw, ph, &px)?, pw as f32 / ph as f32))).unwrap_or(Mascot::Gone));
        }
        let mut y = 24.0;
        let side = 190.0;
        let r = rect(w - side, y, side, side);
        self.pen.round(r, 8.0, p.deep, 1.0);
        if let Some(Mascot::Here(pic, q)) = &self.mascot {
            // It bobs. It's a cat.
            let dy = if calm() { 0.0 } else { (self.t as f32 * 1.6).sin() * 3.0 };
            let h = 160.0_f32.min(168.0 / q);
            self.pen.pic(pic, rect(r.cx() - h * q * 0.5, r.cy() - h * 0.5 + dy, h * q, h), 0.0, 1.0);
        }
        let tw = w - side - 32.0;
        self.logo(0.0, y + 26.0, 2.6, p.cs);
        self.pen.label("DivineVoice", face(40.0, 800).track(-0.05), Align::Left, 72.0, y + 25.0, 0.0, k.t1, 1.0);
        self.pen.label(concat!("Version ", env!("CARGO_PKG_VERSION")), face(14.0, 550).tnum(), Align::Left, 0.0, y + 68.0, 0.0, k.t2, 1.0);
        y += 90.0;
        self.pen.text("Hold a key, talk, let go. The words land wherever your cursor is: through Parsec, through a hardware KVM, through whatever. No cloud, no account, no telemetry.", face(16.0, 450).wrap(0, 1.45), 0.0, y, tw.min(560.0), k.t1, 1.0);
        y = 24.0 + side + 24.0;
        self.rule(0.0, y, w);
        y += 20.0;
        let s = self.snap.clone();
        let link = |me: &mut App, y: f32, x: f32, t: &str, u: &str| me.link(t, x, y, App::url(u));
        let c = 130.0;
        let f = face(14.0, 450);
        for (i, t) in ["Made by", "Source", "Licence", "Dictating with", "Runs through", "ONNX exports", "Typeface", "Key driver"].iter().enumerate() { self.put(t, f, 0.0, y + 10.0 + i as f32 * 30.0, k.t3); }
        let at = |i: usize| y + 10.0 + i as f32 * 30.0;
        self.put("Magnus Leatti, layer07", f, c, at(0), k.t1);
        link(self, at(1), c, "github.com/layer07/DivineVoice", "https://github.com/layer07/DivineVoice");
        self.put("GPL-2.0-or-later. Take it apart.", f, c, at(2), k.t1);
        match s.active.and_then(|id| s.model(id)) {
            Some(m) => { let lw = link(self, at(3), c, m.spec.name, m.spec.facts.card); self.put(&format!("{}, {}", m.spec.facts.by, m.spec.facts.license), f, c + lw + 12.0, at(3), k.t2); }
            None => { self.put(if self.is_custom() { "Your own export" } else { "Nothing yet" }, f, c, at(3), k.t1); }
        }
        let lw = link(self, at(4), c, "parakeet-rs", "https://github.com/altunenes/parakeet-rs");
        self.put("and ONNX Runtime", f, c + lw + 6.0, at(4), k.t1);
        link(self, at(5), c, "istupakov on Hugging Face", "https://huggingface.co/istupakov");
        let lw = link(self, at(6), c, "Geist", "https://github.com/vercel/geist-font");
        self.put("SIL OFL 1.1, inside the exe", f, c + lw + 12.0, at(6), k.t2);
        let lw = link(self, at(7), c, "Interception", "https://github.com/oblitum/Interception");
        self.put("by oblitum, optional", f, c + lw + 6.0, at(7), k.t1);
        y += 8.0 * 30.0 + 10.0;
        self.rule(0.0, y, w);
        y += 20.0;
        self.head("On this machine", 0.0, y + 10.0);
        y += 34.0;
        for (t, d, what) in [("Settings", crate::config::Config::path(), "config"), ("Everything else", crate::config::home(), "home"), ("Models", crate::models::root(), "models")] {
            self.put(t, f, 0.0, y + 15.0, k.t3);
            self.pen.label(&d.display().to_string(), face(13.0, 400).mono(), Align::Left, c, y + 15.0, w - c - 90.0, k.t2, 1.0);
            self.button(w + 10.0, y + 15.0, true, "Open", super::bits::Kind::Quiet, false, App::open(what));
            y += 34.0;
        }
        y
    }
}
