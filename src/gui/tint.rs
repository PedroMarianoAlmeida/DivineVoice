// SPDX-License-Identifier: GPL-2.0-or-later
// tint.rs: colour sums. Mixing happens in OKLab, so pink into black goes through
// dark pink and not through mud. A colour is [r, g, b], 0 to 255, alpha travels apart.

pub type Rgb = [f32; 3];

pub fn hex(s: &str) -> Option<Rgb> {
    let h = s.trim().strip_prefix('#')?;
    let n = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(f32::from);
    match h.len() {
        3 => { let d = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|v| f32::from(v * 17)); Some([d(0)?, d(1)?, d(2)?]) }
        6 | 8 => Some([n(0)?, n(2)?, n(4)?]),
        _ => None,
    }
}

pub fn code(c: Rgb) -> String { let [r, g, b] = c.map(|v| v.round().clamp(0.0, 255.0) as u8); format!("#{r:02x}{g:02x}{b:02x}") }

/// Hue 0..1, how much of it 0..1, how bright 0..1: what a colour picker is made of.
pub fn hsv(c: Rgb) -> [f32; 3] {
    let [r, g, b] = c.map(|v| v / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d < 1e-5 { 0.0 } else if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [h / 6.0, if hi > 0.0 { d / hi } else { 0.0 }, hi]
}
pub fn unhsv([h, s, v]: [f32; 3]) -> Rgb { [5.0, 3.0, 1.0].map(|n: f32| { let k = (n + h * 6.0).rem_euclid(6.0); 255.0 * (v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) }) }

fn lin(v: f32) -> f32 { let v = v / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
fn gam(v: f32) -> f32 { 255.0 * (if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0) }

pub fn lab(c: Rgb) -> [f32; 3] {
    let [r, g, b] = c.map(lin);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}
pub fn unlab([l0, a, b]: [f32; 3]) -> Rgb {
    let l = (l0 + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (l0 - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (l0 - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s, -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s].map(gam)
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb { let (p, q) = (lab(a), lab(b)); unlab([0, 1, 2].map(|i| p[i] + (q[i] - p[i]) * t)) }
/// Straight sRGB: cheap, for colours on their way from one theme to the next.
pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb { [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t) }

/// Same hue, another lightness; chroma scaled, then capped.
pub fn tone(c: Rgb, l: f32, k: f32, cap: f32) -> Rgb {
    let [_, a, b] = lab(c);
    let h = a.hypot(b).max(1e-6);
    let n = (h * k).min(cap) / h;
    unlab([l, a * n, b * n])
}

pub fn lum(c: Rgb) -> f32 { let [r, g, b] = c.map(lin); 0.2126 * r + 0.7152 * g + 0.0722 * b }
pub fn ratio(a: Rgb, b: Rgb) -> f32 { let (p, q) = (lum(a), lum(b)); (p.max(q) + 0.05) / (p.min(q) + 0.05) }

/// Push `c` toward `to` until it reads on every one of `bgs` (WCAG AA and a hair).
pub fn readable(c: Rgb, bgs: &[Rgb], to: Rgb) -> Rgb {
    (0..=20).map(|i| mix(c, to, i as f32 * 0.05)).find(|m| bgs.iter().all(|b| ratio(*m, *b) >= 4.6)).unwrap_or(to)
}

/// Degrees between two hues, 0 to 180.
pub fn apart(a: Rgb, b: Rgb) -> f32 {
    let hue = |c: Rgb| { let [_, x, y] = lab(c); y.atan2(x).to_degrees() };
    let d = (hue(a) - hue(b)).abs() % 360.0;
    d.min(360.0 - d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_goes_there_and_back() {
        for c in [[255.0, 0.0, 93.0], [28.0, 26.0, 27.0], [0.0, 190.0, 188.0], [255.0, 255.0, 255.0]] {
            let b = unlab(lab(c));
            assert!((0..3).all(|i| (b[i] - c[i]).abs() < 1.0), "{c:?} came back as {b:?}");
        }
    }

    #[test]
    fn the_picker_goes_there_and_back() {
        for c in [[255.0, 0.0, 93.0], [28.0, 26.0, 27.0], [0.0, 190.0, 188.0], [10.0, 132.0, 255.0], [255.0, 214.0, 10.0], [255.0; 3], [0.0; 3]] {
            assert_eq!(hex(&code(unhsv(hsv(c)))), Some(c));
        }
    }

    #[test]
    fn hex_reads_what_themes_write() {
        assert_eq!(hex("#FF005D"), Some([255.0, 0.0, 93.0]));
        assert_eq!(hex("#fff"), Some([255.0; 3]));
        assert_eq!(hex("rgba(1,2,3,.4)"), None);
    }

    #[test]
    fn readable_reads() {
        let bg = [74.0, 10.0, 31.0];
        assert!(ratio(readable([163.0, 0.0, 60.0], &[bg], [255.0; 3]), bg) >= 4.6);
    }
}
