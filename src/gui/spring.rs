// SPDX-License-Identifier: GPL-2.0-or-later
// spring.rs: everything that moves is on one of these. Interrupt it halfway and it
// carries on from where it is, at the speed it had. `resp` is how long it takes,
// `damp` 1 lands dead, under 1 overshoots a little.

use std::sync::atomic::{AtomicBool, Ordering};

/// "Animation effects" off in Windows' settings: everything jumps to where it was going.
pub static CALM: AtomicBool = AtomicBool::new(false);
pub fn calm() -> bool { CALM.load(Ordering::Relaxed) }

#[derive(Clone, Copy, Debug)]
pub struct Spring { pub x: f32, pub to: f32, pub v: f32, k: f32, c: f32 }

impl Spring {
    pub fn new(x: f32, resp: f32, damp: f32) -> Self { let mut s = Self { x, to: x, v: 0.0, k: 0.0, c: 0.0 }; s.feel(resp, damp); s }
    pub fn feel(&mut self, resp: f32, damp: f32) -> &mut Self {
        self.k = (std::f32::consts::TAU / resp).powi(2);
        self.c = 2.0 * std::f32::consts::TAU * damp / resp;
        self
    }
    pub fn go(&mut self, to: f32) { self.to = to; if calm() { self.x = to; self.v = 0.0; } }
    /// Put it somewhere; it heads back to where it was going.
    pub fn put(&mut self, x: f32, v: f32) { if calm() { self.x = self.to; self.v = 0.0; } else { self.x = x; self.v = v; } }
    pub fn jump(&mut self, x: f32) { self.x = x; self.to = x; self.v = 0.0; }
    pub fn rests(&self) -> bool { self.x == self.to && self.v == 0.0 }
    /// true: still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.rests() { return false; }
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 { self.v += (self.k * (self.to - self.x) - self.c * self.v) * h; self.x += self.v * h; }
        if (self.to - self.x).abs() < 0.0008 * self.to.abs().max(1.0) && self.v.abs() < 0.01 { self.x = self.to; self.v = 0.0; }
        true
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn unit(t: f32) -> f32 { t.clamp(0.0, 1.0) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lands_and_then_it_rests() {
        let mut s = Spring::new(0.0, 0.42, 0.84);
        s.go(1.0);
        let n = (1..400).find(|_| !s.step(1.0 / 60.0)).expect("a spring that never lands keeps the GPU awake");
        assert!(s.rests() && s.x == 1.0 && n < 120, "{n} frames");
    }

    /// A stall (debugger, sleep) must not blow it up.
    #[test]
    fn a_long_frame_is_survived() {
        let mut s = Spring::new(0.0, 0.24, 0.6);
        s.go(300.0);
        for _ in 0..60 { s.step(0.064); }
        assert!((s.x - 300.0).abs() < 1.0, "{}", s.x);
    }
}
