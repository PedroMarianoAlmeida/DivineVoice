// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * art.rs
 *
 * Version: @(#)art.rs 0.7.0 2026
 *
 * Description: The Cave Paintings.
 *              Every model has cover. One rule: engine pick the shape, number of
 *              languages pick how many. Ultra speak 25 tongue, Ultra have 25
 *              feather. int8 build is same feather, chopped to 16 by 16. No
 *              image files. All sums.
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

use super::draw::{rect, Path, Pen};
use super::look::Ink;
use super::spring::{lerp, unit};
use super::tint::{mix, Rgb};

const FAN: usize = 0;
const PIXEL: usize = 1;
const FEATHER: usize = 2;
const ROSETTE: usize = 3;
const RINGS: usize = 4;
const BUNDLE: usize = 5;
const RIBBON: usize = 6;
const HAND: usize = 7;

/// Main ink and second ink of each form, by the theme's token names.
pub const TOKENS: [(&str, &str); 8] = [
    ("--io-accent", "--io-cat-5"), ("--io-cat-7", "--io-cat-10"), ("--io-cat-10", "--io-cat-7"), ("--io-cat-4", "--io-cat-8"),
    ("--io-cat-5", "--io-cat-9"), ("--io-cat-2", "--io-cat-6"), ("--io-cat-3", "--io-cat-6"), ("--io-cat-9", "--io-cat-5"),
];

pub fn form_of(id: &str) -> usize {
    match id {
        "parakeet-ultra" => FAN, "parakeet-unified-int8" => PIXEL, "parakeet-unified" => FEATHER, "parakeet-v3" => ROSETTE,
        "cohere-transcribe" => RINGS, "nemotron-3.5" => BUNDLE, "nemotron-en" => RIBBON,
        _ => HAND, // your own folder
    }
}

/// What the picture says, for the model's page.
pub fn rule(id: &str) -> &'static str {
    match form_of(id) {
        FAN => "One feather per language.", ROSETTE => "One petal per language.", FEATHER => "One language, one feather.",
        PIXEL => "One language, one feather, sampled down to int8.", RINGS => "One ring per language.", BUNDLE => "One line per language.",
        RIBBON => "One language, one line.", _ => "Your own folder.",
    }
}

/// "25 languages" is 25, "English" is one.
pub fn count(langs: &str) -> usize { langs.split_whitespace().next().and_then(|n| n.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok()).unwrap_or(1).clamp(1, 60) }

/// `t` seconds, for the breathing. `lv(k)`: how loud, 0..1, `k` of the way through the last half second. `ink`: how much of it is printed.
pub struct Life<'a> { pub t: f32, pub lv: &'a dyn Fn(f32) -> f32, pub ink: f32 }

/// The cover of `id` in a square of side `u` around cx, cy. The caller clips.
pub fn draw(pen: &mut Pen, id: &str, n: usize, p: &Ink, cx: f32, cy: f32, u: f32, l: &Life) {
    pen.unit(cx - u * 0.5, cy - u * 0.5, u);
    let hair = (1.1 / u).max(0.003);
    let ink = if n == 1 { l.ink } else { (l.ink * n as f32 + 1e-4).floor() };
    match form_of(id) {
        FAN => fan(pen, p, n, l, ink, hair), PIXEL => pixel(pen, p, l, ink, hair), FEATHER => feather(pen, p, l, ink, hair), ROSETTE => rosette(pen, p, n, l, ink, hair),
        RINGS => rings(pen, p, n, l, ink, hair), BUNDLE => bundle(pen, p, n, l, ink, hair), RIBBON => ribbon(pen, p, l, ink, hair), _ => hand(pen, p, l),
    }
    pen.unturn();
}

