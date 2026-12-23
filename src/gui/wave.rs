// SPDX-License-Identifier: GPL-2.0-or-later
// wave.rs: your voice, drawn. Three bands per hundredth of a second (dsp::Bands):
// the body of it, the vowels, the s and the f. Each fills its own shape, one in
// front of the other. It's the real clip, not a decoration: no clip, flat line.

use super::draw::{rect, Path, Pen, Rect};
use super::tint::Rgb;
use crate::dsp::Band;

/// Samples of the drawing per second.
pub const HZ: f32 = 100.0;

/// Two numbers a sample keeps for life: how far it reaches up, and down.
/// A voice drawn the same both ways looks like a barcode.
fn lean(i: usize) -> (f32, f32) {
    let h = (i as u32).wrapping_mul(0x9E37_79B1);
    let h = h ^ h >> 15;
    let r = |s: u32| (h.wrapping_mul(0x85EB_CA77) >> s & 255) as f32 / 255.0;
    (0.66 + r(8) * 0.34, 0.5 + r(16) * 0.4)
}

/// Fine grain for when a sample is wider than a pixel.
fn fine(s: f32) -> f32 {
    let at = |i: i32| (((i as u32).wrapping_mul(0x9E37_79B1) >> 13).wrapping_mul(0xC2B2_AE3D) >> 24) as f32 / 255.0;
    let i = s.floor();
    let f = s - i;
    at(i as i32) * (1.0 - f) + at(i as i32 + 1) * f
}

/// Samples `a..b` of `e` across `r`, back to front in `ink`: (colour, alpha).
/// `amp(u, s)` scales a column: `u` 0..1 across, `s` which sample.
pub fn draw(pen: &Pen, e: &[Band], r: Rect, a: f32, b: f32, ink: &[(Rgb, f32); 3], amp: impl Fn(f32, f32) -> f32) {
    let n = e.len();
    if n < 2 || r.w < 4.0 || b <= a { return; }
    let step = if r.w > 400.0 { 1.5 } else { 1.0 };
    let cols = (r.w / step) as usize;
    let per = (b - a) / cols as f32;
    let (cy, half) = (r.cy(), r.h * 0.5);
    let mut out: [Vec<(f32, f32, f32)>; 3] = Default::default();
    for i in 0..=cols {
        let s = a + i as f32 * per;
        if s < 0.0 || s > (n - 1) as f32 { continue; }
        let (mut v, mut up, mut down) = ([0.0_f32; 3], 0.0, 0.0);
        if per <= 1.0 {
            let j = s as usize;
            let (f, q) = (s - j as f32, (j + 1).min(n - 1));
            let mixed = |k: usize| e[j][k] + (e[q][k] - e[j][k]) * f;
            let g = 0.62 * (1.0 - per);
            v = [mixed(0) * (1.0 - g * fine(s * 2.7)), mixed(1) * (1.0 - g * fine(s * 3.1 + 91.0)), mixed(2) * (1.0 - g * fine(s * 3.9 + 37.0))];
            let (p, d) = (lean(j), lean(q));
            (up, down) = (p.0 + (d.0 - p.0) * f, p.1 + (d.1 - p.1) * f);
        } else {
            let j = s as usize;
            for (j, b) in e.iter().enumerate().take(((s + per) as usize).min(n - 1) + 1).skip(j) {
                if b[0] >= v[0] { (up, down) = lean(j); }
                for (v, b) in v.iter_mut().zip(b) { *v = v.max(*b); }
            }
        }
        let g = amp(i as f32 / cols as f32, s) * half;
        let x = r.x + i as f32 * step;
        for (k, o) in out.iter_mut().enumerate() {
            let v = v[k] * [1.0, 0.86, 0.72][k] * g;
            o.push((x, cy - (v * up).max(0.6), cy + (v * down).max(0.6)));
        }
    }
    for (o, (c, alpha)) in out.iter().zip(ink) {
        if o.len() < 2 { return; }
        let p = o.iter().fold(Path::new(), |p, q| p.l(q.0, q.1));
        pen.path(&o.iter().rev().fold(p, |p, q| p.l(q.0, q.2)).z(), *c, *alpha);
    }
}

/// Nothing was recorded, or it's from before we kept the shape: a line, honestly flat.
pub fn flat(pen: &Pen, r: Rect, c: Rgb, a: f32) { pen.fill(rect(r.x, r.cy() - 0.6, r.w, 1.2), c, a); }
