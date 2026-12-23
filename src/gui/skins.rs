// SPDX-License-Identifier: GPL-2.0-or-later
// skins.rs: a voice drawn as lit cells, and wrapped around a circle. hud.rs uses
// both for real, the Overlay page small, on the cards you pick them from.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use super::draw::{rect, Path, Pen, Rect};
use super::look::Ink;
use super::spring::{lerp, unit};
use super::tint::{mix, Rgb};
use super::wave::{self, HZ};
use crate::config::OverlayStyle;
use crate::dsp::Band;

/// Somebody saying a short sentence. Nobody did: it's for showing how things look
/// before there's a real one.
pub fn pretend() -> &'static [Band] {
    static P: OnceLock<Vec<Band>> = OnceLock::new();
    P.get_or_init(|| {
        const SAID: [(f32, f32, f32); 8] = [(0.12, 0.07, 0.9), (0.33, 0.06, 0.6), (0.5, 0.05, 1.0), (0.78, 0.08, 0.75), (0.98, 0.05, 0.55), (1.16, 0.07, 0.95), (1.42, 0.06, 0.7), (1.62, 0.09, 0.85)];
        (0..185).map(|i| {
            let t = i as f32 / HZ;
            let at = |off: f32| SAID.iter().map(|(m, w, a)| a * (-((t - m - off) / w).powi(2)).exp()).fold(0.0, f32::max);
            let n = 0.86 + 0.14 * (i as f32 * 2.4).sin() * (i as f32 * 0.7).cos();
            [at(0.0) * n, at(0.01) * 0.78 * n, at(-0.05) * 0.5 * n]
        }).collect()
    })
}

fn peak(e: &[Band], a: f32, b: f32) -> Band {
    if b < 0.0 || e.is_empty() { return [0.0; 3]; }
    let (i, j) = (a.max(0.0) as usize, (b.max(0.0) as usize + 1).min(e.len()));
    e.get(i..j).unwrap_or(&[]).iter().fold([0.0; 3], |m, v| [m[0].max(v[0]), m[1].max(v[1]), m[2].max(v[2])])
}

/// The same number for the same cell, every time.
fn dice(i: i32, j: i32) -> f32 { let h = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77); ((h ^ h >> 15).wrapping_mul(0xC2B2_AE3D) >> 24) as f32 / 255.0 }

pub const CELL: f32 = 8.0;
const ROWS: i32 = 3;

/// Samples `a..b` as cells, `k` times the usual size. `live`: it comes in at the right, a whole column at a time.
/// `v` under 1 and it falls apart. Up to `scan` they've been read.
#[allow(clippy::too_many_arguments)]
pub fn cells(pen: &Pen, e: &[Band], q: Rect, k: f32, (a, b): (f32, f32), live: bool, p: &Ink, v: f32, scan: f32) {
    let (px, py) = (CELL * k, 7.0 * k);
    let n = (q.w / px) as i32;
    if n < 1 || b <= a { return; }
    let per = (b - a) / n as f32;
    let first = if live { (b / per).floor() - n as f32 + 1.0 } else { a / per };
    let edge = (scan * n as f32) as i32;
    let x0 = q.right() - n as f32 * px;
    for i in 0..n {
        let s = (first + i as f32) * per;
        let m = peak(e, s, s + per)[0];
        let up = if m < 0.05 { 0 } else { ((m * (ROWS as f32 + 0.6)) as i32).min(ROWS) };
        // A fresh column throws its top cell up, and it comes down again.
        let cap = if live && m >= 0.05 { let age = (b - s) / HZ; up + ((1.0 - age / 0.3).max(0.0) * 2.4).ceil() as i32 } else { -9 };
        for j in -ROWS..=ROWS {
            let r = rect(x0 + i as f32 * px, q.cy() + j as f32 * py - py * 0.38, px - 2.0 * k, py - 2.0 * k);
            let d = j.abs();
            let gone = v < 1.0 && dice(i, j) > v;
            let (c, o) = if scan < 1.0 && i == edge { (p.text, 1.0) }
                else if gone { continue }
                else if d <= up && m >= 0.05 { (if i > edge && scan < 1.0 { mix(p.deep, p.text, 0.26) } else { match d { 0 => p.pale, 1 | 2 => p.c, _ => mix(p.deep, p.c, 0.7) } }, 1.0) }
                else if d == cap { (p.text, 0.9) }
                else { (p.text, if d == 0 { 0.26 } else { 0.08 }) };
            pen.fill(r, c, o);
        }
    }
}