fn fan(pen: &mut Pen, p: &Ink, n: usize, l: &Life, ink: f32, hair: f32) {
    for i in 0..n {
        let k = i as f32 / (n.max(2) - 1) as f32;
        let bow = (PI * k).sin();
        let a = PI * (0.985 + 0.53 * k) + (l.t * 0.5 + i as f32 * 0.5).sin() * 0.006;
        let len = 0.74 + 0.36 * bow + if i % 2 == 1 { 0.07 } else { 0.0 } + (l.lv)(k) * 0.26;
        let w = 0.062 + 0.02 * bow;
        pen.shift(1.05, 1.05);
        pen.around(0.0, 0.0, 1.0, 1.0, a);
        let shape = Path::new().m(0.05, 0.0).c(len * 0.4, -w * 0.5, len * 0.7, -w * 1.25, len - w * 0.7, -w).arc(len - w * 0.7, 0.0, w, -PI / 2.0, PI / 2.0).c(len * 0.7, w * 1.25, len * 0.4, w * 0.5, 0.05, 0.0).z();
        if (i as f32) < ink {
            let odd = i % 2 == 1;
            let c = if odd { mix(p.c, p.hot, k * 0.75) } else { mix(p.shade, p.c, 0.25 + k * 0.3) };
            pen.path_grad(&shape, (0.0, -w), (0.0, w), &[(0.0, mix(c, p.ground, 0.5), 1.0), (0.42, c, 1.0), (1.0, mix(c, p.pale, 0.14), 1.0)]);
            pen.oval(len - w * 0.8, 0.0, w * 0.62, w * 0.5, if odd { p.ground } else { p.b }, 1.0);
            pen.disc(len - w * 0.68, 0.0, w * 0.24, p.pale, 1.0);
        } else { pen.stroke(&shape, hair, p.line, 0.75, false); }
        pen.unturn();
        pen.unturn();
    }
}

fn rosette(pen: &mut Pen, p: &Ink, n: usize, l: &Life, ink: f32, hair: f32) {
    for i in 0..n {
        let k = i as f32 / n as f32;
        let (len, w) = (0.44 + (l.lv)(k) * 0.12, 0.052);
        pen.shift(0.5, 0.5);
        pen.around(0.0, 0.0, 1.0, 1.0, k * TAU - PI / 2.0 + l.t * 0.012);
        let petal = Path::new().m(0.1, 0.0).q(len * 0.72, -w * 2.0, len, 0.0).q(len * 0.72, w * 2.0, 0.1, 0.0).z();
        if (i as f32) < ink {
            pen.path(&petal, p.c, 1.0);
            pen.path(&Path::new().m(0.1, 0.0).q(len * 0.72, w * 2.0, len, 0.0).z(), mix(p.b, p.pale, 0.25), 1.0);
        } else { pen.stroke(&petal, hair, p.line, 0.8, false); }
        pen.unturn();
        pen.unturn();
    }
    if ink >= n as f32 { pen.disc(0.5, 0.5, 0.055, p.pale, 1.0) } else { pen.hoop(0.5, 0.5, 0.055, hair, p.line, 0.8) }
}

fn vane() -> Path { Path::new().m(0.1, 0.98).c(0.12, 0.62, 0.3, 0.2, 0.9, 0.04).c(0.96, 0.5, 0.66, 0.86, 0.2, 0.86).z() }
fn spine() -> Path { Path::new().m(0.08, 1.02).c(0.26, 0.66, 0.5, 0.36, 0.9, 0.04) }

/// The whole feather is cut by its own outline, so the splits end where it does.
fn plume(pen: &mut Pen, p: &Ink, l: &Life) {
    pen.path(&vane(), p.c, 1.0);
    // The lower vane, in shadow: the outline's far side, closed along the spine.
    let low = Path::new().m(0.1, 0.98).c(0.26, 0.66, 0.5, 0.36, 0.9, 0.04).c(0.96, 0.5, 0.66, 0.86, 0.2, 0.86).z();
    pen.path_grad(&low, (0.3, 0.9), (0.95, 0.2), &[(0.0, p.shade, 1.0), (1.0, p.b, 1.0)]);
    for i in 0..9 {
        let t = 0.2 + i as f32 * 0.082;
        let u = 1.0 - t;
        let at = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        let (x, y) = (at(0.08, 0.26, 0.5, 0.9), at(1.02, 0.66, 0.36, 0.04));
        let len = 0.36 + 0.05 * (l.lv)(i as f32 / 9.0);
        // How far each split goes before it would leave the vane.
        let (down, up) = ((0.30 - (t - 0.55).abs() * 0.42) * len / 0.36, (0.2 - (t - 0.5).abs() * 0.3) * len / 0.36);
        pen.stroke(&Path::new().m(x, y).q(x + down * 0.3, y - 0.02, x + down, y - down * 0.2), 0.013, p.ground, 1.0, false);
        if i % 2 == 1 { pen.stroke(&Path::new().m(x, y).q(x + 0.01, y - up * 0.4, x + up * 0.2, y - up), 0.013, p.ground, 1.0, false); }
    }
    pen.stroke(&spine(), 0.014, p.pale, 1.0, true);
}

