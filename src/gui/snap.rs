// SPDX-License-Identifier: GPL-2.0-or-later
// snap.rs: the world as the window last saw it. Taken when a worker says something
// changed, read all frame long: painting never takes a lock and never touches the disk.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use crate::config::{Config, Device};
use crate::models::{self, Engine, Spec, CATALOGUE};
use crate::state::{Download, ModelStatus, State};
use crate::{asr, config, history, perf, transcribe};

/// Your own folder's id, wherever a catalogue id would go.
pub const CUSTOM: &str = "custom";

pub struct Model { pub spec: &'static Spec, pub installed: bool, pub on_disk: u64, pub size: u64 }

pub struct Snap {
    pub cfg:       Config,
    pub status:    ModelStatus,
    /// What dictation runs. None: nothing on disk to run.
    pub active:    Option<&'static str>,
    pub models:    Vec<Model>,
    pub download:  Option<Download>,
    pub driver:    bool,
    pub bus:       bool,
    pub autostart: bool,
    pub history:   Vec<history::Entry>,
    pub perf:      Vec<perf::Entry>,
    pub sum:       perf::Summary,
    pub devices:   Option<Vec<(Device, Result<(), String>)>>,
    pub jobs:      Vec<transcribe::Job>,
    pub preview:   String,
    pub files_on:  bool,
}

/// You picked another model and the worker hasn't got round to it yet: it still says the old
/// one is ready. On the page that would be the new one's name with the old one's numbers.
fn honest(s: ModelStatus, want: &str) -> ModelStatus {
    match &s { ModelStatus::Ready { dir, .. } | ModelStatus::Failed { dir, .. } if dir != want => ModelStatus::Loading { dir: want.to_owned() }, _ => s }
}

impl Snap {
    pub fn take(state: &State) -> Snap {
        let cfg = state.cfg.read().clone();
        let picked = models::which(&cfg.model_dir);
        let active = match picked { Some(s) => s.installed().then_some(s.id), None => config::looks_like_model(&cfg.model_dir).then_some(CUSTOM) };
        let perf = state.perf.list();
        let (jobs, preview, files_on) = transcribe::shelf(state);
        Snap {
            status: honest(state.model.read().clone(), &cfg.model_dir.display().to_string()), active,
            models: CATALOGUE.iter().map(|spec| Model { spec, installed: spec.installed(), on_disk: spec.on_disk(), size: spec.size() }).collect(),
            download: state.download.lock().clone(),
            driver: state.interception.load(Ordering::Acquire), bus: state.bus_connected.load(Ordering::Acquire),
            autostart: crate::autostart::enabled(),
            history: state.history.list(), sum: perf::summarize(&perf), perf,
            devices: asr::devices_known().map(<[_]>::to_vec),
            jobs, preview, files_on, cfg,
        }
    }