/// Samples `a..b` around a circle: the newest at the top, running down both sides until they meet.
#[allow(clippy::too_many_arguments)]
pub fn around(pen: &Pen, e: &[Band], (cx, cy): (f32, f32), r0: f32, reach: f32, (a, b): (f32, f32), upto: f32, spin: f32, ink: &[(Rgb, f32); 3], amp: impl Fn(f32) -> f32) {
    if b <= a || r0 < 1.0 || upto <= 0.0 { return; }
    let n = 96;
    let m = ((n as f32 * upto).ceil() as i32).max(1);
    let per = (b - a) / n as f32;
    let v: Vec<Band> = (0..=m).map(|i| { let s = b - i as f32 * per; peak(e, s - per * 0.5, s + per * 0.5) }).collect();
    for (k, (c, o)) in ink.iter().enumerate() {
        for side in [-1.0, 1.0] {
            let at = |i: i32, out: bool| {
                let u = (i as f32 / n as f32).min(upto);
                let g = v[i as usize][k] * [1.0, 0.86, 0.72][k] * amp(u) * reach * (0.74 + 0.26 * dice(i, 7));
                let r = if out { r0 + g.max(0.8) } else { r0 - (g * 0.38).max(0.8) };
                let (s, q) = (side * u * PI - FRAC_PI_2 + spin).sin_cos();
                (cx + q * r, cy + s * r)
            };
            let p = (0..=m).fold(Path::new(), |p, i| { let q = at(i, true); p.l(q.0, q.1) });
            pen.path(&(0..=m).rev().fold(p, |p, i| { let q = at(i, false); p.l(q.0, q.1) }).z(), *c, *o);
        }
    }
}

/// A circle with a skin: pushed out by `out(u)`, `u` 0 at the top to 1 at the bottom.
pub fn blob((cx, cy): (f32, f32), r: f32, spin: f32, out: impl Fn(f32) -> f32) -> Path {
    (0..120).fold(Path::new(), |p, i| {
        let w = i as f32 / 60.0; // 0..2, once around
        let g = r + out(if w > 1.0 { 2.0 - w } else { w });
        let (s, q) = (w * PI - FRAC_PI_2 + spin).sin_cos();
        p.l(cx + q * g, cy + s * g)
    }).z()
}

pub fn inks(p: &Ink, v: f32) -> [(Rgb, f32); 3] { [(mix(p.deep, p.c, 0.46), v), (p.c, v), (p.pale, v)] }
pub fn unread(p: &Ink, v: f32) -> [(Rgb, f32); 3] { [0.12, 0.2, 0.32].map(|k| (mix(p.deep, p.text, k), v)) }

/// One of them, small, in the middle of `r`. `t` runs it.
pub fn sample(pen: &mut Pen, style: OverlayStyle, p: &Ink, r: Rect, t: f32) {
    let e = pretend();
    let n = e.len() as f32;
    // It goes round: the end of the sentence is far enough from the start of the next.
    let head = (t * HZ) % (n + 60.0);
    let now = |back: f32| peak(e, head - back - 2.0, head - back)[0];
    let w = (r.w - 40.0).min(210.0);
    match style {
        OverlayStyle::Flow => {
            let b = rect(r.cx() - w * 0.5, r.cy() - 17.0, w, 34.0 + now(0.0) * 3.0);
            for (g, o) in [(9.0, 0.24), (4.5, 0.5)] { pen.round(b.grow(g * (0.25 + now(6.0))), 17.0 + g, p.c, o); }
            pen.round(b, 17.0, p.deep, 1.0);
            pen.disc(b.x + 17.0, b.cy(), 4.0 + now(0.0) * 2.0, p.c, 1.0);
            wave::draw(pen, e, rect(b.x + 30.0, b.cy() - 14.0, b.w - 48.0, 28.0), head - 170.0, head, &inks(p, 1.0), |_, _| 1.0);
        }
        OverlayStyle::Blocks => {
            let w = (w / CELL).round() * CELL;
            let b = rect((r.cx() - w * 0.5).round(), (r.cy() - 19.0).round(), w, 38.0);
            let j = 4.0 + (now(0.0) * 3.0).round() * 2.0;
            pen.fill(b.shift(j, j), p.c, 1.0);
            pen.fill(b, p.deep, 1.0);
            pen.ring(b, 0.0, 1.5, p.text, 0.9);
            if (t * 2.0) as i32 % 2 == 0 { pen.fill(rect(b.x + 11.0, b.cy() - 4.0, 8.0, 8.0), p.c, 1.0); }
            cells(pen, e, rect(b.x + 28.0, b.y, b.w - 38.0, b.h), 0.62, (head - 170.0, head), true, p, 1.0, 1.0);
        }
        OverlayStyle::Orb => {
            let (c, q) = ((r.cx(), r.cy()), 30.0 + now(0.0) * 2.0);
            for i in 0..3 { let g = (t * 0.7 + i as f32 / 3.0).fract(); pen.hoop(c.0, c.1, q + g * 26.0, lerp(2.0, 0.6, g), p.c, (1.0 - g).powi(2) * 0.5); }
            pen.path(&blob(c, q, t * 0.3, |u| now(u * 40.0) * 9.0), p.c, 0.5);
            pen.disc(c.0, c.1, q, p.deep, 1.0);
            around(pen, e, c, 17.0, 11.0, (head - 170.0, head), 1.0, t * 0.3, &inks(p, 1.0), |_| 1.0);
            pen.disc(c.0, c.1, 3.0 + unit(now(0.0)) * 3.0, p.c, 1.0);
        }
    }
}