fn feather(pen: &mut Pen, p: &Ink, l: &Life, ink: f32, hair: f32) {
    if ink < 1.0 { pen.stroke(&vane(), hair, p.line, 0.85, false); pen.stroke(&spine(), hair, p.line, 0.85, false); }
    if ink > 0.0 { pen.clip(rect(-1.0, 1.05 - 1.05 * ink, 3.0, 3.0)); plume(pen, p, l); pen.unclip(); }
}

/// The same feather at 16 by 16. Sampled by hand from its own curves: which side of
/// the spine a cell is on, and how far along, decide its ink. Colours in steps, like int8.
fn cells() -> &'static [(u8, u8, f32, f32)] {
    static C: std::sync::OnceLock<Vec<(u8, u8, f32, f32)>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let curve = |a: [f32; 8], t: f32| { let u = 1.0 - t; let f = |i: usize| u * u * u * a[i] + 3.0 * u * u * t * a[i + 2] + 3.0 * u * t * t * a[i + 4] + t * t * t * a[i + 6]; (f(0), f(1)) };
        let poly = |a: [f32; 8]| (0..=40).map(|i| curve(a, i as f32 / 40.0)).collect::<Vec<_>>();
        let (top, back, spine) = (poly([0.1, 0.98, 0.12, 0.62, 0.3, 0.2, 0.9, 0.04]), poly([0.9, 0.04, 0.96, 0.5, 0.66, 0.86, 0.2, 0.86]), poly([0.08, 1.02, 0.26, 0.66, 0.5, 0.36, 0.9, 0.04]));
        let outline: Vec<_> = top.iter().chain(&back).copied().collect();
        let inside = |x: f32, y: f32| { let mut c = false; let n = outline.len(); for i in 0..n { let (a, b) = (outline[i], outline[(i + 1) % n]); if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { c = !c; } } c };
        let mut v = vec![];
        for gy in 0..16_u8 { for gx in 0..16_u8 {
            let (x, y) = ((f32::from(gx) + 0.5) / 16.0, (f32::from(gy) + 0.5) / 16.0);
            let near = spine.iter().enumerate().map(|(i, s)| (i, x - s.0, y - s.1)).min_by(|a, b| a.1.hypot(a.2).total_cmp(&b.1.hypot(b.2)));
            let Some((i, dx, dy)) = near else { continue };
            if inside(x, y) || dx.hypot(dy) < 0.022 { v.push((gx, gy, i as f32 / 40.0, (dx + dy).signum() * dx.hypot(dy))); }
        } }
        v
    })
}

fn pixel(pen: &mut Pen, p: &Ink, l: &Life, ink: f32, hair: f32) {
    let c = cells();
    let s = 1.0 / 16.0;
    let step = |c: Rgb| c.map(|v| ((v / 36.0).round() * 36.0).min(255.0));
    for (i, &(gx, gy, along, side)) in c.iter().enumerate() {
        let (x, y) = (f32::from(gx) * s, f32::from(gy) * s);
        if ((c.len() - i) as f32) <= ink * c.len() as f32 {
            let lv = (l.lv)(f32::from(gx) / 16.0);
            let r = s * (0.9 + lv * 0.1);
            let col = if side.abs() < 0.02 { mix(p.c, p.pale, 0.6) } else if side > 0.0 { mix(p.shade, p.b, along) } else { p.c };
            let col = if (u32::from(gx) * 3 + u32::from(gy) * 5) % 7 == 0 && side.abs() > 0.03 { mix(col, p.ground, 0.35) } else { col };
            pen.fill(rect(x + (s - r) * 0.5, y + (s - r) * 0.5 - lv * 0.05, r, r), step(col), 1.0);
        } else { pen.ring(rect(x + 0.006, y + 0.006, s - 0.012, s - 0.012), 0.0, hair, p.line, 0.6); }
    }
}

