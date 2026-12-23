// SPDX-License-Identifier: GPL-2.0-or-later
// sandbox.rs: `divinevoice --sandbox [clip [file...]]`, for working on the window while the
// real one keeps working for you. It runs next to it, hears no keyboard, types
// into nobody's cursor and puts no icon by the clock. With a clip, that clip is
// the microphone; the files after it wait on the Files page. Point %APPDATA% somewhere else and it won't touch your settings.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static IN: OnceLock<(Option<PathBuf>, Vec<PathBuf>)> = OnceLock::new();

pub fn enter(tape: Option<PathBuf>, files: Vec<PathBuf>) { let _ = IN.set((tape, files)); }
pub fn on() -> bool { IN.get().is_some() }
pub fn tape() -> Option<&'static Path> { IN.get()?.0.as_deref() }
#[cfg_attr(not(windows), allow(dead_code))]
pub fn files() -> Vec<PathBuf> { IN.get().map(|x| x.1.clone()).unwrap_or_default() }