    pub fn model(&self, id: &str) -> Option<&Model> { self.models.iter().find(|m| m.spec.id == id) }
    /// The cover on the wall when nothing runs yet: the one config.toml wishes for.
    pub fn wish(&self) -> &'static str { self.active.or_else(|| models::which(&self.cfg.model_dir).map(|s| s.id)).unwrap_or(CATALOGUE[0].id) }
    pub fn name(&self, id: &str) -> String {
        if let Some(m) = self.model(id) { return m.spec.name.replace(" · ", " "); }
        self.cfg.model_dir.file_name().map_or_else(|| "Your own model".into(), |n| n.to_string_lossy().into_owned())
    }
    pub fn langs(&self, id: &str) -> &'static str { self.model(id).map_or("Your own", |m| m.spec.langs) }
    pub fn engine(&self) -> Option<Engine> { self.active.map(|_| models::engine_of(&self.cfg.model_dir)) }
    /// How much of its cover is printed: all of it on disk, some of it coming down.
    pub fn printed(&self, id: &str) -> f32 {
        let Some(m) = self.model(id) else { return 1.0 };
        match &self.download { _ if m.installed => 1.0, Some(d) if d.id == id => d.done as f32 / d.total.max(1) as f32, _ => m.on_disk as f32 / m.size.max(1) as f32 }
    }
    pub fn coming(&self, id: &str) -> Option<&Download> { self.download.as_ref().filter(|d| d.id == id && d.error.is_none()) }
    /// Why `d` can't run `engine` here. None: it can. Still probing counts as can.
    pub fn misfit(&self, d: Device, engine: Option<Engine>) -> Option<String> {
        self.devices.as_ref().and_then(|v| v.iter().find(|x| x.0 == d)).and_then(|x| x.1.as_ref().err().cloned())
            .or_else(|| asr::UNSUPPORTED.iter().find(|(e, x, _)| Some(*e) == engine && *x == d).map(|(_, _, why)| (*why).to_owned()))
    }
    /// The devices worth a button: all three once they've been probed.
    pub fn all_devices(&self) -> Vec<Device> { if self.devices.is_some() { Device::ALL.to_vec() } else { let mut v = vec![Device::Cpu]; if self.cfg.device != Device::Cpu { v.push(self.cfg.device); } v } }
}

pub fn dev_name(d: Device) -> &'static str { match d { Device::Cpu => "CPU", Device::Cuda => "CUDA", Device::DirectMl => "DirectML" } }
pub fn dev_called(label: &str) -> &'static str { Device::ALL.into_iter().find(|d| d.label() == label).map_or("CPU", dev_name) }

/// The plain half of a GPU error; the rest is ONNX Runtime talking to itself.
pub fn gist(why: &str) -> &str { let s = why.split(" (").next().unwrap_or(why); s.split(". ").next().unwrap_or(s) }

pub fn bytes(n: u64) -> String { let n = n as f64; if n >= 1e9 { format!("{:.2} GB", n / 1e9) } else if n >= 1e6 { format!("{:.0} MB", n / 1e6) } else { format!("{:.0} KB", (n / 1e3).ceil()) } }
/// 7:05, 1:02:33.
pub fn clock_len(ms: f64) -> String { let s = (ms / 1000.0).round() as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
pub fn num(x: f64) -> String { if !x.is_finite() { "-".into() } else if x >= 100.0 { format!("{x:.0}") } else { format!("{x:.1}") } }
pub fn millis(v: f64) -> String { if v < 1000.0 { format!("{v:.0} ms") } else if v < 10_000.0 { format!("{:.2} s", v / 1000.0) } else { format!("{:.1} s", v / 1000.0) } }
pub fn count(n: usize, one: &str) -> String { if n == 1 { format!("1 {one}") } else if let Some(s) = one.strip_suffix('y') { format!("{n} {s}ies") } else { format!("{n} {one}s") } }

/// Local time of a Unix-ms stamp: (year, month, day, hour, minute).
pub fn local(ms: u64) -> (u16, u16, u16, u16, u16) {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
    use windows::Win32::System::Time::FileTimeToSystemTime;
    let t = ms * 10_000 + 116_444_736_000_000_000;
    let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut l, mut s) = (FILETIME::default(), SYSTEMTIME::default());
    // SAFETY: plain conversions between locals.
    unsafe { let _ = FileTimeToLocalFileTime(&f, &mut l); let _ = FileTimeToSystemTime(&l, &mut s); }
    (s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute)
}
pub fn hour(ms: u64) -> String { let t = local(ms); format!("{:02}:{:02}", t.3, t.4) }
pub fn day(ms: u64) -> String {
    const M: [&str; 13] = ["", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (t, n) = (local(ms), local(now_ms()));
    if (t.0, t.1, t.2) == (n.0, n.1, n.2) { "Today".into() } else if t.0 == n.0 { format!("{} {}", M[t.1 as usize % 13], t.2) } else { format!("{} {}, {}", M[t.1 as usize % 13], t.2, t.0) }
}
pub fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

// ── the lab notebook: ui/speed.js, measured on one machine ───────────────────

#[derive(serde::Deserialize)]
pub struct Rig { pub cpu: String, pub gpu: String, pub ram: String, pub threads: u32, pub when: String, #[serde(default)] pub note: String }
#[derive(serde::Deserialize, Default)]
pub struct Meas { #[serde(default)] pub idle: f64, #[serde(default)] pub warm: f64, #[serde(default)] pub cold: f64, #[serde(default)] pub load: f64, #[serde(default)] pub long: f64, #[serde(default)] pub long_xrt: f64, #[serde(default)] pub error: Option<String> }
#[derive(serde::Deserialize)]
pub struct Lap { pub id: String, pub name: String, pub wer: Vec<f64>, pub dev: HashMap<String, Meas> }
impl Lap { pub fn avg_wer(&self) -> f64 { self.wer.iter().sum::<f64>() / self.wer.len().max(1) as f64 } }
#[derive(serde::Deserialize)]
pub struct Speed { pub rig: Rig, pub rows: Vec<Lap> }

pub fn speed() -> &'static Speed {
    static S: std::sync::OnceLock<Speed> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        let src = include_str!("../../ui/speed.js");
        let body = src.split_once("window.DV_SPEED =").and_then(|(_, s)| Some(&s[s.find('{')?..=s.rfind('}')?])).unwrap_or("{}");
        serde_json::from_str(body).expect("ui/speed.js is one JSON object; a test reads it too")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_models_numbers_dont_go_on_the_new_one() {
        let ready = ModelStatus::Ready { dir: "a".into(), load_ms: 2540, warmup_ms: 1, device: "cpu".into(), note: None };
        assert!(matches!(honest(ready.clone(), "a"), ModelStatus::Ready { .. }));
        assert!(matches!(honest(ready, "b"), ModelStatus::Loading { dir } if dir == "b"));
        assert!(matches!(honest(ModelStatus::Parked { dir: "a".into() }, "b"), ModelStatus::Parked { .. }));
    }

    #[test]
    fn the_notebook_opens() {
        let s = speed();
        assert_eq!(s.rows.len(), CATALOGUE.len());
        assert!(s.rows.iter().all(|r| models::find(&r.id).is_some() && r.dev["cpu"].idle > 0.0));
    }

    #[test]
    fn numbers_read_like_numbers() {
        assert_eq!(clock_len(425_000.0), "7:05");
        assert_eq!(clock_len(3_753_000.0), "1:02:33");
        assert_eq!(count(1, "entry"), "1 entry");
        assert_eq!(count(3, "entry"), "3 entries");
        assert_eq!(gist("driver too old (error 0x1234)"), "driver too old");
    }
}