fn rings(pen: &mut Pen, p: &Ink, n: usize, l: &Life, ink: f32, hair: f32) {
    for i in 0..n {
        let f = i as f32;
        let r = 0.52 * (1.0 - f / (n as f32 + 0.6));
        let x = 0.5 + (l.t * 0.35 + f * 0.32).sin() * 0.003 * f + (f * 0.8).sin() * (l.lv)(f / n as f32) * 0.02;
        if f < ink { pen.disc(x, 0.98 - r, r, if i % 2 == 1 { p.ground } else { mix(p.c, if i > 8 { p.pale } else { p.hot }, f / n as f32) }, 1.0); }
        else { pen.hoop(x, 0.98 - r, r, hair, p.line, 0.8); }
    }
}

/// An S at `d` from the middle line: two quarter turns.
fn bend(d: f32, r: f32) -> Path {
    Path::new().m(-0.7, 0.5 + r + d).l(0.5 - r, 0.5 + r + d).arc(0.5 - r, 0.5, (r + d).max(0.001), PI / 2.0, 0.0).arc(0.5 + r, 0.5, (r - d).max(0.001), PI, PI * 1.5).l(1.7, 0.5 - r + d)
}

fn bundle(pen: &mut Pen, p: &Ink, n: usize, l: &Life, ink: f32, hair: f32) {
    let r = 0.235 + (l.t * 0.4).sin() * 0.004;
    for i in 0..n {
        let k = i as f32 / (n.max(2) - 1) as f32;
        let lv = (l.lv)(k);
        let path = bend((k - 0.5) * (0.43 + 0.1 * (l.lv)(0.0)) + (i as f32 * 1.7).sin() * lv * 0.008, r);
        if (i as f32) < ink { pen.stroke(&path, 0.0066 + lv * 0.003, if k < 0.5 { mix(p.hot, p.c, k * 2.0) } else { mix(p.c, p.pale, (k - 0.5) * 1.7) }, 1.0, false); }
        else { pen.stroke(&path, hair * 0.7, p.line, 0.4, false); }
    }
}

fn ribbon(pen: &mut Pen, p: &Ink, l: &Life, ink: f32, hair: f32) {
    let (r, w) = (0.235, 0.4 + (l.lv)(0.0) * 0.06);
    if ink < 1.0 { pen.stroke(&bend(-w / 2.0, r), hair, p.line, 0.85, false); pen.stroke(&bend(w / 2.0, r), hair, p.line, 0.85, false); }
    if ink > 0.0 {
        pen.clip(rect(-1.0, -1.0, 1.0 + 1.05 * ink, 3.0));
        pen.stroke_grad(&bend(0.0, r), w, (0.0, 0.9), (1.0, 0.1), &[(0.0, p.c, 1.0), (1.0, p.hot, 1.0)]);
        pen.stroke(&bend(0.0, r), 0.028, p.pale, 1.0, false);
        pen.unclip();
    }
}

/// A folder of your own has no languages to count: one print of a palm of lines.
fn hand(pen: &mut Pen, p: &Ink, l: &Life) {
    for i in 0..7 {
        let k = i as f32 / 6.0;
        let h = lerp(0.24, 0.86, (PI * (0.12 + 0.76 * k)).sin()) * (1.0 + (l.lv)(k) * 0.12);
        pen.round(rect(0.13 + k * 0.67, 0.96 - h, 0.075, h), 0.04, mix(p.c, p.hot, k), 1.0);
        pen.disc(0.1675 + k * 0.67, 0.96 - h + 0.0375, 0.018, p.pale, 1.0);
    }
}

/// Smooth in and out.
#[allow(dead_code)]
pub fn ease(t: f32) -> f32 { let t = unit(t); t * t * (3.0 - 2.0 * t) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_has_a_cover_of_its_own() {
        let mut seen: Vec<usize> = super::super::look::ids().map(form_of).collect();
        assert!(!seen.contains(&HAND), "a catalogue model fell through to the custom folder's cover");
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), super::super::look::ids().count());
    }

    #[test]
    fn languages_are_counted_from_the_catalogue() {
        assert_eq!(count("25 languages"), 25);
        assert_eq!(count("English"), 1);
        assert_eq!(count("40+ locales"), 40);
        assert!(crate::models::CATALOGUE.iter().any(|s| count(s.langs) > 20));
    }

    #[test]
    fn the_small_feather_is_a_feather() {
        let n = cells().len();
        assert!((60..150).contains(&n), "{n} cells");
    }
}
