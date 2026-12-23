// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * draw.rs
 *
 * Version: @(#)draw.rs 0.7.0 2026
 *
 * Description: The Pen.
 *              Direct3D 11 give surface, Direct2D put ink, DirectWrite put
 *              word. No browser. Pen know rectangle, curve, gradient, letter.
 *              Pen not know what a button is. Letters laid out once and kept;
 *              word not seen for two seconds get thrown out of cave.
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

// Units are logical pixels everywhere: Direct2D is told the monitor's DPI and
// does the multiplying, so nothing above this file knows what 150% is.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use windows::core::{w, Interface, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{BOOL, HANDLE, HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::WaitForSingleObjectEx;

use super::tint::Rgb;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
impl Rect {
    pub fn right(self) -> f32 { self.x + self.w }
    pub fn bottom(self) -> f32 { self.y + self.h }
    pub fn cx(self) -> f32 { self.x + self.w * 0.5 }
    pub fn cy(self) -> f32 { self.y + self.h * 0.5 }
    pub fn has(self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.right() && y < self.bottom() }
    pub fn grow(self, d: f32) -> Rect { rect(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d) }
    pub fn shift(self, dx: f32, dy: f32) -> Rect { rect(self.x + dx, self.y + dy, self.w, self.h) }
    pub fn meet(self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        rect(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
    fn d2d(self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() } }
}

fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
fn color(c: Rgb, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c[0] / 255.0, g: c[1] / 255.0, b: c[2] / 255.0, a: a.clamp(0.0, 1.0) } }

// ── paths ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Seg { Move(f32, f32), Line(f32, f32), Curve([f32; 6]), Close }

/// The canvas' path calls, chained.
#[derive(Clone, Default)]
pub struct Path { segs: Vec<Seg>, at: (f32, f32) }

impl Path {
    pub fn new() -> Self { Self::default() }
    pub fn m(mut self, x: f32, y: f32) -> Self { self.segs.push(Seg::Move(x, y)); self.at = (x, y); self }
    pub fn l(mut self, x: f32, y: f32) -> Self { self.segs.push(if self.segs.is_empty() { Seg::Move(x, y) } else { Seg::Line(x, y) }); self.at = (x, y); self }
    pub fn c(mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) -> Self { self.segs.push(Seg::Curve([a, b, c, d, x, y])); self.at = (x, y); self }
    pub fn q(self, a: f32, b: f32, x: f32, y: f32) -> Self {
        let (px, py) = self.at;
        self.c(px + (a - px) * 2.0 / 3.0, py + (b - py) * 2.0 / 3.0, x + (a - x) * 2.0 / 3.0, y + (b - y) * 2.0 / 3.0, x, y)
    }
    /// From angle `a0` to `a1` (radians, y down). Going from big to small runs backwards.
    pub fn arc(mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Self {
        let n = ((a1 - a0).abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0);
        let d = (a1 - a0) / n;
        let k = 4.0 / 3.0 * (d * 0.25).tan() * r;
        self = self.l(cx + a0.cos() * r, cy + a0.sin() * r);
        for i in 0..n as u32 {
            let (p, q) = (a0 + d * i as f32, a0 + d * (i + 1) as f32);
            let ((ps, pc), (qs, qc)) = (p.sin_cos(), q.sin_cos());
            self = self.c(cx + pc * r - ps * k, cy + ps * r + pc * k, cx + qc * r + qs * k, cy + qs * r - qc * k, cx + qc * r, cy + qs * r);
        }
        self
    }
    pub fn z(mut self) -> Self { self.segs.push(Seg::Close); self }
}

/// "M3 10v4a2 2 0 0 1 2 2z": the subset of SVG our icons speak. Arcs too.
pub fn svg(d: &str) -> Path {
    let b = d.as_bytes();
    let (mut i, mut cmd, mut p, mut start) = (0, b'M', Path::new(), (0.0, 0.0));
    fn num(b: &[u8], i: &mut usize, flag: bool) -> Option<f32> {
        while *i < b.len() && matches!(b[*i], b' ' | b',') { *i += 1; }
        let s = *i;
        if flag { *i += 1; return Some(f32::from(*b.get(s)? - b'0')); }
        if *i < b.len() && matches!(b[*i], b'-' | b'+') { *i += 1; }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) { dot |= b[*i] == b'.'; *i += 1; }
        std::str::from_utf8(&b[s..*i]).ok()?.parse().ok()
    }
    loop {
        while i < b.len() && matches!(b[i], b' ' | b',') { i += 1; }
        if i >= b.len() { return p; }
        if b[i].is_ascii_alphabetic() { cmd = b[i]; i += 1; if cmd | 32 == b'z' { p = p.z(); p.at = start; continue; } }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { p.at } else { (0.0, 0.0) };
        let mut n = |f: bool| num(b, &mut i, f);
        let step = (|| Some(match cmd | 32 {
            b'm' => { let (x, y) = (n(false)? + ox, n(false)? + oy); start = (x, y); cmd = if rel { b'l' } else { b'L' }; std::mem::take(&mut p).m(x, y) }
            b'l' => { let (x, y) = (n(false)? + ox, n(false)? + oy); std::mem::take(&mut p).l(x, y) }
            b'h' => { let (x, y) = (n(false)? + ox, p.at.1); std::mem::take(&mut p).l(x, y) }
            b'v' => { let (x, y) = (p.at.0, n(false)? + oy); std::mem::take(&mut p).l(x, y) }
            b'a' => {
                let (r, _, _, big, sweep) = (n(false)?, n(false)?, n(false)?, n(true)? > 0.5, n(true)? > 0.5);
                let (x, y) = (n(false)? + ox, n(false)? + oy);
                let (x0, y0) = p.at;
                let (dx, dy) = ((x - x0) * 0.5, (y - y0) * 0.5);
                let half = dx.hypot(dy).max(1e-6);
                let r = r.max(half);
                let h = (r * r - half * half).max(0.0).sqrt() * if big == sweep { -1.0 } else { 1.0 };
                let (cx, cy) = (x0 + dx - dy / half * h, y0 + dy + dx / half * h);
                let (a0, mut a1) = ((y0 - cy).atan2(x0 - cx), (y - cy).atan2(x - cx));
                let tau = std::f32::consts::TAU;
                if sweep && a1 < a0 { a1 += tau } else if !sweep && a1 > a0 { a1 -= tau }
                std::mem::take(&mut p).arc(cx, cy, r, a0, a1)
            }
            _ => return None,
        }))();
        match step { Some(q) => p = q, None => return p }
    }
}

// ── words ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum Align { Left, Mid, Right }

/// How a piece of text looks. `track` is letter-spacing in ems, like CSS.
#[derive(Clone, Copy)]
pub struct Face { pub size: f32, pub weight: u16, pub track: f32, pub mono: bool, pub tnum: bool, pub lead: f32, pub lines: u8, pub float: bool }
pub const fn face(size: f32, weight: u16) -> Face { Face { size, weight, track: 0.0, mono: false, tnum: false, lead: 0.0, lines: 1, float: false } }
impl Face {
    pub const fn track(mut self, em: f32) -> Self { self.track = em; self }
    pub const fn mono(mut self) -> Self { self.mono = true; self }
    /// Digits all as wide, so numbers don't shiver while they count.
    pub const fn tnum(mut self) -> Self { self.tnum = true; self }
    /// Wrap, `n` lines at most (0: as many as it takes), `lead` times the size apart.
    pub const fn wrap(mut self, n: u8, lead: f32) -> Self { self.lines = n; self.lead = lead; self }
    /// It's moving: don't snap it to whole pixels.
    pub const fn float(mut self) -> Self { self.float = true; self }
}

struct Laid { layout: IDWriteTextLayout, w: f32, h: f32, used: u32 }

/// Geist's box: 1005 up, 295 down, in thousandths.
const ASC: f32 = 1.005;
const TALL: f32 = 1.3;

struct Type { make: IDWriteFactory5, ours: IDWriteFontCollection, tnum: IDWriteTypography, formats: HashMap<(u32, u16, bool), IDWriteTextFormat>, laid: HashMap<u64, Laid> }

static FONTS: [&[u8]; 8] = [
    include_bytes!("../../assets/fonts/Geist-400.ttf"), include_bytes!("../../assets/fonts/Geist-500.ttf"),
    include_bytes!("../../assets/fonts/Geist-550.ttf"), include_bytes!("../../assets/fonts/Geist-650.ttf"),
    include_bytes!("../../assets/fonts/Geist-700.ttf"), include_bytes!("../../assets/fonts/Geist-800.ttf"),
    include_bytes!("../../assets/fonts/GeistMono-400.ttf"), include_bytes!("../../assets/fonts/GeistMono-600.ttf"),
];

impl Type {
    fn new() -> Result<Self> {
        // SAFETY: COM calls on interfaces made right here. The font bytes are 'static:
        // DirectWrite reads them where they are, in the exe, and is given an owner so it doesn't copy.
        unsafe {
            let make: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            let base: IDWriteFactory = make.cast()?;
            let mem = make.CreateInMemoryFontFileLoader()?;
            make.RegisterFontFileLoader(&mem)?;
            let set = make.CreateFontSetBuilder()?;
            for f in FONTS { set.AddFontFile(&mem.CreateInMemoryFontFileReference(&base, f.as_ptr().cast(), f.len() as u32, &base)?)?; }
            let ours = make.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()?;
            let tnum = make.CreateTypography()?;
            tnum.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
            Ok(Self { make, ours, tnum, formats: HashMap::new(), laid: HashMap::new() })
        }
    }

    fn format(&mut self, f: &Face) -> Result<IDWriteTextFormat> {
        let key = ((f.size * 64.0) as u32, f.weight, f.mono);
        if let Some(x) = self.formats.get(&key) { return Ok(x.clone()); }
        // SAFETY: COM call on a live factory; the strings are literals.
        let x = unsafe { self.make.CreateTextFormat(if f.mono { w!("Geist Mono") } else { w!("Geist") }, &self.ours, DWRITE_FONT_WEIGHT(i32::from(f.weight)), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, f.size, w!("en-us"))? };
        self.formats.insert(key, x.clone());
        Ok(x)
    }

    fn lay(&mut self, s: &str, f: &Face, width: f32, now: u32) -> Option<&Laid> {
        let mut h = std::hash::DefaultHasher::new();
        (s, f.size.to_bits(), f.weight, f.track.to_bits(), f.mono, f.tnum, f.lead.to_bits(), f.lines, (width * 4.0) as i32).hash(&mut h);
        let key = h.finish();
        if !self.laid.contains_key(&key) { let l = self.make_layout(s, f, width).ok()?; self.laid.insert(key, l); }
        let l = self.laid.get_mut(&key)?;
        l.used = now;
        Some(l)
    }

    fn make_layout(&mut self, s: &str, f: &Face, width: f32) -> Result<Laid> {
        let fmt = self.format(f)?;
        let u: Vec<u16> = s.encode_utf16().collect();
        let all = DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 };
        let lead = if f.lead > 0.0 { f.lead * f.size } else { TALL * f.size };
        let tall = if f.lines == 0 { 1e6 } else { lead * f32::from(f.lines) + 0.5 };
        // SAFETY: COM calls on interfaces we hold; `u` outlives the call that reads it.
        unsafe {
            let l = self.make.CreateTextLayout(&u, &fmt, if width > 0.0 { width } else { 1e5 }, tall)?;
            // The same line for every font: a fallback (kanji, emoji) must not push the row around.
            l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, lead, (lead - TALL * f.size) * 0.5 + ASC * f.size)?;
            l.SetWordWrapping(if f.lines == 1 { DWRITE_WORD_WRAPPING_NO_WRAP } else { DWRITE_WORD_WRAPPING_WRAP })?;
            if f.track != 0.0 { l.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0.0, f.track * f.size, 0.0, all)?; }
            if f.tnum { l.SetTypography(&self.tnum, all)?; }
            if width > 0.0 && f.lines > 0 {
                let dots = self.make.CreateEllipsisTrimmingSign(&fmt)?;
                l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &dots)?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            let h = if f.lines == 0 { m.height } else { m.height.min(lead * f32::from(f.lines)) };
            Ok(Laid { layout: l, w: m.widthIncludingTrailingWhitespace.min(if width > 0.0 { width } else { f32::MAX }) - if f.track < 0.0 { f.track * f.size } else { 0.0 }, h, used: 0 })
        }
    }
}

