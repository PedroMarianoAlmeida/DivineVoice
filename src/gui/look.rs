// SPDX-License-Identifier: GPL-2.0-or-later
// look.rs: one theme, as colours ready to paint with. The table is ui/themes.js, the
// same 41 skins the page had: one line of JSON each, read once. Every model gets
// its own inks out of the theme's ten identity colours, and they're pushed around
// until text reads on them, whatever the theme.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::art;
use super::tint::{self, blend, hex, lum, mix, tone, Rgb};
use crate::models::CATALOGUE;

#[derive(serde::Deserialize)]
pub struct Theme { pub id: String, pub name: String, pub mode: String, vars: HashMap<String, String> }

pub fn themes() -> &'static [Theme] {
    static T: OnceLock<Vec<Theme>> = OnceLock::new();
    T.get_or_init(|| {
        let src = include_str!("../../ui/themes.js");
        let list = src.split_once("window.DV_THEMES =").and_then(|(_, s)| Some(&s[s.find('[')?..=s.rfind(']')?])).unwrap_or("[]");
        serde_json::from_str(list).expect("ui/themes.js is a list of JSON objects; a test reads it too")
    })
}
pub fn theme(id: &str) -> &'static Theme { let t = themes(); t.iter().find(|t| t.id == id).unwrap_or(&t[0]) }

impl Theme {
    fn dark(&self) -> bool { lum(self.get("--io-surface-base")) < 0.35 }
    fn get(&self, k: &str) -> Rgb { self.vars.get(k).and_then(|v| hex(v)).unwrap_or([128.0; 3]) }
}

/// One model's inks. `deep` is the cover's colour taken down to where text reads on it.
#[derive(Clone, Copy)]
pub struct Ink { pub c: Rgb, pub b: Rgb, pub deep: Rgb, pub ground: Rgb, pub shade: Rgb, pub pale: Rgb, pub hot: Rgb, pub ci: Rgb, pub cs: Rgb, pub on: Rgb, pub dim: Rgb, pub line: Rgb, pub blank: Rgb, pub text: Rgb }

impl Ink {
    fn cut(t: &Theme, form: usize) -> Ink {
        let (kc, kb) = art::TOKENS[form];
        Ink::of(t, t.get(kc), t.get(kb), t.get("--io-text-primary"), t.dark())
    }
    /// Out of a colour somebody picked. It has to show on its own cover: a nudge if that's enough, and
    /// if it isn't (black in a dark theme, yellow in a light one) the cover goes the other way.
    pub fn dye(t: &Theme, c: Rgb) -> Ink {
        // The theme's words belong to the theme's colours. These get a breath of their own.
        let words = |dark| if dark { tone(c, 0.95, 0.2, 0.018) } else { tone(c, 0.24, 0.3, 0.03) };
        let go = |dark: bool| {
            let (pole, far) = if dark { ([255.0; 3], 0.05) } else { ([0.0; 3], 0.017) };
            (0..8).map(|i| mix(c, pole, i as f32 * far)).find(|m| tint::ratio(*m, cover(c, dark)) >= 2.2).map(|m| Ink { deep: cover(c, dark), ..Ink::of(t, m, m, words(dark), dark) })
        };
        go(t.dark()).or_else(|| go(!t.dark())).unwrap_or_else(|| Ink::of(t, c, c, words(t.dark()), t.dark()))
    }
    fn of(t: &Theme, c: Rgb, b: Rgb, text: Rgb, dark: bool) -> Ink {
        let (base, over) = (t.get("--io-surface-base"), t.get("--io-surface-overlay"));
        let pole = if dark { [255.0; 3] } else { [0.0; 3] };
        let deep = cover(c, dark);
        // A phosphor theme's text is one hue at one strength: on its own cover it needs a push.
        let text = tint::readable(text, &[deep], pole);
        Ink {
            c, b, deep, text, blank: over,
            ground: if dark { tone(c, 0.23, 0.7, 0.1) } else { tone(c, 0.93, 0.5, 0.045) },
            shade:  if dark { tone(c, 0.4, 0.85, 0.17) } else { tone(c, 0.74, 0.7, 0.12) },
            pale:   if dark { tone(c, 0.93, 0.35, 0.06) } else { tone(c, 0.3, 0.8, 0.12) },
            // Opposite hues mix to mud: then the gradient stays in the family.
            hot:    if tint::apart(c, b) > 95.0 { tone(c, if dark { 0.86 } else { 0.42 }, 0.8, 1.0) } else { b },
            ci:     tint::readable(c, &[deep], text),
            cs:     tint::readable(c, &[base, over], text),
            on:     on(c),
            dim:    tint::readable(mix(text, deep, 0.24), &[deep], text),
            line:   t.get("--io-text-tertiary"),
        }
    }
    pub fn toward(&self, o: &Ink, t: f32) -> Ink {
        let m = |a, b| blend(a, b, t);
        Ink { c: m(self.c, o.c), b: m(self.b, o.b), deep: m(self.deep, o.deep), ground: m(self.ground, o.ground), shade: m(self.shade, o.shade), pale: m(self.pale, o.pale), hot: m(self.hot, o.hot), ci: m(self.ci, o.ci), cs: m(self.cs, o.cs), on: m(self.on, o.on), dim: m(self.dim, o.dim), line: m(self.line, o.line), blank: m(self.blank, o.blank), text: m(self.text, o.text) }
    }
}

