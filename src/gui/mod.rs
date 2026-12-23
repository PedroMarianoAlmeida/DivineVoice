// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * gui/mod.rs
 *
 * Version: @(#)gui/mod.rs 0.7.0 2026
 *
 * Description: The Window. No Browser Inside.
 *              Was a WebView2: 300 megabytes of Chromium to show a button. Now
 *              Direct2D, already in every Windows, talking straight to GPU.
 *              Worker threads drop note in box and ring bell. One thread own
 *              window, read notes, paint. Nobody else touch paint.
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

//   draw    Direct2D + DirectWrite: shapes, words, pictures
//   tint    colour maths            look    a theme's variables → colours
//   spring  everything that moves   art     the model covers       wave   sound, drawn
//   snap    the world, copied once per change, so painting never locks
//   app     state, mouse, keys      talk    one dictation, start to finish
//   stage   title bar, rail, hero, transport bar
//   home / pages / bench / about    the pages
//   bits    buttons, menus, fields  player  sound out
//   hud     the bar over the taskbar while you talk          skins   two of its three looks
//   shell   Win32: the window, the loop, the tray, screen readers

#![allow(clippy::too_many_arguments)] // where, how big, what colour, how much of it: that's what drawing is

mod about;
mod app;
mod art;
mod bench;
mod bits;
mod draw;
mod home;
mod hud;
mod look;
mod pages;
mod player;
mod shell;
mod skins;
mod snap;
mod spring;
mod stage;
mod talk;
mod tint;
mod wave;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;

use crate::dsp::Band;
use app::News;

pub use shell::{nudge, run};
use shell::{post, tray_again};

/// Tell the window something, from any thread. Nobody home: it's dropped.
pub fn push<T: Serialize + ?Sized>(ev: &str, data: &T) {
    let v = serde_json::to_value(data).unwrap_or_default();
    if ECHO.load(Ordering::Relaxed) { println!("{}", serde_json::json!({ "ev": ev, "data": v })); }
    post(News::Push(ev.into(), v));
}
fn toast(kind: &str, msg: String) { push("toast", &serde_json::json!({ "kind": kind, "msg": msg })); }

/// `divinevoice race`: the same events as JSON lines on stdout, no window.
static ECHO: AtomicBool = AtomicBool::new(false);
pub fn echo_to_stdout() { ECHO.store(true, Ordering::Relaxed) }

/// "The world changed, look again."
pub fn push_state() { post(News::Refresh) }
/// How loud the microphone is, 0..1, forty times a second while recording.
pub fn level(v: f32) { post(News::Level(v)) }
/// What came in since last time, a hundred slices a second.
pub fn bands(b: &[Band]) { if !b.is_empty() { post(News::Bands(b.to_vec())) } }
/// The model is done: these words, out of this sound. They're on their way to the cursor.
pub fn heard(text: &str, wave: &Arc<Vec<Band>>) { post(News::Heard(text.into(), wave.clone())) }