// ── the pen ──────────────────────────────────────────────────────────────────

enum Fence { Box, Layer }

pub struct Pen {
    d3d:    ID3D11Device,
    swap:   IDXGISwapChain2,
    door:   HANDLE,
    /// See-through: what holds the swapchain on the window. Let go of it and the window is empty.
    glass:  Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionVisual)>,
    cx:     ID2D1DeviceContext,
    /// Baking happens over here: the main one may be behind three clips at that moment.
    side:   ID2D1DeviceContext,
    f2:     ID2D1Factory1,
    target: Option<ID2D1Bitmap1>,
    ink:    ID2D1SolidColorBrush,
    round:  ID2D1StrokeStyle1,
    grain:  ID2D1BitmapBrush1,
    ty:     Type,
    fences: Vec<Fence>,
    turns:  Vec<Matrix3x2>,
    frame:  u32,
    dpi:    f32,
    /// Everything drawn is this much there. Multiply it, draw, put it back.
    pub fade: f32,
    /// How much paper there is in the covers. Noise shows twice as hard on a light one.
    pub rough: f32,
    /// Show a frame every this many refreshes. 1 for a movement; more for what goes on for as long as you talk.
    pub every: u32,
    /// Somebody's reading along (a screen reader): keep what was written, and where.
    pub listen: bool,
    pub said: Vec<(String, Rect)>,
}