/// The cover's colour, taken down (or up) to where text reads on it.
fn cover(c: Rgb, dark: bool) -> Rgb { if dark { tone(c, 0.285, 0.72, 0.125) } else { tone(c, 0.9, 0.5, 0.055) } }

/// What's written on `c`: white where white reads, black everywhere else. One of them always does.
fn on(c: Rgb) -> Rgb { if tint::ratio([255.0; 3], c) >= 4.5 { [255.0; 3] } else { [0.0; 3] } }

#[derive(Clone)]
pub struct Look {
    pub light: bool,
    pub base: Rgb, pub over: Rgb, pub well: Rgb,
    pub t1: Rgb, pub t2: Rgb, pub t3: Rgb,
    pub ok: Rgb, pub warn: Rgb, pub err: Rgb, pub on_err: Rgb,
    /// By form: art::form_of(model).
    pub inks: Vec<Ink>,
}

impl Look {
    pub fn new(t: &Theme) -> Look {
        let (base, over, sunk, t1) = (t.get("--io-surface-base"), t.get("--io-surface-overlay"), t.get("--io-surface-sunken"), t.get("--io-text-primary"));
        let light = lum(base) > 0.35;
        let t1 = tint::readable(t1, &[base, over], if light { [0.0; 3] } else { [255.0; 3] });
        let read = |c| tint::readable(c, &[base, over], t1);
        let err = t.get("--io-error");
        Look {
            light, base, over, well: if light { mix(over, t1, 0.06) } else { mix(sunk, [0.0; 3], 0.18) },
            t1, t2: read(t.get("--io-text-secondary")), t3: read(mix(t.get("--io-text-tertiary"), t1, 0.18)),
            ok: read(t.get("--io-success")), warn: read(t.get("--io-warning")), err, on_err: on(err),
            inks: (0..art::TOKENS.len()).map(|i| Ink::cut(t, i)).collect(),
        }
    }
    pub fn toward(&self, o: &Look, t: f32) -> Look {
        let m = |a, b| blend(a, b, t);
        Look {
            light: if t < 0.5 { self.light } else { o.light },
            base: m(self.base, o.base), over: m(self.over, o.over), well: m(self.well, o.well), t1: m(self.t1, o.t1), t2: m(self.t2, o.t2), t3: m(self.t3, o.t3),
            ok: m(self.ok, o.ok), warn: m(self.warn, o.warn), err: m(self.err, o.err), on_err: m(self.on_err, o.on_err),
            inks: self.inks.iter().zip(&o.inks).map(|(a, b)| a.toward(b, t)).collect(),
        }
    }
    pub fn ink(&self, id: &str) -> &Ink { &self.inks[art::form_of(id)] }
}

/// Every catalogue id, so nobody ships a model without a cover.
pub fn ids() -> impl Iterator<Item = &'static str> { CATALOGUE.iter().map(|s| s.id) }

#[cfg(test)]
mod tests {
    use super::*;

    /// The promise behind "pretty and accessible": all 41 themes, every model, every
    /// pair of text and ground this window paints. AA is 4.5; big text and icons 3.
    #[test]
    fn text_reads_on_every_theme() {
        assert_eq!(themes().len(), 41);
        let mut bad = vec![];
        for t in themes() {
            let k = Look::new(t);
            let mut want = |what: &str, a: Rgb, b: Rgb, min: f32| { let r = tint::ratio(a, b); if r < min { bad.push(format!("{} {what} {r:.2}", t.id)); } };
            want("t1/base", k.t1, k.base, 4.5);
            want("t1/over", k.t1, k.over, 4.5);
            want("t2/base", k.t2, k.base, 4.5);
            want("t3/base", k.t3, k.base, 4.5);
            for id in ids() {
                let i = k.ink(id);
                want(&format!("{id} text/deep"), i.text, i.deep, 4.5);
                want(&format!("{id} dim/deep"), i.dim, i.deep, 4.5);
                want(&format!("{id} ci/deep"), i.ci, i.deep, 4.5);
                want(&format!("{id} cs/base"), i.cs, k.base, 4.5);
                want(&format!("{id} on/c"), i.on, i.c, 4.5);
            }
        }
        assert!(bad.is_empty(), "{} pairs don't read:\n{}", bad.len(), bad.join("\n"));
    }
    /// Any colour at all, on any theme: the words read, and you can see your voice.
    #[test]
    fn any_colour_reads() {
        let steps = [0.0, 51.0, 128.0, 204.0, 255.0];
        for t in themes() {
            for r in steps { for g in steps { for b in steps {
                let i = Ink::dye(t, [r, g, b]);
                for (what, c, min) in [("text", i.text, 4.5), ("dim", i.dim, 4.5), ("numbers", i.ci, 4.5), ("voice", i.c, 2.15)] {
                    let x = tint::ratio(c, i.deep);
                    assert!(x >= min, "{} on {}: {what} {x:.2}", tint::code([r, g, b]), t.id);
                }
            } } }
        }
    }
}