/// A picture we drew ourselves and kept.
#[derive(Clone)]
pub struct Pic(ID2D1Bitmap1);

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const SWAP_FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;

impl Pen {
    pub fn new(hwnd: HWND, w: u32, h: u32, dpi: u32) -> Result<Self> { Self::make(hwnd, w, h, dpi, false) }
    /// A window with nothing behind the ink: whatever isn't painted shows the desktop.
    pub fn glass(hwnd: HWND, w: u32, h: u32, dpi: u32) -> Result<Self> { Self::make(hwnd, w, h, dpi, true) }
    fn make(hwnd: HWND, w: u32, h: u32, dpi: u32, clear: bool) -> Result<Self> {
        // SAFETY: device creation by the book; every descriptor is a local that outlives its call.
        unsafe {
            let d3d = [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP].into_iter().find_map(|kind| {
                let mut dev = None;
                D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, None).ok()?;
                dev
            }).ok_or_else(windows::core::Error::from_win32)?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            let _ = dxgi.SetMaximumFrameLatency(1);
            let maker: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w.max(1), Height: h.max(1), Format: FORMAT, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: if clear { DXGI_SCALING_STRETCH } else { DXGI_SCALING_NONE },
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: if clear { DXGI_ALPHA_MODE_PREMULTIPLIED } else { DXGI_ALPHA_MODE_IGNORE }, Flags: SWAP_FLAGS.0 as u32, ..Default::default()
            };
            let (swap, glass): (IDXGISwapChain2, _) = if clear {
                let swap = maker.CreateSwapChainForComposition(&d3d, &desc, None)?;
                let dc: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
                let (on, v) = (dc.CreateTargetForHwnd(hwnd, true)?, dc.CreateVisual()?);
                v.SetContent(&swap)?;
                on.SetRoot(&v)?;
                dc.Commit()?;
                (swap.cast()?, Some((dc, on, v)))
            } else {
                let swap = maker.CreateSwapChainForHwnd(&d3d, hwnd, &desc, None, None)?;
                let _ = maker.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
                (swap.cast()?, None)
            };
            swap.SetMaximumFrameLatency(1)?;
            let door = swap.GetFrameLatencyWaitableObject();

            let f2: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dev = f2.CreateDevice(&dxgi)?;
            let cx = dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let side = dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            for c in [&cx, &side] { c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); }
            let ink = cx.CreateSolidColorBrush(&color([0.0; 3], 1.0), None)?;
            let round = f2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            let grain = grain(&cx)?;
            let mut me = Self { d3d, swap, door, glass, cx, side, f2, target: None, ink, round, grain, ty: Type::new()?, fences: vec![], turns: vec![], frame: 0, dpi: dpi as f32, fade: 1.0, rough: 1.0, every: 1, listen: false, said: vec![] };
            me.aim()?;
            Ok(me)
        }
    }

    fn aim(&mut self) -> Result<()> {
        // SAFETY: the back buffer is ours and nothing else holds it.
        unsafe {
            let back: IDXGISurface = self.swap.GetBuffer(0)?;
            let t = self.cx.CreateBitmapFromDxgiSurface(&back, Some(&D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: if self.glass.is_some() { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE } }, dpiX: self.dpi, dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default()
            }))?;
            self.cx.SetTarget(&t);
            self.cx.SetDpi(self.dpi, self.dpi);
            self.target = Some(t);
        }
        Ok(())
    }

    pub fn resize(&mut self, w: u32, h: u32, dpi: u32) -> Result<()> {
        // SAFETY: every reference to the back buffer is let go before the swapchain resizes.
        unsafe {
            self.cx.SetTarget(None);
            self.target = None;
            self.dpi = dpi as f32;
            self.swap.ResizeBuffers(0, w.max(1), h.max(1), DXGI_FORMAT_UNKNOWN, SWAP_FLAGS)?;
        }
        self.aim()
    }

    pub fn dpi(&self) -> f32 { self.dpi / 96.0 }
    /// Sleep until the screen wants another frame.
    // SAFETY: our own swapchain's handle, alive as long as we are.
    pub fn door(&self) { unsafe { WaitForSingleObjectEx(self.door, 100, true); } }

    pub fn begin(&mut self, c: Rgb) {
        self.frame = self.frame.wrapping_add(1);
        self.fade = 1.0;
        self.said.clear();
        // SAFETY: paired with EndDraw in `end`.
        unsafe { self.cx.BeginDraw(); self.cx.SetTransform(&Matrix3x2::identity()); self.cx.Clear(Some(&if self.glass.is_some() { D2D1_COLOR_F::default() } else { color(c, 1.0) })); }
    }

    /// Err: the device is gone (driver update, GPU reset, sleep). Make another Pen.
    pub fn end(&mut self) -> Result<()> {
        debug_assert!(self.fences.is_empty() && self.turns.is_empty(), "somebody left a clip or a turn open");
        // SAFETY: paired with BeginDraw in `begin`.
        unsafe {
            self.cx.EndDraw(None, None)?;
            self.swap.Present(self.every, DXGI_PRESENT(0)).ok()?;
        }
        if self.frame & 127 == 0 { let now = self.frame; self.ty.laid.retain(|_, l| now.wrapping_sub(l.used) < 128); }
        Ok(())
    }

    // ── turning and fencing ──

    fn turned(&self) -> Matrix3x2 { let mut m = Matrix3x2::identity(); unsafe { self.cx.GetTransform(&mut m) } m }
    fn turn(&mut self, m: Matrix3x2) {
        let old = self.turned();
        self.turns.push(old);
        // SAFETY: plain setter.
        unsafe { self.cx.SetTransform(&(m * old)); }
    }
    pub fn shift(&mut self, x: f32, y: f32) { self.turn(Matrix3x2::translation(x, y)); }
    /// Around a point: scale, then spin (radians).
    pub fn around(&mut self, x: f32, y: f32, sx: f32, sy: f32, spin: f32) {
        let (s, c) = spin.sin_cos();
        let m = Matrix3x2 { M11: sx * c, M12: sx * s, M21: -sy * s, M22: sy * c, M31: 0.0, M32: 0.0 };
        self.turn(Matrix3x2::translation(-x, -y) * m * Matrix3x2::translation(x, y));
    }
    /// A square of side `u` becomes 0..1, its corner at x, y.
    pub fn unit(&mut self, x: f32, y: f32, u: f32) { self.turn(Matrix3x2 { M11: u, M12: 0.0, M21: 0.0, M22: u, M31: x, M32: y }); }
    pub fn unturn(&mut self) { if let Some(m) = self.turns.pop() { unsafe { self.cx.SetTransform(&m); } } }

    pub fn clip(&mut self, r: Rect) { unsafe { self.cx.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); } self.fences.push(Fence::Box); }
    /// Everything until `unclip` comes up out of nothing between x0 and x1.
    pub fn clip_fade(&mut self, x0: f32, x1: f32) {
        let f = std::mem::replace(&mut self.fade, 1.0);
        let b = self.wash((x0, 0.0), (x1, 0.0), &[(0.0, [0.0; 3], 0.0), (1.0, [0.0; 3], 1.0)]);
        self.fade = f;
        self.layer(None, b.and_then(|b| b.cast().ok()));
    }
    fn layer(&mut self, g: Option<ID2D1Geometry>, veil: Option<ID2D1Brush>) {
        let p = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F { left: f32::MIN, top: f32::MIN, right: f32::MAX, bottom: f32::MAX }, geometricMask: std::mem::ManuallyDrop::new(g),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0, opacityBrush: std::mem::ManuallyDrop::new(veil), ..Default::default()
        };
        // SAFETY: the struct lives through the call; the geometry it holds is let go right after.
        unsafe { self.cx.PushLayer(&p, None); }
        drop((std::mem::ManuallyDrop::into_inner(p.geometricMask), std::mem::ManuallyDrop::into_inner(p.opacityBrush)));
        self.fences.push(Fence::Layer);
    }
    pub fn clip_round(&mut self, r: Rect, rad: f32) {
        let g = unsafe { self.f2.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }) };
        self.layer(g.ok().and_then(|g| g.cast().ok()), None);
    }
    pub fn clip_disc(&mut self, x: f32, y: f32, r: f32) {
        let g = unsafe { self.f2.CreateEllipseGeometry(&D2D1_ELLIPSE { point: pt(x, y), radiusX: r, radiusY: r }) };
        self.layer(g.ok().and_then(|g| g.cast().ok()), None);
    }
    pub fn unclip(&mut self) {
        match self.fences.pop() { Some(Fence::Box) => unsafe { self.cx.PopAxisAlignedClip() }, Some(Fence::Layer) => unsafe { self.cx.PopLayer() }, None => {} }
    }

    // ── ink ──

    fn dip(&self, c: Rgb, a: f32) -> &ID2D1SolidColorBrush { unsafe { self.ink.SetColor(&color(c, a * self.fade)); } &self.ink }
    pub fn fill(&self, r: Rect, c: Rgb, a: f32) { unsafe { self.cx.FillRectangle(&r.d2d(), self.dip(c, a)); } }
    /// Like `round`, but it takes the place of what's there instead of lying on top: half clear is half clear.
    pub fn punch(&self, r: Rect, rad: f32, c: Rgb, a: f32) {
        // SAFETY: plain setters around one fill.
        unsafe { self.cx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY); self.round(r, rad, c, a); self.cx.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER); }
    }
    pub fn round(&self, r: Rect, rad: f32, c: Rgb, a: f32) {
        let rad = rad.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        unsafe { self.cx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }, self.dip(c, a)); }
    }
    /// A line `w` thick, just inside the edge of `r`.
    pub fn ring(&self, r: Rect, rad: f32, w: f32, c: Rgb, a: f32) {
        let r = r.grow(-w * 0.5);
        let rad = (rad - w * 0.5).min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        unsafe { self.cx.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }, self.dip(c, a), w, None); }
    }
    pub fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, c: Rgb, a: f32) { unsafe { self.cx.FillEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rx, radiusY: ry }, self.dip(c, a)); } }
    pub fn disc(&self, x: f32, y: f32, r: f32, c: Rgb, a: f32) { self.oval(x, y, r, r, c, a); }
    pub fn hoop(&self, x: f32, y: f32, r: f32, w: f32, c: Rgb, a: f32) { unsafe { self.cx.DrawEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: r, radiusY: r }, self.dip(c, a), w, None); } }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: Rgb, a: f32) { unsafe { self.cx.DrawLine(pt(x0, y0), pt(x1, y1), self.dip(c, a), w, &self.round); } }

    fn shape(&self, p: &Path) -> Option<ID2D1PathGeometry1> {
        // SAFETY: the sink is opened, fed and closed right here; nobody else sees the geometry before that.
        unsafe {
            let g = self.f2.CreatePathGeometry().ok()?;
            let s = g.Open().ok()?;
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut open = false;
            for seg in &p.segs {
                match *seg {
                    Seg::Move(x, y)  => { if open { s.EndFigure(D2D1_FIGURE_END_OPEN); } s.BeginFigure(pt(x, y), D2D1_FIGURE_BEGIN_FILLED); open = true; }
                    Seg::Line(x, y)  => s.AddLine(pt(x, y)),
                    Seg::Curve(c)    => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(c[0], c[1]), point2: pt(c[2], c[3]), point3: pt(c[4], c[5]) }),
                    Seg::Close       => { if open { s.EndFigure(D2D1_FIGURE_END_CLOSED); open = false; } }
                }
            }
            if open { s.EndFigure(D2D1_FIGURE_END_OPEN); }
            s.Close().ok()?;
            Some(g)
        }
    }
    pub fn path(&self, p: &Path, c: Rgb, a: f32) { if let Some(g) = self.shape(p) { unsafe { self.cx.FillGeometry(&g, self.dip(c, a), None); } } }
    pub fn stroke(&self, p: &Path, w: f32, c: Rgb, a: f32, round: bool) {
        if let Some(g) = self.shape(p) { unsafe { if round { self.cx.DrawGeometry(&g, self.dip(c, a), w, &self.round); } else { self.cx.DrawGeometry(&g, self.dip(c, a), w, None); } } }
    }
    /// From `p` to `q`, through `stops`: (where, colour, alpha).
    fn wash(&self, p: (f32, f32), q: (f32, f32), stops: &[(f32, Rgb, f32)]) -> Option<ID2D1LinearGradientBrush> {
        let s: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(t, c, a)| D2D1_GRADIENT_STOP { position: t.clamp(0.0, 1.0), color: color(*c, a * self.fade) }).collect();
        // SAFETY: `s` outlives the call.
        unsafe {
            let rt: &ID2D1RenderTarget = &self.cx;
            let c = rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            self.cx.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(p.0, p.1), endPoint: pt(q.0, q.1) }, None, &c).ok()
        }
    }
    pub fn grad(&self, r: Rect, p: (f32, f32), q: (f32, f32), stops: &[(f32, Rgb, f32)]) { if let Some(b) = self.wash(p, q, stops) { unsafe { self.cx.FillRectangle(&r.d2d(), &b); } } }
    pub fn path_grad(&self, path: &Path, p: (f32, f32), q: (f32, f32), stops: &[(f32, Rgb, f32)]) {
        if let (Some(b), Some(g)) = (self.wash(p, q, stops), self.shape(path)) { unsafe { self.cx.FillGeometry(&g, &b, None); } }
    }
    pub fn stroke_grad(&self, path: &Path, w: f32, p: (f32, f32), q: (f32, f32), stops: &[(f32, Rgb, f32)]) {
        if let (Some(b), Some(g)) = (self.wash(p, q, stops), self.shape(path)) { unsafe { self.cx.DrawGeometry(&g, &b, w, None); } }
    }
    /// The print's grain, over what's there.
    pub fn grain(&self, r: Rect) { unsafe { self.grain.SetOpacity(self.fade * self.rough); self.cx.FillRectangle(&r.d2d(), &self.grain); } }
    /// A soft shadow under a floating thing: rings of less and less.
    pub fn shadow(&self, r: Rect, rad: f32, spread: f32, a: f32) {
        let n = 12;
        for i in 0..n { let t = (i as f32 + 0.5) / n as f32; self.round(r.shift(0.0, spread * 0.3).grow(spread * (1.0 - t)), rad + spread * (1.0 - t), [0.0; 3], a * t * 2.0 / n as f32); }
    }

    /// 24-grid icon in a box of side `s`.
    pub fn icon(&mut self, d: &[Path], x: f32, y: f32, s: f32, w: f32, c: Rgb, a: f32) {
        self.unit(x, y, s / 24.0);
        for p in d { self.stroke(p, w, c, a, true); }
        self.unturn();
    }

    // ── pictures ──

    /// Draw something once, off screen, `px` real pixels square, in units of 0..`side`.
    pub fn bake(&mut self, side: f32, f: impl FnOnce(&mut Pen)) -> Option<Pic> {
        let px = (side * self.dpi()).ceil().max(1.0) as u32;
        // SAFETY: the context's target is swapped out and put back; called between frames or inside one, both allowed.
        unsafe {
            let b = self.cx.CreateBitmap(D2D_SIZE_U { width: px, height: px }, None, 0, &D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: self.dpi, dpiY: self.dpi, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default()
            }).ok()?;
            let (fade, listen) = (std::mem::replace(&mut self.fade, 1.0), std::mem::take(&mut self.listen));
            std::mem::swap(&mut self.cx, &mut self.side);
            self.cx.SetTarget(&b);
            self.cx.SetDpi(self.dpi, self.dpi);
            self.cx.BeginDraw();
            self.cx.SetTransform(&Matrix3x2::identity());
            self.cx.Clear(Some(&D2D1_COLOR_F::default()));
            f(self);
            let ok = self.cx.EndDraw(None, None).is_ok();
            self.cx.SetTarget(None);
            std::mem::swap(&mut self.cx, &mut self.side);
            (self.fade, self.listen) = (fade, listen);
            ok.then_some(Pic(b))
        }
    }
    /// A bitmap from RGBA bytes.
    pub fn photo(&self, w: u32, h: u32, rgba: &[u8]) -> Option<Pic> {
        let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| { let a = u16::from(p[3]); let m = |v: u8| (u16::from(v) * a / 255) as u8; [m(p[2]), m(p[1]), m(p[0]), p[3]] }).collect();
        // SAFETY: the bytes outlive the call and are w * h * 4 long.
        unsafe {
            self.cx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(bgra.as_ptr().cast()), w * 4, &D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default()
            }).ok().map(Pic)
        }
    }
    /// Lay a picture in `r`, corners cut round.
    pub fn pic(&self, p: &Pic, r: Rect, rad: f32, a: f32) {
        // SAFETY: a brush over a bitmap we hold.
        unsafe {
            let s = p.0.GetSize();
            let m = Matrix3x2 { M11: r.w / s.width, M12: 0.0, M21: 0.0, M22: r.h / s.height, M31: r.x, M32: r.y };
            if rad <= 0.0 { self.cx.DrawBitmap(&p.0, Some(&r.d2d()), a * self.fade, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None); return; }
            let Ok(b) = self.cx.CreateBitmapBrush(&p.0, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR }), None) else { return };
            b.SetTransform(&m);
            b.SetOpacity(a * self.fade);
            self.cx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }, &b);
        }
    }

    // ── words ──

    /// How big `s` comes out. `width` 0: as wide as it likes.
    pub fn size(&mut self, s: &str, f: Face, width: f32) -> (f32, f32) { let n = self.frame; self.ty.lay(s, &f, width, n).map_or((0.0, 0.0), |l| (l.w, l.h)) }
    pub fn wide(&mut self, s: &str, f: Face) -> f32 { self.size(s, f, 0.0).0 }

    /// Top left at x, y. Returns how wide and tall it came out.
    pub fn text(&mut self, s: &str, f: Face, x: f32, y: f32, width: f32, c: Rgb, a: f32) -> (f32, f32) {
        if s.is_empty() || a * self.fade <= 0.002 { return self.size(s, f, width); }
        let n = self.frame;
        let Some((l, w, h)) = self.ty.lay(s, &f, width, n).map(|l| (l.layout.clone(), l.w, l.h)) else { return (0.0, 0.0) };
        if self.listen && a * self.fade > 0.3 { let t = self.turned(); self.said.push((s.to_owned(), rect(x * t.M11 + t.M31, y * t.M22 + t.M32, w * t.M11, h * t.M22))); }
        let mut o = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        if f.float { o |= D2D1_DRAW_TEXT_OPTIONS_NO_SNAP; }
        // SAFETY: layout and brush live through the call.
        unsafe { self.cx.DrawTextLayout(pt(x, y), &l, self.dip(c, a), o); }
        (w, h)
    }
    /// One line, its middle on `cy`, leaning on `x`. Cut with "…" past `width`. Returns its width.
    pub fn label(&mut self, s: &str, f: Face, al: Align, x: f32, cy: f32, width: f32, c: Rgb, a: f32) -> f32 {
        let (w, h) = self.size(s, f, width);
        let x = match al { Align::Left => x, Align::Mid => x - w * 0.5, Align::Right => x - w };
        self.text(s, f, x, cy - h * 0.5, width, c, a);
        w
    }
    /// Where letters `from..to` (UTF-16) sit in it: the box round them, on the first line they touch.
    pub fn letters(&mut self, s: &str, f: Face, width: f32, from: u32, to: u32) -> Rect {
        let n = self.frame;
        let Some(l) = self.ty.lay(s, &f, width, n) else { return Rect::default() };
        let (mut x0, mut y0, mut x1, mut y1, mut m) = (0.0, 0.0, 0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: out-pointers are locals.
        unsafe {
            let _ = l.layout.HitTestTextPosition(from, false, &mut x0, &mut y0, &mut m);
            let _ = l.layout.HitTestTextPosition(to.max(1) - 1, true, &mut x1, &mut y1, &mut m);
        }
        if to <= from { x1 = x0; }
        rect(x0, y0, if y1 > y0 { l.w - x0 } else { x1 - x0 }, m.height)
    }
    /// Which letter is under x, y (from the text's corner): a caret position in UTF-16.
    pub fn letter_at(&mut self, s: &str, f: Face, width: f32, x: f32, y: f32) -> u32 {
        let n = self.frame;
        let Some(l) = self.ty.lay(s, &f, width, n) else { return 0 };
        let (mut tail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: out-pointers are locals.
        unsafe { let _ = l.layout.HitTestPoint(x, y, &mut tail, &mut inside, &mut m); }
        m.textPosition + if tail.as_bool() { m.length } else { 0 }
    }
    #[allow(dead_code)]
    pub fn device(&self) -> &ID3D11Device { &self.d3d }
}

/// A tile of noise. Light specks barely there, dark ones a little more: what `overlay` did.
fn grain(cx: &ID2D1DeviceContext) -> Result<ID2D1BitmapBrush1> {
    const N: u32 = 160;
    let mut s = 0x9E37_79B9_u32;
    let px: Vec<u32> = (0..N * N).map(|_| {
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        let v = (s >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
        if v < 0.0 { ((-v * 24.0) as u32) << 24 } else { ((v * 7.0) as u32) * 0x0101_0101 }
    }).collect();
    // SAFETY: the pixels outlive the call and are N * N * 4 bytes.
    unsafe {
        let b = cx.CreateBitmap(D2D_SIZE_U { width: N, height: N }, Some(px.as_ptr().cast()), N * 4, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() })?;
        cx.CreateBitmapBrush(&b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR }), None)
    }
}

impl Drop for Pen {
    // SAFETY: the waitable handle is ours to close. The flush makes D3D let go of the swap
    // chain now instead of someday: the window can only have one, and we may open again.
    fn drop(&mut self) {
        unsafe {
            self.cx.SetTarget(None);
            self.target = None;
            let _ = windows::Win32::Foundation::CloseHandle(self.door);
            if let Ok(c) = self.d3d.GetImmediateContext() { c.ClearState(); c.Flush(); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_reads_our_icons() {
        let p = svg("M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v.01");
        assert_eq!(p.segs.iter().filter(|s| matches!(s, Seg::Move(..))).count(), 3);
        assert!((p.at.0 - 12.0).abs() < 1e-4 && (p.at.1 - 7.01).abs() < 1e-4);
        let q = svg("M7 3h12a2 2 0 0 1 2 2v12");
        assert!((q.at.0 - 21.0).abs() < 1e-3 && (q.at.1 - 17.0).abs() < 1e-3, "{:?}", q.at);
    }

    #[test]
    fn our_weights_are_all_there() {
        let mut t = Type::new().unwrap();
        let mut last = 0.0;
        for w in [400, 550, 700, 800] {
            let l = t.make_layout("Standing by", &face(100.0, w), 0.0).unwrap();
            assert!(l.w > last, "weight {w} is no wider than the one before: DirectWrite picked the same file");
            last = l.w;
        }
    }
}
