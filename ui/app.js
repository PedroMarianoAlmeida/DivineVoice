// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * app.js
 *
 * Version: @(#)app.js 0.6.0 2026
 *
 * Description: The Settings Page Brain.
 *              No framework. View is pure function: state in, HTML out. One
 *              listener per event type, delegated. Rust is truth; page ask, Rust
 *              answer. Everything user-controlled go through esc(). Trust no one.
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

// No framework. Views are pure functions: state in, HTML string out. Events
// are delegated off `document` via data-act / data-key attributes, so there is
// exactly one listener per event type and zero listener leaks. Rust is the
// source of truth: we send commands, it sends back the new world.
//
//   Rust → us   window.dv.recv({ev, data})
//   us → Rust   ipc('cmd', {...args})
//
// Everything user-controlled goes through esc() before touching innerHTML.
// Transcripts are user-controlled. You are user-controlled. Trust no one.
//
// The whole file is one IIFE: wry's injected bridge already squats on global
// names (it declares `ipc`), and top-level const in a classic script shares
// the global lexical scope. Ask us how we found out. The only export is
// window.dv.
(() => {
'use strict';

// ── plumbing ─────────────────────────────────────────────────────────────

const $ = (sel, root = document) => root.querySelector(sel);
const ipc = (cmd, args = {}) => window.ipc.postMessage(JSON.stringify({ cmd, ...args }));
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) =>
  ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
/// Conditional HTML. Pass a thunk when the HTML dereferences something that
/// only exists if `cond` holds: template literals are eager, and
/// `when(dl, \`${dl.done}\`)` with dl = null is a TypeError, not a no-op.
const when = (cond, html) => (cond ? (typeof html === 'function' ? html() : html) : '');
const fmtBytes = (n) => {
  const u = ['B', 'KB', 'MB', 'GB'];
  const i = Math.min(u.length - 1, Math.floor(Math.log(Math.max(n, 1)) / Math.log(1024)));
  return `${(n / 1024 ** i).toFixed(i >= 2 ? (i === 3 ? 2 : 0) : 0)} ${u[i]}`;
};
const ago = (ms) => {
  const s = Math.max(0, (Date.now() - ms) / 1000);
  return s < 60 ? 'just now' : s < 3600 ? `${s / 60 | 0}m ago` : s < 86400 ? `${s / 3600 | 0}h ago` : `${s / 86400 | 0}d ago`;
};
const clock = (ms) => new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
const day = (ms) => new Date(ms).toLocaleDateString([], { month: 'short', day: 'numeric' });

// ── icons (stroke = currentColor, 24 grid) ──────────────────────────────

const svg = (d) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="square">${d}</svg>`;
const I = {
  core:     svg('<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="8"/><path d="M12 1v3M12 20v3M1 12h3M20 12h3"/>'),
  models:   svg('<path d="M12 2 3 7v10l9 5 9-5V7z"/><path d="M3 7l9 5 9-5M12 12v10"/>'),
  audio:    svg('<rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v4M8 22h8"/>'),
  history:  svg('<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5M12 7v5l3 3"/>'),
  perf:     svg('<path d="M3 20h18"/><path d="M6 16v-3M10 16V8M14 16v-6M18 16V4"/>'),
  bench:    svg('<rect x="3" y="4" width="18" height="16"/><path d="M7 9l3 3-3 3M12 15h5"/>'),
  speed:    svg('<path d="M3 17a9 9 0 0 1 18 0"/><path d="M12 17l5-6M6.5 12.5l-1-1M12 8V6.5M17.5 12.5l1-1"/>'),
  sound:    svg('<path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11"/>'),
  mute:     svg('<path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M17 9l5 6M22 9l-5 6"/>'),
  advanced: svg('<path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><rect x="14" y="4" width="4" height="4"/><rect x="8" y="10" width="4" height="4"/><rect x="16" y="16" width="4" height="4"/>'),
  about:    svg('<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7v.01"/>'),
  globe:    svg('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>'),
  copy:     svg('<rect x="8" y="8" width="13" height="13"/><path d="M16 8V3H3v13h5"/>'),
  // a spec sheet, folded corner: the model's papers (ⓘ panel)
  papers:   svg('<path d="M5 3h10l4 4v14H5z"/><path d="M15 3v4h4M9 11h6M9 15h6M9 7h2"/>'),
  trash:    svg('<path d="M4 7h16M10 11v6M14 11v6M6 7l1 14h10l1-14M9 7V3h6v4"/>'),
  dl:       svg('<path d="M12 3v13M6 10l6 6 6-6M4 21h16"/>'),
  folder:   svg('<path d="M3 6h7l2 2h9v12H3z"/>'),
  refresh:  svg('<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>'),
  // a keyboard with a caret over it: where the words go
  output:   svg('<rect x="2" y="11" width="20" height="10"/><path d="M6 15h1M10 15h1M14 15h1M18 15h0M8 18h8M12 3v5M9.5 5.5 12 8l2.5-2.5"/>'),
  overlay:  svg('<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 14h2l2-4 2 6 2-3h2"/>'),
  // a page with a waveform on it: audio in, text out
  files:    svg('<path d="M6 2h9l5 5v15H6z"/><path d="M15 2v5h5M9.5 13v3M12 10.5v8M14.5 12v5"/>'),
  play:     svg('<path d="M7 4l13 8-13 8z"/>'),
  stop:     svg('<rect x="6" y="6" width="12" height="12"/>'),
  retry:    svg('<path d="M4 13a8 8 0 1 0 2.3-5.7M4 4v5h5"/>'),
  save:     svg('<path d="M4 3h13l3 3v15H4z"/><path d="M8 3v6h8V3M7 21v-7h10v7"/>'),
};

// ── state ────────────────────────────────────────────────────────────────

const S = {
  snap: null,          // last full snapshot from Rust
  mics: [],
  page: 'general',
  learning: false,
  learnErr: null,
  confirm: null,       // "del:<id>" / "clear" — two-click destructive actions
};

const cfg = () => S.snap.config;
const IS_MAC = /Mac|iPhone|iPad/.test(navigator.platform);
document.body.classList.toggle('mac-ui', IS_MAC);
const PRIMARY = IS_MAC ? '⌘' : 'Ctrl';

/// The rail: hex number, the kanji the page wears, and the line on top of it.
/// `line` is HTML we wrote, never user data: the <i> becomes the gradient word.
const PAGES = {
  general:  { name: 'Core',      jp: '核',   icon: I.core,     line: 'Hold it. <i>Say it.</i> Let go.',            view: () => viewGeneral() },
  output:   { name: 'Output',    jp: '出力', icon: I.output,   line: 'How the words <i>land.</i>',                  view: () => viewOutput() },
  overlay:  { name: 'Overlay',   jp: '表示', icon: I.overlay,  line: 'A native overlay needs a <i>native design.</i>', view: () => viewOverlay() },
  filters:  { name: 'Filters',   jp: '整',   icon: I.advanced, line: 'Keep the words. Lose the <i>noise.</i>',      view: () => viewFilters() },
  files:    { name: 'Files',     jp: '書類', icon: I.files,    line: 'Voice notes you <i>won\'t play.</i>',         view: () => viewFiles() },
  models:   { name: 'Models',    jp: '模型', icon: I.models,   line: 'Every brain, <i>all local.</i>',               view: () => viewModels() },
  audio:    { name: 'Audio',     jp: '音',   icon: I.audio,    line: 'What it <i>hears.</i>',                        view: () => viewAudio() },
  perf:     { name: 'Perf',      jp: '性能', icon: I.perf,     line: 'Every clip, <i>timed.</i>',                    view: () => viewPerf() },
  bench:    { name: 'Benchmark', jp: '試験', icon: I.bench,    line: 'Same tape. <i>Graded.</i>',                    view: () => viewBench() },
  speed:    { name: 'Speed',     jp: '速度', icon: I.speed,    line: 'Measured, <i>not guessed.</i>',                view: () => viewSpeed() },
  history:  { name: 'History',   jp: '履歴', icon: I.history,  line: 'What you <i>said.</i>',                        view: () => viewHistory() },
  advanced: { name: 'Advanced',  jp: '詳細', icon: I.advanced, line: 'Knobs for people who <i>read the source.</i>', view: () => viewAdvanced() },
  about:    { name: 'About',     jp: '概要', icon: I.about,    line: '',                                             view: () => viewAbout() },
};
const hexOf = (id) => `0x${String(Object.keys(PAGES).indexOf(id)).padStart(2, '0')}`;

const OUTPUT = [
  { id: 'paste',       name: 'Paste',       how: IS_MAC ? `Clipboard + ${PRIMARY}V. Previous clipboard text is restored when available.` : `Clipboard + ${PRIMARY}V, your clipboard restored after.`, tags: ['local', 'any language', 'instant'] },
  { id: 'unicode',     name: 'Unicode',     how: 'Posts Unicode keystrokes. Clipboard untouched.', tags: ['local', 'any language'] },
  { id: 'paste_plain', name: 'Paste plain', how: `Clipboard + ${PRIMARY}Shift+V, for terminals that support plain paste.`, tags: ['terminals', 'any language'] },
  { id: 'type',        name: 'Type · HID',  how: 'Real scancodes through the Interception driver. Survives Parsec and hardware KVMs.', tags: ['local', 'parsec', 'kvm', 'us-ascii'], hid: true, unavailable: IS_MAC },
];

/// Engine chip text + what it means, for the hover.
const ENG = {
  tdt:      ['TDT', 'token-and-duration transducer: skips silence, fast'],
  unified:  ['RNNT', 'transducer, offline mode: full-clip context'],
  nemotron: ['RNNT·S', 'cache-aware streaming transducer'],
  cohere:   ['AED', 'attention encoder-decoder: big, careful, slower'],
};
const engChip = (e) => `<span class="chip" title="${esc((ENG[e] || [e, ''])[1])}">${esc((ENG[e] || [e])[0])}</span>`;

/// The language picker. Plain ISO codes; Nemotron's locale keys are mapped in Rust.
const LANGS = [['auto', 'Auto-detect'], ['en', 'English'], ['es', 'Spanish'], ['fr', 'French'], ['de', 'German'],
  ['it', 'Italian'], ['pt', 'Portuguese'], ['nl', 'Dutch'], ['pl', 'Polish'], ['ru', 'Russian'], ['uk', 'Ukrainian'],
  ['tr', 'Turkish'], ['el', 'Greek'], ['sv', 'Swedish'], ['da', 'Danish'], ['fi', 'Finnish'], ['no', 'Norwegian'],
  ['cs', 'Czech'], ['ro', 'Romanian'], ['hu', 'Hungarian'], ['ar', 'Arabic'], ['hi', 'Hindi'], ['ja', 'Japanese'],
  ['ko', 'Korean'], ['zh', 'Chinese'], ['vi', 'Vietnamese']];

/// What the language setting does for the model you have loaded right now.
const langHint = () => ({
  tdt: 'Parakeet detects it per clip; this is ignored',
  unified: 'English-only model; this is ignored',
  nemotron: 'Auto works; pinning it is more accurate',
  cohere: "Cohere can't detect: pick yours (auto = English)",
}[activeEngine()] || '');
const activeEngine = () => S.snap.models.find((x) => x.id === S.snap.active_model)?.engine;

/// Optional, third-party, a kernel driver: your call to install, so a link and
/// the three steps, not a bundle. Everything else works without it.
const INTERCEPTION_URL = 'https://github.com/oblitum/Interception/releases';
const driverLink = () => `<a class="link" data-act="url" data-url="${INTERCEPTION_URL}"
  title="1. Download Interception, run install-interception.exe /install as admin&#10;2. Reboot&#10;3. Put library\\x64\\interception.dll next to divinevoice.exe">install it →</a>`;

const MODE_TEXT = {
  idle: 'Standing by',
  recording: 'Recording',
  transcribing: 'Transcribing',
  injecting: 'Typing',
};
/// Same four states in the terminal's second language: [crown pill, stage line].
const MODE_JP = {
  idle:         ['待機', '待機中 · ready'],
  recording:    ['録音', '録音中 · listening'],
  transcribing: ['変換', '変換中 · thinking'],
  injecting:    ['入力', '入力中 · typing'],
};

// ── shared view bits ─────────────────────────────────────────────────────

const keycaps = (binding, size = '') => `<span class="keys ${size}">${
  String(binding).split(/\+(?!$)/).map((k) => `<kbd>${esc(IS_MAC && k === 'Win' ? '⌘' : k)}</kbd>`).join('<span class="plus">+</span>')
}</span>`;

/// Page head: the kanji in outline, `0x00 · CORE`, a line with one gradient
/// word, then the sub. `title` is kept for the pages that pass one; the rail
/// already knows the rest.
const head = (title, sub) => {
  const p = PAGES[S.page];
  if (IS_MAC) return `<header class="mac-page-head"><h1>${esc(title)}</h1>${when(sub, `<p>${sub}</p>`)}</header>`;
  const line = p.line ? p.line.replace(/<i>(.*?)<\/i>/, '<span class="grad">$1</span>') : esc(title);
  return `<header class="page-head"><span class="hx">${p.jp}</span><p class="hn">${hexOf(S.page)} · ${esc(p.name.toUpperCase())}</p>
    <h1>${line}</h1>${when(sub, `<p class="sub">${sub}</p>`)}</header>`;
};
/// Card title with its kanji, the terminal way.
const h2 = (title, jp, extra = '') => `<h2>${title}${when(jp, ` <b class="j">${jp}</b>`)}${extra}</h2>`;

const sw = (key, on, label) =>
  `<label class="switch"><input type="checkbox" data-key="${key}" ${on ? 'checked' : ''}><i></i><span>${label}</span></label>`;

/// Number field with our own −/+ stepper (the native spinner is a white
/// Windows 95 artefact that no theme can reach). Shift-click steps ×10.
const STEP = { min_ms: 50, max_ms: 1000, paste_settle_ms: 10, history_max: 10, perf_max: 8 };
const num = (key, val, unit, hint, min = 0, max = 999999) => `
  <div class="field"><label class="label" for="f-${key}">${esc(key.replace(/_/g, ' '))}</label>
    <div class="unit"><div class="stepper">
      <button class="st" data-act="step" data-for="f-${key}" data-d="-1" aria-label="decrease ${key}">−</button>
      <input id="f-${key}" type="number" data-key="${key}" data-num value="${esc(val)}" min="${min}" max="${max}" step="${STEP[key] || 1}">
      <button class="st" data-act="step" data-for="f-${key}" data-d="1" aria-label="increase ${key}">+</button>
    </div><span>${unit}</span></div>
    ${when(hint, `<div class="hint">${hint}</div>`)}</div>`;

/// Native <select> with our chevron — selects can't have ::after, the wrapper can.
const select = (key, optionsHtml, style = '') =>
  `<span class="select" style="${style}"><select data-key="${key}">${optionsHtml}</select></span>`;

const meter = (label, n) =>
  `<span class="label">${label}</span><span class="meter">${[1, 2, 3, 4, 5].map((i) => `<i class="${i <= n ? 'f' : ''}"></i>`).join('')}</span>`;

const activeModelName = () => {
  const s = S.snap;
  const m = s.models.find((x) => x.id === s.active_model);
  if (m) return m.name;
  if (!s.custom_model) return 'No model yet';
  const dir = s.model.dir || cfg().model_dir || '';
  return `Custom · ${dir.split(/[\\/]/).filter(Boolean).pop() || dir}`;
};

// Where Parakeet runs. Rust probes each once at startup (a real session with
// error_on_failure, see asr.rs) and ships {device, ok, reason}.
const DEV = { cpu: 'CPU', cuda: 'CUDA', directml: 'DirectML' };
const DEV_LONG = { cpu: 'CPU', cuda: 'CUDA · NVIDIA', directml: 'DirectML · any GPU' };
// null = Rust is still probing (a second or two at startup): assume the
// configured one works rather than flash it as unavailable.
const devices = () => S.snap.devices || [...new Set(['cpu', cfg().device])].map((device) => ({ device, ok: true }));
const devOk = (d) => devices().find((x) => x.device === d)?.ok ?? d === 'cpu';
/// Can the ACTIVE model run on device `d`? null = yes, else the reason (from
/// Rust's known-bad table: e.g. Cohere/Nemotron on DirectML).
const misfit = (d) => (S.snap.unsupported || []).find((u) => u.engine === activeEngine() && u.device === d)?.why || null;
/// A device button: unavailable on this machine, or unsupported by this model, both greyed with the why.
const devBtn = (d, on) => {
  const why = !d.ok ? `unavailable: ${d.reason}` : misfit(d.device);
  return `<button class="${on ? 'on' : ''}" ${why ? 'disabled' : `data-act="set" data-k="device" data-v="${d.device}"`}
    title="${esc(why || (d.device === 'cpu' ? 'CPU · the default, works everywhere' : DEV_LONG[d.device]))}">${DEV[d.device]}</button>`;
};

/// The plain-English half of a GPU error; the raw ORT dump lives in the tooltip.
const gist = (why) => String(why || '').split(' (')[0];

const modelState = () => {
  const m = S.snap.model;
  return {
    loading: { cls: 'warn', text: 'loading…' },
    ready:   { cls: m.note ? 'warn' : 'ok', text: `${DEV[m.device] || m.device} · ${m.load_ms} ms load` },
    missing: { cls: 'err',  text: 'download one to start' },
    parked:  { cls: 'warn', text: 'parked · GPU race borrowed the VRAM' },
    failed:  { cls: 'err',  text: 'failed to load' },
  }[m.state] || { cls: '', text: m.state };
};

// ── pages ────────────────────────────────────────────────────────────────

/// What the stage says under the state word, per mode.
function stageHint() {
  const mode = S.snap.status.mode;
  const toggle = cfg().hotkey_mode === 'toggle';
  return mode === 'idle'
    ? `${toggle ? 'Tap' : 'Hold'} ${keycaps(cfg().hotkey, 'small')} ${toggle ? 'to start, tap again to send.' : 'and talk. Let go to send.'}`
    : mode === 'recording' ? (toggle ? 'Listening. Tap the shortcut again to send.' : 'Listening. Let go to send.')
    : mode === 'transcribing' ? 'Parakeet is chewing on it…' : 'Putting words in your cursor.';
}

/// The window that got the text, as far as we know it: what the last runs
/// delivered, in numbers (Perf's rule: never your words). With History on,
/// the newest transcript sits under them, because you asked us to keep it.
function tgtBody(fresh = false) {
  const runs = (S.snap.perf?.entries || []).slice(0, 4).reverse();
  // `heard` arrives before injection completes. Keep it separately from
  // history: history is optional, while the Core read-along is always live.
  const last = S.lastHeard || (cfg().history ? S.snap.history[0]?.text : null);
  const lines = runs.map((e, i) => `<div class="ln ${fresh && i === runs.length - 1 ? 'new' : ''}"><span class="pr">❯</span> deliver --${esc(e.mode.replace('_', '-'))} · ${e.words} word${e.words === 1 ? '' : 's'} · ${(e.audio_ms / 1000).toFixed(1)}s → <b>${f1(e.total_ms)} ms</b></div>`).join('');
  return `${lines || '<div class="ln">nothing delivered yet</div>'}
    ${when(last, () => `<div class="tx ${fresh ? 'new' : ''}">${esc(typeof last === 'string' ? last : last.text)}</div>`)}
    <div class="ln"><span class="pr">❯</span> <span class="cur"></span></div>`;
}

function stageHtml() {
  const mode = S.snap.status.mode, c = cfg(), ms = modelState();
  const lat = S.snap.perf?.entries[0]?.total_ms;
  return `<section class="stage" id="stage">
    <div class="tone"></div><canvas id="scope" aria-hidden="true"></canvas>
    <div class="stl">
      <span class="label">status<b>状態</b></span>
      <div class="state" id="state">${esc(MODE_TEXT[mode] || mode)}</div>
      <div class="statej" id="statej">${MODE_JP[mode]?.[1] || ''}</div>
      <p class="sth" id="sth">${stageHint()}</p>
      <div class="lat"><span>release → text</span><span class="big"><b class="odo" id="lat" data-odo="${lat == null ? '—' : Math.round(lat)}" data-k="lat"></b></span><span>ms</span>
        <span class="chip" title="${esc(langHint())}">${I.globe}${esc(c.language)}</span></div>
      <div class="run-metrics" id="run-metrics">${runMetrics()}</div>
      <div class="st-foot">
        <div class="status-line"><span class="dot ${ms.cls}"></span>${esc(activeModelName())}</div>
        ${when(!IS_MAC, () => `<label class="switch" title="Starts in the tray when you log in."><input type="checkbox" data-act="autostart" ${S.snap.autostart ? 'checked' : ''}><i></i><span>Start at login</span></label>`)}
      </div>
    </div>
    <div class="mic" id="mic" aria-hidden="true"><span class="wav"></span><span class="wav"></span><span class="wav"></span><span class="ring"></span>
      <span class="core">${I.audio}</span><span class="tag">${c.hotkey_mode === 'toggle' ? 'TAP' : 'HOLD'} ${keycaps(c.hotkey, 'small')}</span></div>
    <div class="tgt" id="tgt">
      <div class="tbar"><i></i><i></i><i></i><span class="tn">your cursor · last delivered</span><a class="chip link" data-act="page" data-page="output" title="change how it types">${esc(c.inject_mode.replace('_', ' ').toUpperCase())}</a></div>
      <div class="tbody" id="tgt-body">${tgtBody()}</div>
      <div class="tfoot">${c.history ? 'history on: the newest words stay here' : 'numbers only · turn on History to see the words'}</div>
    </div>
  </section>`;
}

const readAlong = (text) => String(text || '').split(/(\s+)/).map((part, i) =>
  /^\s+$/.test(part) ? esc(part) : `<span style="--word:${i}">${esc(part)}</span>`).join('');

// These are measured by Rust's stopwatch, not inferred from browser timings.
const runMetrics = () => {
  const e = S.snap?.perf?.entries?.[0];
  if (!e) return '<span>last run · waiting for your first dictation</span>';
  const throughput = wps(e);
  return `<span>last run</span><b>${e.words} words</b><b>${f1(e.inject_ms)} ms delivery</b><b>${f1(throughput)} words/s</b>`;
};

const coreReadAlong = () => {
  if (!S.lastHeard) return '<span class="dim">Release a dictation to read it here before it lands at your cursor.</span>';
  return readAlong(S.lastHeard);
};

/// Tiny live demos: how each output mode puts "hello world" in a window.
const DEMO = {
  paste:       `<span class="pr">❯</span> <span class="d-paste">hello world</span><br><span class="dim">${PRIMARY.toLowerCase()}v</span>`,
  unicode:     '<span class="pr">❯</span> <span class="d-type">hello world</span><span class="d-cur"></span><br><span class="dim">unicode key events</span>',
  paste_plain: `<span class="pr">❯</span> <span class="d-paste">hello world</span><br><span class="dim">${PRIMARY.toLowerCase()}shift+v</span>`,
  type:        '<span class="d-hid">0x23 0x12 0x26 0x26 0x18 0x39 0x11 0x18 0x13 0x26 0x20</span><span class="d-type">hello world</span>',
};
const OUT_JP = { paste: '貼付', unicode: '文字', paste_plain: '素貼', type: '打鍵' };

function viewOutput() {
  const c = cfg();
  const tiles = OUTPUT.map((o) => {
    const hidOff = o.hid && (o.unavailable || !S.snap.interception);
    return `<button class="tile rim ${c.inject_mode === o.id ? 'on' : ''}" data-act="set" data-k="inject_mode" data-v="${o.id}" ${o.unavailable ? 'disabled title="Not available on macOS"' : ''}>
      <span class="radio"></span>
      <span class="t-name">${esc(o.name)} <b>${OUT_JP[o.id] || ''}</b>${when(o.hid, hidOff ? '<span class="pill err">driver off</span>' : '<span class="pill ok">driver on</span>')}</span>
      <span class="t-how">${esc(o.how)}${when(hidOff, () => o.unavailable ? ' Type mode is not available on macOS; use Paste or Unicode.' : ` Without the driver it falls back to Unicode. ${driverLink()}`)}</span>
      <span class="demo" aria-hidden="true">${DEMO[o.id] || ''}</span>
      <span class="t-tags">${o.tags.map((t) => `<span class="chip">${t}</span>`).join('')}</span>
    </button>`;
  }).join('');
  return `${head('Output', 'Pick how the text gets from us to your cursor. Each card shows it happening.')}
    <div class="tiles big">${tiles}</div>
    <section class="card" style="margin-top:14px">
      ${h2('Typing', '打鍵')}
      <p class="desc">${IS_MAC ? 'Set how long to wait before restoring clipboard text after Paste.' : 'Unicode/Type speed and the Paste clipboard dance. Same knobs as Advanced.'}</p>
      <div class="grid2">
        ${when(!IS_MAC, () => num('type_delay_ms', c.type_delay_ms, 'ms/char', '0 = flat out · 5 = KVM-safe', 0, 100))}
        ${num('paste_settle_ms', c.paste_settle_ms, 'ms', 'before clipboard restore', 0, 2000)}
      </div>
    </section>`;
}

// The recognizer is deliberately left alone. These tiny, explicit rules run
// after transcription and before delivery, so a person can see and control
// exactly what is removed from their words.
function viewFilters() {
  const c = cfg(), words = c.filter_words || [];
  const custom = words.length
    ? `<div class="filter-words">${words.map((word, i) => `<span class="filter-word"><b>${esc(word)}</b><button class="filter-x" data-act="filter_remove" data-index="${i}" aria-label="Stop removing ${esc(word)}">×</button></span>`).join('')}</div>`
    : '<p class="desc" style="margin:12px 0 0">No custom words yet.</p>';
  return `${head('Filters', 'Small local rules clean up a transcript before it reaches your cursor.')}
    <section class="card">
      ${h2('Clean-up', '整')}
      <p class="desc">Turn this off to deliver the recognizer’s raw words exactly as heard.</p>
      <div class="row">${sw('filters', c.filters, 'Clean dictated text')}</div>
      <fieldset class="filter-rules ${c.filters ? '' : 'off'}" ${c.filters ? '' : 'disabled'} aria-label="Clean-up rules">
        <div class="row">${sw('filter_sounds', c.filter_sounds, 'Remove filler sounds')}<span class="dim">um, uh, er in English</span></div>
        <div class="row">${sw('filter_stutters', c.filter_stutters, 'Collapse repeated words')}<span class="dim">repeated short words</span></div>
        <div class="row">${sw('filter_padding', c.filter_padding, 'Trim padding words')}<span class="dim">phrases between commas</span></div>
      </fieldset>
    </section>
    <section class="card">
      ${h2('Your words', '語')}
      <p class="desc">Words or short phrases to remove. They are stored locally with the rest of your settings.</p>
      <div class="row"><input id="filter-word" type="text" placeholder="for example: you know" style="flex:1" autocomplete="off">
        <button class="btn primary" data-act="filter_add">Add</button></div>
      ${custom}
    </section>`;
}

// The native cover uses one fan feather per language for Parakeet Ultra.
// Coordinates and alternating feathers follow gui/art.rs; SVG keeps it sharp
// at both cover and rail sizes.
let artSerial = 0;
function modelArt(id) {
  const artId = `model-art-${++artSerial}`;
  let shapes;
  const n = Math.max(1, Math.min(60, parseInt(S.snap.models.find((m) => m.id === id)?.langs, 10) || 1));
  if (id === 'parakeet-ultra') {
    shapes = Array.from({ length: n }, (_, i) => {
      const k = i / Math.max(1, n - 1), bow = Math.sin(Math.PI * k);
      const a = (0.985 + 0.53 * k) * 180, len = 74 + 36 * bow + (i % 2 ? 7 : 0), w = 6.2 + 2 * bow;
      return `<g transform="translate(105 105) rotate(${a})"><path d="M5 0 C${len*.4} ${-w*.5} ${len*.7} ${-w*1.25} ${len-w*.7} ${-w} A${w} ${w} 0 0 1 ${len-w*.7} ${w} C${len*.7} ${w*1.25} ${len*.4} ${w*.5} 5 0Z" fill="url(#${artId}-${i % 2})"/><ellipse cx="${len-w*.8}" cy="0" rx="${w*.62}" ry="${w*.5}" fill="var(--art-ground)"/><circle cx="${len-w*.68}" r="${w*.24}" fill="var(--fg)" opacity=".45"/></g>`;
    }).join('');
  } else if (id === 'cohere-transcribe') {
    shapes = Array.from({ length: n }, (_, i) => { const r = 52 * (1 - i / (n + .6)); return `<circle cx="50" cy="${98-r}" r="${r}" fill="${i%2 ? 'var(--wine)' : 'var(--io-cat-5, var(--g1))'}"/>`; }).join('');
  } else if (id === 'parakeet-v3') {
    shapes = Array.from({ length: n }, (_, i) => `<path d="M50 40 Q39.6 18.3 50 6 Q60.4 18.3 50 40Z" transform="rotate(${i*360/n} 50 50)" fill="${i%2 ? 'var(--io-cat-8, var(--g1))' : 'var(--io-cat-4, var(--acc))'}"/>`).join('') + '<circle cx="50" cy="50" r="5.5" fill="var(--fg)"/>';
  } else if (id === 'parakeet-unified' || id === 'parakeet-unified-int8') {
    const feather = '<path d="M10 98 C12 62 30 20 90 4 C96 50 66 86 20 86Z" fill="var(--io-cat-10, var(--acc))"/><path d="M10 98 C26 66 50 36 90 4 C96 50 66 86 20 86Z" fill="var(--io-cat-7, var(--g1))"/><path d="M8 102 C26 66 50 36 90 4" fill="none" stroke="var(--fg)" stroke-width="1.4"/>';
    if (id === 'parakeet-unified-int8') {
      // The native int8 cover samples the same feather into a 16×16 grid.
      const poly = [], bez = (a,b,c,d,t) => (1-t)**3*a + 3*(1-t)**2*t*b + 3*(1-t)*t*t*c + t**3*d;
      for (let i=0;i<=40;i++) { const t=i/40; poly.push([bez(.1,.12,.3,.9,t),bez(.98,.62,.2,.04,t)]); }
      for (let i=0;i<=40;i++) { const t=i/40; poly.push([bez(.9,.96,.66,.2,t),bez(.04,.5,.86,.86,t)]); }
      const inside = (x,y) => { let yes=false; for (let i=0,j=poly.length-1;i<poly.length;j=i++) { const a=poly[i], b=poly[j]; if ((a[1]>y)!==(b[1]>y) && x<(b[0]-a[0])*(y-a[1])/(b[1]-a[1])+a[0]) yes=!yes; } return yes; };
      shapes = Array.from({length:256}, (_,i) => { const x=i%16,y=Math.floor(i/16); return inside((x+.5)/16,(y+.5)/16) ? `<rect x="${x*6.25}" y="${y*6.25}" width="5.625" height="5.625" fill="${x+y>16 ? 'var(--io-cat-7, var(--g1))' : 'var(--io-cat-10, var(--acc))'}"/>` : ''; }).join('');
    } else shapes = feather;
  } else if (id === 'nemotron-3.5' || id === 'nemotron-en') {
    // A pair of quarter turns is shared by the native bundle and ribbon.
    const bend = (d) => { const r=23.5; return `M-70 ${50+r+d} L${50-r} ${50+r+d} A${r+d} ${r+d} 0 0 0 ${50+d} 50 A${r-d} ${r-d} 0 0 1 ${50+r} ${50-r+d} L170 ${50-r+d}`; };
    shapes = id === 'nemotron-en' ? `<path d="${bend(0)}" fill="none" stroke="var(--io-cat-3, var(--acc))" stroke-width="40"/><path d="${bend(0)}" fill="none" stroke="var(--io-cat-6, var(--g1))" stroke-width="2.8"/>` : Array.from({length:n},(_,i) => `<path d="${bend((i/Math.max(1,n-1)-.5)*43)}" fill="none" stroke="${i<n/2 ? 'var(--io-cat-2, var(--acc))' : 'var(--io-cat-6, var(--g1))'}" stroke-width=".66"/>`).join('');
  } else {
    // Custom folders use the native seven-finger hand mark.
    shapes = Array.from({length:7}, (_,i) => { const k=i/6, h=24+62*Math.sin(Math.PI*(.12+.76*k)); return `<rect x="${13+k*67}" y="${96-h}" width="7.5" height="${h}" rx="4" fill="${i%2 ? 'var(--g1)' : 'var(--acc)'}"/><circle cx="${16.75+k*67}" cy="${99.75-h}" r="1.8" fill="var(--fg)"/>`; }).join('');
  }
  const gradients = id === 'parakeet-ultra' ? `<defs><linearGradient id="${artId}-0" x1="0" y1="0" x2="0" y2="1" gradientUnits="objectBoundingBox"><stop stop-color="var(--art-ground)"/><stop offset=".42" stop-color="var(--art-shadow)"/><stop offset="1" stop-color="var(--acc)"/></linearGradient><linearGradient id="${artId}-1" x1="0" y1="0" x2="0" y2="1" gradientUnits="objectBoundingBox"><stop stop-color="var(--art-ground)"/><stop offset=".42" stop-color="var(--art-warm)"/><stop offset="1" stop-color="var(--g1)"/></linearGradient></defs>` : '';
  return `<svg class="model-art" viewBox="0 0 100 100" aria-hidden="true">${gradients}${shapes}</svg>`;
}

// Port of the native three-band silhouette: interpolate each band across the
// available width and vary its upper and lower edges independently.
function waveContours(bands, width, height, columns = 180) {
  if (bands.length < 2) return [];
  const paths = [[], [], []], center = height / 2;
  for (let i = 0; i <= columns; i++) {
    const pos = i * (bands.length - 1) / columns, j = Math.floor(pos), f = pos - j;
    const a = bands[j], b = bands[Math.min(j + 1, bands.length - 1)];
    const hash = Math.imul(j, 0x9e3779b1) >>> 0, h = Math.imul(hash ^ (hash >>> 15), 0x85ebca77) >>> 0;
    const up = .66 + ((h >>> 8) & 255) / 255 * .34, down = .5 + ((h >>> 16) & 255) / 255 * .4;
    for (let k = 0; k < 3; k++) {
      const v = Math.max(0, Math.min(1, Number(a[k]) * (1-f) + Number(b[k]) * f || 0));
      const amplitude = Math.max(.6, v * [1, .86, .72][k] * center);
      paths[k].push([i * width / columns, center - amplitude * up, center + amplitude * down]);
    }
  }
  return paths.map((points) => `${points.map((p, i) => `${i ? 'L' : 'M'}${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join(' ')} ${points.slice().reverse().map((p) => `L${p[0].toFixed(1)} ${p[2].toFixed(1)}`).join(' ')} Z`);
}

function coreWave(packed) {
  const values = String(packed || '').match(/[0-9a-f]{2}/gi)?.map((x) => parseInt(x, 16) / 255) || [];
  const bands = Array.from({length: Math.floor(values.length / 3)}, (_, i) => values.slice(i * 3, i * 3 + 3));
  const paths = waveContours(bands, 180, 32);
  return `<svg class="core-wave" viewBox="0 0 180 32" preserveAspectRatio="none" aria-hidden="true">${paths.length ? paths.map((d, i) => `<path class="wave-band wave-band-${i}" d="${d}"/>`).join('') : '<path class="wave-flat" d="M0 16H180"/>'}</svg>`;
}

function macCoreRows() {
  const history = cfg().history;
  const rows = history ? S.snap.history : (S.snap.perf?.entries || []).filter((e) => e.words > 0);
  if (!rows.length) return '<p class="core-empty">Nothing yet. Use your shortcut in any window and say something.</p>';
  return rows.slice(0, 30).map((e) => {
    const perf = history ? (S.snap.perf?.entries || []).find((p) => Math.abs(p.audio_ms - e.audio_ms) < 1.5 && Math.abs(p.id - e.id) < 120000) : e;
    return `<div class="core-row"><span class="core-when">${esc(ago(e.id))}</span><span class="core-text">${esc(history ? e.text : `${e.words} words`)}</span>${coreWave(e.wave)}<span class="core-duration">${(e.audio_ms/1000).toFixed(1)} s</span><span class="core-time">${perf ? `${Math.round(perf.total_ms)} ms` : ''}</span>${history ? `<button class="core-copy" data-act="copy" data-id="${esc(e.id)}" aria-label="Copy transcript">${I.copy}</button>` : ''}</div>`;
  }).join('');
}

function viewMacCore() {
  const c = cfg(), m = S.snap.model, inst = installed();
  const langs = LANGS.map(([k,n]) => `<option value="${k}" ${c.language === k ? 'selected' : ''}>${n}</option>`).join('');
  const models = [...(S.snap.custom_model || !inst.some((x) => x.id === S.snap.active_model) ? [`<option value="" selected disabled>${esc(activeModelName())}</option>`] : []), ...inst.map((x) => `<option value="${esc(x.id)}" ${x.id === S.snap.active_model ? 'selected' : ''}>${esc(x.name)}</option>`)].join('');
  return `<section class="mac-hero" id="stage"><div class="mac-cover">${modelArt(S.snap.active_model)}</div>
    <div class="mac-model-line"><b>${esc(activeModelName())}</b> on ${esc(DEV[m.device] || m.device || 'CPU')}, ${esc(LANGS.find(([id]) => id === c.language)?.[1] || c.language)}</div>
    <div class="state" id="state">${esc(MODE_TEXT[S.snap.status.mode] || S.snap.status.mode)}</div><span id="statej" hidden></span><p class="sth" id="sth">${stageHint()}</p></section>
    <section class="mac-strip"><div><span class="mac-label">Shortcut</span><div class="mac-controls"><div class="seg" aria-label="Shortcut mode"><button class="${c.hotkey_mode === 'hold' ? 'on' : ''}" data-act="set" data-k="hotkey_mode" data-v="hold">Hold</button><button class="${c.hotkey_mode === 'toggle' ? 'on' : ''}" data-act="set" data-k="hotkey_mode" data-v="toggle">Toggle</button></div><button class="mac-change" data-act="learn">${S.learning ? 'Cancel' : 'Change keys'}</button></div><span class="mac-hint">${S.learning ? 'Press your new shortcut. Esc cancels.' : esc(S.learnErr || (c.hotkey_mode === 'hold' ? 'Let go to send.' : 'Press to start, press to send.'))}</span></div>
    <div><span class="mac-label">Device</span><div class="seg devs" aria-label="Device">${devices().filter((d) => d.device === 'cpu').map((d) => devBtn(d, c.device === d.device)).join('')}</div><span class="mac-hint">${m.state === 'ready' && m.note ? esc(gist(m.note)) : 'Runs on your Mac CPU.'}</span></div>
    <div><span class="mac-label">Model and language</span><div class="mac-controls"><span class="select mac-model-select"><span class="mac-select-art">${modelArt(S.snap.active_model)}</span><select data-model-use aria-label="Model">${models}</select></span><span class="select"><select data-key="language" aria-label="Language" title="${esc(langHint())}">${langs}</select></span></div></div></section>
    <section class="mac-dictations"><div class="mac-dictations-head"><h2>Dictations</h2>${!c.history ? sw('history', false, 'Keep what I say') : ''}</div><div id="core-rows">${macCoreRows()}</div></section>`;
}

function viewGeneral() {
  if (IS_MAC) return viewMacCore();
  const c = cfg();
  const learn = S.learning
    ? `<div class="learning"><span class="rec"></span>Press your new shortcut now… <span class="spacer"></span><kbd>Esc</kbd>&nbsp;cancels</div>`
    : when(S.learnErr, () => `<div class="learning err">${esc(S.learnErr)}</div>`);
  const keys = keycaps(c.hotkey, 'big').replace('class="keys big', `class="keys big${S.learning ? ' rec' : ''}${S.slam ? ' slam' : ''}`);
  S.slam = false;

  return `${head('Core', 'The words land wherever your cursor is. Nothing leaves this machine.')}
    ${stageHtml()}
    <section class="card read-along" aria-live="polite">
      ${h2('Released transcript', '読')}
      <p class="desc">The final local transcript, shown while delivery completes. It is not retained unless History is on.</p>
      <div class="read-words" id="read-words">${coreReadAlong()}</div>
    </section>
    <div class="g2">
      <section class="card">
        ${h2('Shortcut', '鍵')}
        <p class="desc" style="margin:0">${c.hotkey_mode === 'hold' ? 'Hold to talk, release to send.' : 'Tap to start, tap again to send.'} Any chord works, even a lone <span class="mono">RAlt</span>.</p>
        <div class="keys-row">${keys}${when(S.learning, '<span class="keys"><span class="ask">press it…</span></span>')}</div>
        <div class="crow">
          <div class="seg" title="Hold: walkie-talkie. Toggle: for monologues.">
            <button class="${c.hotkey_mode === 'hold' ? 'on' : ''}" data-act="set" data-k="hotkey_mode" data-v="hold">Hold</button>
            <button class="${c.hotkey_mode === 'toggle' ? 'on' : ''}" data-act="set" data-k="hotkey_mode" data-v="toggle">Toggle</button>
          </div>
          <span class="spacer"></span>
          <button class="btn ${S.learning ? '' : 'primary'}" data-act="learn">${S.learning ? 'Cancel' : 'Rebind'}</button>
        </div>
        ${learn}
      </section>
      ${engineCard()}
    </div>`;
}

function viewOverlay() {
  const platform = IS_MAC ? 'macOS' : 'this platform';
  return `${head('Overlay', 'The Windows taskbar overlay is intentionally not ported to WebView.')}
    <section class="card unavailable">
      ${h2('Not available on ' + platform, '表示')}
      <p class="desc">The Windows overlay relies on a click-through Direct2D window. Reusing it on ${platform} would create different window-focus and input behavior, so it is disabled rather than pretending to support it.</p>
      <p class="desc" style="margin-bottom:0">Core still shows the live microphone waveform, released transcript, delivery timing, and last-run metrics in the settings window.</p>
    </section>`;
}

/// Core ▸ Engine: where it runs, which model, what language it listens for.
/// One click swaps CPU ⇄ GPU (the model reloads in the background; dictation
/// keeps working on the old one until the new one is warm).
function engineCard() {
  const c = cfg(), m = S.snap.model, s = S.snap;
  const where = m.state === 'ready' ? `<b>${esc(DEV_LONG[m.device] || m.device)}</b> · ${m.load_ms} ms load` : esc(m.state);
  const segs = devices().map((d) => devBtn(d, c.device === d.device)).join('');
  const langs = LANGS.map(([k, n]) => `<option value="${k}" ${c.language === k ? 'selected' : ''}>${n}</option>`).join('');
  const inst = installed();
  const models = [...(s.custom_model || !inst.some((x) => x.id === s.active_model) ? [`<option value="" selected disabled>${esc(activeModelName())}</option>`] : []),
    ...inst.map((x) => `<option value="${esc(x.id)}" ${x.id === s.active_model ? 'selected' : ''}>${esc(x.name)}</option>`)].join('');
  return `<section class="card eng">
    ${h2('Engine', '機関')}
    <p class="desc" style="margin:0">${m.state === 'missing'
      ? 'No model yet: <a class="link" data-act="page" data-page="models">pick one →</a>'
      : `${esc(activeModelName())} on ${where}`}</p>
    <div class="crow" style="margin-top:14px">
      <div class="seg devs" aria-label="device">${segs}</div>
      <span title="${esc(langHint())}">${select('language', langs, 'width:136px')}</span>
    </div>
    ${when(inst.length > 1, () => `<div class="crow" style="margin-top:10px"><span class="select" style="flex:1"><select data-model-use aria-label="model">${models}</select></span></div>`)}
    <div class="ldline ${esc(m.state)}"><i></i></div>
    ${engineNote()}
  </section>`;
}

/// ⓘ panel: the model's papers, so "should I pick this one?" has an answer.
function modelInfo(m) {
  const f = m.facts;
  const row = (k, v) => when(v, () => `<dt>${k}</dt><dd>${esc(v)}</dd>`);
  return `<div class="model-info">
    <dl class="facts">
      ${row('made by', f.by)}${row('released', f.released)}
      ${row('size', `${f.params} parameters · ${fmtBytes(m.size)} download`)}
      ${row('architecture', f.arch)}${row('license', f.license)}${row('languages', f.languages)}
      ${row('published', f.published)}${row('our race', f.ours)}
    </dl>
    <div class="verdict">
      <div class="v-pick"><b>pick it if</b>${esc(f.pick)}</div>
      <div class="v-skip"><b>skip it if</b>${esc(f.skip)}</div>
    </div>
    <div class="info-foot"><a class="link" data-act="url" data-url="${esc(f.card)}">model card ↗</a><span class="dim">ONNX export: ${esc(m.source)}</span></div>
  </div>`;
}

function modelCard(m) {
  const s = S.snap;
  const active = s.active_model === m.id;
  const dl = s.download && s.download.id === m.id ? s.download : null;
  const busy = dl && !dl.error;
  const confirming = S.confirm === `del:${m.id}`;
  const partial = !m.installed && m.on_disk > 0;

  const actions = active
    ? `<span class="pill act">active</span>`
    : busy ? `<button class="btn ghost" data-act="model_cancel">Cancel</button>`
    : m.installed
      ? `<button class="btn ${confirming ? 'danger' : 'ghost'}" data-act="model_delete" data-id="${m.id}">${I.trash}${confirming ? 'Sure?' : 'Delete'}</button>
         <button class="btn primary" data-act="model_use" data-id="${m.id}">Use</button>`
      : `<button class="btn primary" data-act="model_download" data-id="${m.id}">${I.dl}${dl?.error ? 'Retry' : partial ? 'Resume' : 'Download'}</button>`;

  const pct = dl ? Math.min(100, (dl.done / Math.max(dl.total, 1)) * 100) : 0;
  return `<div class="model rim ${active ? 'active on' : ''}" data-model="${m.id}">
    <div class="model-top">
      <div class="model-id">
        ${when(IS_MAC, () => `<div class="mac-model-art">${modelArt(m.id)}</div>`)}
        <div class="mac-model-copy"><div class="model-name">${esc(m.name)}<span class="chip">${I.globe}${esc(m.langs)}</span>
          ${engChip(m.engine)}
          <span class="size">${fmtBytes(m.size)}${when(partial && !busy, ` · ${fmtBytes(m.on_disk)} here`)}</span></div>
        <div class="model-blurb" title="${esc(m.blurb)} — ONNX export: ${esc(m.source)}">${esc(m.blurb)}</div></div>
      </div>
      <div class="meters">${meter('accuracy', m.accuracy)}${meter('speed', m.speed)}</div>
      <div class="model-acts"><button class="btn ghost info-btn ${S.info === m.id ? 'on' : ''}" data-act="model_info" data-id="${m.id}" title="Who made it, license, published WER, when to pick it" aria-label="details">${I.papers}</button>${actions}</div>
    </div>
    ${when(S.info === m.id, () => modelInfo(m))}
    ${when(busy, () => `<div class="progress"><div class="track"><div class="fill" style="width:${pct}%"></div></div>
      <div class="nums"><span class="dl-pct">${pct.toFixed(1)}%</span><span class="dl-bytes">${fmtBytes(dl.done)} / ${fmtBytes(dl.total)}</span></div></div>`)}
    ${when(dl?.error, () => `<div class="err-line">✕ ${esc(dl.error)}</div>`)}
  </div>`;
}

function viewModels() {
  const s = S.snap;
  const installed = s.models.filter((m) => m.installed);
  const available = s.models.filter((m) => !m.installed);
  const custom = s.custom_model;
  const ms = modelState();
  return `${head('Models', 'All local, CPU or GPU. Nothing you say leaves this machine.')}
    <div class="status-line"><span class="dot ${ms.cls}"></span>${esc(activeModelName())} — ${esc(ms.text)}</div>
    ${when(s.model.error, () => `<div class="err-line" style="padding:8px 0 0">${esc(s.model.error)}</div>`)}
    <div class="fill">
    ${when(custom, () => `<div class="section-label">active · custom folder</div>
      <div class="model rim active on"><div class="model-top">
        <div class="model-id"><div class="model-name">${esc(activeModelName())}<span class="chip">hand-picked</span></div>
          <div class="model-blurb mono">${esc(cfg().model_dir)}</div></div>
        <span></span>
        <div class="model-acts"><button class="btn ghost" data-act="open" data-what="model_dir">${I.folder}Open</button><span class="pill act">active</span></div>
      </div></div>`)}
    ${when(installed.length, () => `<div class="section-label">downloaded</div>${installed.map(modelCard).join('')}`)}
    ${when(available.length, () => `<div class="section-label">available to download</div>${available.map(modelCard).join('')}`)}
    </div>
    <div class="section-label">bring your own · any Parakeet, Nemotron or Cohere ONNX folder</div>
    <div class="row"><input type="text" id="custom-dir" placeholder="${IS_MAC ? '/path/to/model' : 'C:\\path\\to\\model'} (ONNX export)" value="${esc(custom ? cfg().model_dir : '')}" style="flex:1">
      <button class="btn" data-act="model_dir">Use folder</button>
      <button class="btn ghost" data-act="open" data-what="models">${I.folder}Downloads</button></div>`;
}

function viewAudio() {
  const c = cfg();
  const pinned = c.input_device;
  const known = !pinned || S.mics.some((m) => m.toLowerCase().includes(pinned.toLowerCase()));
  const opts = [`<option value="" ${!pinned ? 'selected' : ''}>System default</option>`]
    .concat(S.mics.map((m) => `<option value="${esc(m)}" ${pinned === m ? 'selected' : ''}>${esc(m)}</option>`))
    .concat(pinned && !S.mics.includes(pinned) ? [`<option value="${esc(pinned)}" selected>${esc(pinned)}${known ? '' : ' (not connected)'}</option>`] : [])
    .join('');
  return `${head('Audio', 'Which mic, and how long a clip must be before we bother.')}
    <section class="card">
      ${h2('Microphone', 'マイク')}
      <p class="desc">Pinned by name, so a default-device change cannot hijack you. Unplugged? We fall back to the system default.</p>
      <div class="row">${select('input_device', opts, 'flex:1')}
        <button class="btn ghost" data-act="mics">${I.refresh}Rescan</button></div>
      <span class="label" style="display:block;margin-top:16px">level<b>音量</b> <span class="dim" style="letter-spacing:0;text-transform:none;font-weight:500">· hold ${keycaps(c.hotkey, 'small')} to see it move</span></span>
      ${vuHtml()}
    </section>
    <section class="card">
      ${h2('Clip limits', '長さ')}
      <p class="desc">Shorter than the minimum is a fat-fingered shortcut, not speech.</p>
      <div class="grid2">
        ${num('min_ms', c.min_ms, 'ms', 'discard anything shorter', 0, 5000)}
        ${num('max_ms', c.max_ms, 'ms', 'hard stop, even mid-sentence', 1000, 600000)}
      </div>
    </section>`;
}

function viewHistory() {
  const c = cfg();
  const items = S.snap.history;
  const wave = (packed) => {
    const values = String(packed || '').match(/[0-9a-f]{2}/gi)?.map((x) => parseInt(x, 16) / 255) || [];
    if (values.length < 3) return '';
    const frames = Math.floor(values.length / 3), w = 132, h = 28;
    const bars = Array.from({ length: frames }, (_, i) => {
      const [body, vowel, sibilant] = values.slice(i * 3, i * 3 + 3);
      const energy = Math.min(1, body * .40 + vowel * .35 + sibilant * .50);
      const x = (i + .5) * w / frames, bh = Math.max(1.5, energy * (h - 4));
      return `<path d="M${x.toFixed(1)} ${(h - bh) / 2}v${bh.toFixed(1)}"/>`;
    }).join('');
    return `<svg class="h-wave" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-label="voice shape">${bars}</svg>`;
  };
  const list = items.length
    ? `<div class="hist fill">${items.map((e) => `<div class="h-item ${S.freshHist === e.id ? 'new' : ''}">
        <div class="h-when">${clock(e.id)}<br>${day(e.id)} · ${ago(e.id)}</div>
        <div>${wave(e.wave)}<div class="h-text">${esc(e.text)}</div>
          <div class="h-meta">${(e.audio_ms / 1000).toFixed(1)}s audio → ${e.asr_ms} ms</div></div>
        <div class="h-acts">
          <button class="btn ghost" title="Copy" data-act="copy" data-id="${e.id}">${I.copy}</button>
          <button class="btn ghost danger" title="Delete" data-act="history_delete" data-id="${e.id}">${I.trash}</button>
        </div></div>`).join('')}</div>`
    : `<div class="empty">${c.history ? 'Nothing yet. Say something.' : 'History is off. Nothing is being kept.'}</div>`;
  S.freshHist = null;
  return `${head('History', 'Recent transcripts, on this machine only. Off by default.')}
    <section class="card">
      <div class="row">${sw('history', c.history, 'Keep history')}
        <span class="spacer"></span>
        ${c.history ? num('history_max', c.history_max, 'entries', '', 1, 10000) : ''}
      </div>
    </section>
    <div class="section-label">${items.length} entr${items.length === 1 ? 'y' : 'ies'}
      ${when(items.length, `<button class="btn ${S.confirm === 'clear' ? 'danger' : 'ghost'}" data-act="history_clear">${S.confirm === 'clear' ? 'Really wipe?' : 'Clear all'}</button>`)}</div>
    ${list}`;
}

// ── files ────────────────────────────────────────────────────────────────
//
// Voice notes you don't have time to listen to: drop them (anywhere on the
// window: Rust gets the OS drop with real paths, the page never could), and
// they queue, decode, transcribe. Rust owns the list, the order and the
// merged document (S.snap.files.preview is exactly what Copy and Save write);
// the page only draws it. Progress pushes repaint #f-list / #f-out in place,
// so the ▶ keeps playing and nothing jumps.

const dur = (ms) => {
  const s = Math.round((ms || 0) / 1000);
  return s >= 3600 ? `${s / 3600 | 0}:${String(s / 60 % 60 | 0).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}` : `${s / 60 | 0}:${String(s % 60).padStart(2, '0')}`;
};
const FMT = [['txt', 'TXT'], ['md', 'MD'], ['srt', 'SRT']];
const ORDER = [['name', 'by name'], ['modified', 'by file date'], ['added', 'as dropped']];
const filesView = () => S.snap.files || { jobs: [], preview: '', running: false, audio_ms: 0, exts: [] };
/// The engine the Files tab will load: its own pick, or whatever dictation runs.
const filesEngine = () => {
  const id = cfg().files_model;
  return id && id !== 'active' ? S.snap.models.find((m) => m.id === id)?.engine : activeEngine();
};
S.fplay = { id: null, audio: null };

function filesSetup() {
  const c = cfg(), sel = c.files_model || 'active';
  const others = installed().filter((x) => x.id !== S.snap.active_model);
  const opts = [`<option value="active" ${sel === 'active' ? 'selected' : ''}>${esc(activeModelName())} · same as dictation</option>`,
    ...others.map((x) => `<option value="${esc(x.id)}" ${sel === x.id ? 'selected' : ''}>${esc(x.name)}</option>`)];
  const on = c.files_device || c.device, eng = filesEngine();
  const devs = devices().map((d) => {
    const why = !d.ok ? `unavailable: ${d.reason}` : (S.snap.unsupported || []).find((u) => u.engine === eng && u.device === d.device)?.why;
    return `<button class="${on === d.device ? 'on' : ''}" ${why ? 'disabled' : `data-act="fset" data-k="files_device" data-v='"${d.device}"'`}
      title="${esc(why || `transcribe files on ${DEV_LONG[d.device]}${c.files_device ? '' : ' (same as dictation)'}`)}">${DEV[d.device]}</button>`;
  }).join('');
  const lang = LANGS.find(([k]) => k === c.language)?.[1] || c.language;
  return `<span class="select" style="flex:1;min-width:0"><select data-key="files_model" aria-label="model for files">${opts.join('')}</select></span>
    <span class="seg devs" aria-label="device for files">${devs}</span>
    <a class="chip link" data-act="page" data-page="general" title="language is shared with dictation: change it on Core">${I.globe}${esc(lang)}</a>`;
}

const PHASE = {
  queued:   ['', 'queued'],
  decoding: ['warn', 'decoding'],
  running:  ['warn', 'listening'],
  done:     ['ok', ''],
  failed:   ['err', 'failed'],
  stopped:  ['', 'stopped'],
};

function fileRow(j, merged) {
  const [cls, label] = PHASE[j.phase] || ['', j.phase];
  const busy = j.phase === 'running' || j.phase === 'decoding';
  const pct = j.of ? 100 * j.done / j.of : 0;
  const state = busy
    ? `<span class="b-bar"><i style="width:${j.phase === 'decoding' ? 4 : Math.max(6, pct)}%"></i></span><span class="mono dim">${j.phase === 'decoding' ? 'decoding' : `${j.done}/${j.of}`}</span>`
    : j.phase === 'done'
      ? `<span class="mono dim" title="transcribed in ${(j.asr_ms / 1000).toFixed(1)} s">${f1(j.audio_ms / Math.max(j.asr_ms, 1))}× real-time</span>`
      : `<span class="mono dim">${label}</span>`;
  const words = j.text ? j.text.split(/\s+/).filter(Boolean).length : 0;
  // Second line: what it is and how it went. The name keeps the full width:
  // WhatsApp's names differ only in the timestamp at the very end.
  const sub = [j.audio_ms && dur(j.audio_ms), words && `${words} word${words === 1 ? '' : 's'}`,
    j.model && `${j.model} · ${DEV[j.device] || j.device}`, j.phase !== 'done' && !j.model && fmtBytes(j.bytes)].filter(Boolean).join('  ·  ');
  const playing = S.fplay.id === j.id;
  const act = (a, icon, title, extra = '') => `<button class="btn ghost ${extra}" data-act="${a}" data-id="${j.id}" title="${title}">${icon}</button>`;
  return `<div class="f-row ${j.phase}" data-job="${j.id}">
    <div class="f-top">
      <span class="dot ${cls}"></span>
      <div class="f-id"><div class="f-name" title="${esc(`${j.folder}${j.folder ? '/' : ''}${j.name}`)}">${esc(j.name)}</div>
        <div class="f-sub">${esc(sub)}</div></div>
      <span class="f-state">${state}</span>
      <span class="f-acts">
        ${act('files_play', playing ? I.stop : I.play, playing ? 'stop' : 'listen to the original', playing ? 'on' : '')}
        ${when(j.phase === 'done', () => act('files_copy', I.copy, 'copy this text'))}
        ${when(['failed', 'stopped', 'done'].includes(j.phase), () => act('files_retry', I.retry, j.phase === 'done' ? 'transcribe again (another model?)' : 'try again'))}
        ${act('files_reveal', I.folder, 'show in folder')}
        ${when(!busy, () => act('files_remove', I.trash, 'remove from the list', 'danger'))}
      </span>
    </div>
    ${when(j.phase === 'done' && !merged, () => `<div class="f-text">${j.text ? esc(j.text) : '<span class="dim">(nothing heard)</span>'}</div>`)}
    ${when(j.error, () => `<div class="f-err" title="${esc(j.error)}">✕ ${esc(gist(j.error))}</div>`)}
  </div>`;
}

function filesList() {
  const f = filesView(), c = cfg();
  if (!f.jobs.length) return '';
  const done = f.jobs.filter((j) => j.phase === 'done').length;
  return `<div class="section-label">${f.jobs.length} file${f.jobs.length === 1 ? '' : 's'} · ${done} done${when(f.audio_ms, ` · ${dur(f.audio_ms)} of audio`)}
      <span class="spacer"></span>
      ${when(f.running, `<button class="btn ghost" data-act="files_stop">${I.stop}Stop</button>`)}
      <button class="btn ${S.confirm === 'files' ? 'danger' : 'ghost'}" data-act="files_clear">${S.confirm === 'files' ? 'Really clear?' : 'Clear'}</button></div>
    <div class="f-list">${f.jobs.map((j) => fileRow(j, c.files_merge)).join('')}</div>`;
}

function filesOut() {
  const f = filesView(), c = cfg();
  if (!f.jobs.some((j) => j.phase === 'done')) return '';
  const srt = c.files_format === 'srt';
  const seg = (k, pairs, cur) => `<span class="seg">${pairs.map(([v, label]) =>
    `<button class="${cur === v ? 'on' : ''}" data-act="fset" data-k="${k}" data-v='${JSON.stringify(v)}'>${label}</button>`).join('')}</span>`;
  return `<div class="section-label">output</div>
    <section class="card f-out">
      <div class="row">
        ${seg('files_merge', [[true, 'One document'], [false, 'One per file']], c.files_merge)}
        ${seg('files_format', FMT, c.files_format)}
        <label class="switch ${srt ? 'off' : ''}" title="${srt ? 'subtitles have no room for headers' : 'name and length above each file'}"><input type="checkbox" data-key="files_headers" ${c.files_headers ? 'checked' : ''} ${srt ? 'disabled' : ''}><i></i><span>headers</span></label>
        ${select('files_order', ORDER.map(([v, l]) => `<option value="${v}" ${c.files_order === v ? 'selected' : ''}>${l}</option>`).join(''))}
        <span class="spacer"></span>
        <button class="btn" data-act="files_copy">${I.copy}Copy</button>
        <button class="btn primary" data-act="files_save">${I.save}Save…</button>
      </div>
      ${when(c.files_merge, () => `<div class="term f-term"><div class="term-body f-preview" id="f-preview">${esc(f.preview)}</div></div>`)}
      ${when(!c.files_merge, '<p class="desc" style="margin:10px 0 0">Save… asks for a folder and writes one file per audio, named after it. Copy still takes everything at once.</p>')}
    </section>`;
}

function filesDrop() {
  const d = S.drag, exts = filesView().exts.join(' · ');
  const big = d ? (d.audio ? `Drop ${d.audio} file${d.audio === 1 ? '' : 's'}` : 'Nothing that looks like audio') : 'Drop voice notes here';
  return `${I.files}<b>${big}</b><span class="dim">or click to browse · ${esc(exts)} · folders too</span>`;
}

function viewFiles() {
  return `${head('Files', 'WhatsApp audio you don\'t have time to hear, a recording, a whole podcast. Drop it, read it. Nothing leaves this machine.')}
    <div class="drop ${S.drag ? 'hot' : ''} ${filesView().jobs.length ? 'slim' : ''}" id="f-drop" data-act="files_browse" role="button" tabindex="0">${filesDrop()}</div>
    <div class="row f-setup">${filesSetup()}</div>
    <div class="fill"><div id="f-list">${filesList()}</div>
    <div id="f-out">${filesOut()}</div></div>`;
}

/// In-place repaint for progress pushes. The preview keeps its scroll.
const refreshFiles = () => {
  if (S.page !== 'files') return;
  const pv = document.getElementById('f-preview'), keep = pv ? pv.scrollTop : 0;
  benchPart('f-list', filesList());
  benchPart('f-out', filesOut());
  const pv2 = document.getElementById('f-preview'); if (pv2) pv2.scrollTop = keep;
};

const stopFilePlay = () => { S.fplay.audio?.pause(); S.fplay = { id: null, audio: null }; };

/// Files dragged over another page: a veil says where they're going.
const veil = () => {
  let v = document.getElementById('veil');
  const show = S.drag && S.page !== 'files';
  if (!show) { v?.remove(); return; }
  if (!v) { v = document.createElement('div'); v.id = 'veil'; v.className = 'veil'; document.body.append(v); }
  v.innerHTML = `${I.files}<span>${S.drag.audio ? `Drop to transcribe ${S.drag.audio} file${S.drag.audio === 1 ? '' : 's'}` : 'No audio in there'}</span>`;
};

// ── perf ─────────────────────────────────────────────────────────────────

const f1 =(x) => (Number.isFinite(x) ? x.toFixed(x >= 100 ? 0 : 1) : '—');
const xrt = (e) => e.audio_ms / Math.max(e.asr_ms, 0.1);
const wps = (e) => (e.words ? e.words / (e.asr_ms / 1000) : NaN);

const tile = (label, value, unit, sub = '', hero = false) => `
  <div class="stat ${hero ? 'hero-stat' : ''}">
    <div class="label">${label}</div>
    <div class="stat-v"><b class="odo" data-odo="${esc(value)}" data-k="${esc(label)}"></b><span class="stat-u">${unit}</span></div>
    ${when(sub, `<div class="stat-sub">${sub}</div>`)}
  </div>`;

/// Total latency per run, oldest → newest. One series, one colour: the title
/// names it, so no legend box. Cold runs carry a hatch AND a label — never
/// colour alone. p50 is the one direct label on the plot.
function perfChart(entries, p50) {
  const runs = [...entries].reverse();
  const W = 840, H = 124, L = 46, R = 10, T = 12, B = 22;
  const pw = W - L - R, ph = H - T - B;
  const max = Math.max(...runs.map((e) => e.total_ms), 1);
  // Nice ceiling: 1/2/5 × 10^k so gridlines land on round numbers.
  const mag = 10 ** Math.floor(Math.log10(max));
  const top = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((v) => v >= max);
  const y = (v) => T + ph - (v / top) * ph;
  const slot = pw / Math.max(runs.length, 16);
  const bw = Math.max(2, slot - 2); // 2px surface gap between neighbours
  const grid = [0, 0.25, 0.5, 0.75, 1].map((f) => {
    const v = top * f, yy = y(v);
    return `<line x1="${L}" x2="${W - R}" y1="${yy}" y2="${yy}" class="grid"/>
      <text x="${L - 8}" y="${yy + 3.5}" class="tick" text-anchor="end">${f1(v)}</text>`;
  }).join('');
  // Bar with a 4px rounded data-end, square at the baseline.
  const bar = (x, y0, h) => {
    const r = Math.min(4, bw / 2, h);
    return `M${x},${y0 + h}V${y0 + r}Q${x},${y0} ${x + r},${y0}H${x + bw - r}Q${x + bw},${y0} ${x + bw},${y0 + r}V${y0 + h}Z`;
  };
  const bars = runs.map((e, i) => {
    const x = L + i * slot + 1, yy = y(e.total_ms), h = Math.max(1, T + ph - yy);
    return `<g data-run="${e.id}">
      <path d="${bar(x, yy, h)}" class="${e.cold ? 'b cold' : 'b'}"/>
      ${when(e.cold, `<text x="${x + bw / 2}" y="${yy - 5}" class="cold-l" text-anchor="middle">cold</text>`)}
      <rect x="${x - 1}" y="${T}" width="${slot}" height="${ph}" class="hit"/>
    </g>`;
  }).join('');
  const py = y(p50);
  return `<svg viewBox="0 0 ${W} ${H}" class="chart" role="img" aria-label="Total latency per run, oldest to newest">
    <defs><pattern id="hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <rect width="5" height="5" class="hatch-bg"/><line x1="0" y1="0" x2="0" y2="5" class="hatch-ln"/></pattern></defs>
    ${grid}
    <text x="${L}" y="${H - 6}" class="tick">oldest</text>
    <text x="${W - R}" y="${H - 6}" class="tick" text-anchor="end">newest →</text>
    ${bars}
    <line x1="${L}" x2="${W - R}" y1="${py}" y2="${py}" class="p50"/>
    <text x="${W - R - 4}" y="${py - 6}" class="p50-l" text-anchor="end">p50 ${f1(p50)} ms</text>
  </svg>`;
}

function viewPerf() {
  const { summary: s, entries } = S.snap.perf;
  const m = S.snap.model;
  const loadInfo = m.state === 'ready'
    ? `model load <b>${m.load_ms} ms</b> + warm-up <b>${m.warmup_ms} ms</b> — paid at startup so your first sentence doesn't`
    : `model ${esc(m.state)}`;
  if (!entries.length) {
    return `${head('Perf', 'Release → text delivered. Numbers only, never your words.')}
      <div class="status-line" style="margin-bottom:12px">${loadInfo}</div>
      <div class="empty">No runs yet. Hold ${keycaps(cfg().hotkey, 'small')} and say something. We'll take it from here.</div>`;
  }
  const med = (k) => { const v = entries.map((e) => e[k]).sort((a, b) => a - b); return v[Math.round((v.length - 1) / 2)]; };
  const tax = s.cold_tax_ms;
  const rows = entries.map((e) => `<tr>
    <td>${clock(e.id)}</td><td>${(e.audio_ms / 1000).toFixed(1)}s</td><td>${e.words}</td>
    <td class="hl">${f1(e.total_ms)}</td><td>${f1(e.asr_ms)}</td><td>${f1(e.inject_ms)}</td>
    <td>${f1(xrt(e))}×</td><td>${f1(wps(e))}</td>
    <td class="tl">${esc(e.mode)}</td><td class="tl">${when(e.cold, '<span class="pill warn">cold</span>')}</td></tr>`).join('');

  return `${head('Perf', 'Release → text delivered. Numbers only, never your words.')}
    <div class="status-line" style="margin-bottom:12px">${loadInfo}</div>
    <div class="stats">
      ${tile('latency p50', f1(s.p50_total_ms), 'ms', 'release → on screen', true)}
      ${tile('latency p95', f1(s.p95_total_ms), 'ms', 'the bad day')}
      ${tile('speed p50', f1(s.p50_xrt), '×rt', `asr p50 ${f1(s.p50_asr_ms)} ms`)}
      ${tile('throughput', f1(s.p50_wps), 'w/s', 'words per compute-sec')}
      ${tile('your pace', f1(s.p50_wpm), 'wpm', 'words per minute')}
      ${tile('cold tax', tax == null ? '—' : `${tax >= 0 ? '+' : ''}${f1(tax)}`, tax == null ? '' : 'ms',
             tax == null ? 'needs cold + warm' : '1st clip vs rest')}
    </div>
    <section class="card">
      ${h2('Latency per run', '履歴', ` <span class="dim" style="font-size:12px;font-weight:500">${entries.length} / ${cfg().perf_max}</span>`)}
      <p class="desc" style="margin-bottom:6px">Release → text delivered, one bar per run. Hover a bar for its breakdown.</p>
      <div class="chart-wrap">${perfChart(entries, s.p50_total_ms)}<div class="tip" id="tip"></div></div>
      ${perfPipe(med)}
    </section>
    <div class="section-label">runs · newest first
      <span class="spacer"></span>
      ${num('perf_max', cfg().perf_max, 'kept', '', 8, 4096)}
      <button class="btn ${S.confirm === 'perf' ? 'danger' : 'ghost'}" data-act="perf_clear">${S.confirm === 'perf' ? 'Really wipe?' : 'Clear'}</button>
    </div>
    <div class="table-wrap fill"><table class="runs">
      <thead><tr><th>time</th><th>audio</th><th>words</th><th>total ms</th><th>asr ms</th><th>deliver ms</th><th>speed</th><th>words/s</th><th class="tl">mode</th><th class="tl"></th></tr></thead>
      <tbody>${rows}</tbody></table></div>`;
}

/// Where a run's time goes: the median of each stage over the runs we kept,
/// as one bar. Measured per run by Rust, never estimated here.
function perfPipe(med) {
  const parts = [['resample', med('resample_ms')], ['queue', med('queue_ms')], ['asr', med('asr_ms')], ['deliver', med('inject_ms')]];
  const sum = parts.reduce((a, [, v]) => a + (v || 0), 0) || 1;
  return `<span class="label" style="display:block;margin-top:14px">median split<b>内訳</b></span>
    <div class="pipe">${parts.map(([k, v]) => `<div style="flex-grow:${Math.max(v || 0, sum * 0.004)}" title="${k} ${f1(v)} ms">${v / sum > 0.12 ? `${k} ${f1(v)}` : ''}</div>`).join('')}</div>
    <div class="pipe-k">${parts.map(([k, v], i) => `<span><i style="background:${['color-mix(in oklab,var(--acc) 35%,var(--s3))', 'color-mix(in oklab,var(--g3) 60%,var(--s3))', 'var(--acc)', 'var(--g1)'][i]}"></i>${k} <b style="color:var(--fg)">${f1(v)}</b> ms</span>`).join('')}</div>`;
}

/// Hover tooltip for chart bars. One delegated listener; the hit rects are
/// bigger than the bars so you don't need a sniper's hand.
document.addEventListener('mouseover', (e) => {
  const g = e.target.closest?.('[data-run]');
  const tip = $('#tip');
  if (!tip) return;
  if (!g) { tip.classList.remove('on'); return; }
  const r = S.snap.perf.entries.find((x) => String(x.id) === g.dataset.run);
  if (!r) return;
  tip.innerHTML = `<div class="tip-h">${clock(r.id)} · ${day(r.id)}${when(r.cold, ' · <span class="pill warn">cold</span>')}</div>
    <div class="tip-g">
      <span>total</span><b>${f1(r.total_ms)} ms</b>
      <span>resample</span><i>${f1(r.resample_ms)} ms</i>
      <span>queue</span><i>${f1(r.queue_ms)} ms</i>
      <span>asr</span><i>${f1(r.asr_ms)} ms</i>
      <span>deliver</span><i>${f1(r.inject_ms)} ms</i>
      <span>audio</span><i>${(r.audio_ms / 1000).toFixed(2)} s · ${r.words} words</i>
      <span>speed</span><i>${f1(xrt(r))}× · ${f1(wps(r))} w/s</i>
      <span>via</span><i>${esc(r.mode)} · ${esc(r.model)} · ${r.threads}t</i>
    </div>`;
  const wrap = $('.chart-wrap').getBoundingClientRect(), b = g.getBoundingClientRect();
  const left = Math.min(Math.max(b.left - wrap.left + b.width / 2 - 120, 0), wrap.width - 240);
  tip.style.left = `${left}px`;
  tip.style.top = `${Math.max(b.top - wrap.top - tip.offsetHeight - 8, 0)}px`;
  tip.classList.add('on');
});

// ── benchmark ────────────────────────────────────────────────────────────
//
// Pick a clip → ▶ Run → every installed model hears the same tape (active
// model first) → its verdict shimmers into the terminal → the board ranks the
// rest. Clips come from Rust (bench/ baked into the exe, or your own in
// %APPDATA%\DivineVoice\bench). "Read it yourself" is the optional human mode:
// arm, read the clip's script with the hotkey, get graded, race your take.
//
// All state lives in S.bench; the reveal is a timer that only ever touches
// `.w[data-i]` spans, so a re-render mid-reveal just picks up where it left off.

const READ_WPS = 2.6; // comfortable reading pace, for the read-along ETA

// Per-viewer conveniences (sound, play-along). localStorage can vanish; never trust it.
const pref = {
  get: (k, d) => { try { const v = localStorage.getItem(k); return v === null ? d : JSON.parse(v); } catch (_) { return d; } },
  set: (k, v) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch (_) { /* fine */ } },
};

S.bench = {
  clip: null,          // selected clip id
  armed: false,        // read-it-yourself mode
  take: null,          // last bench_take payload (read mode)
  view: 'take',        // what the terminal shows: 'take' or a race contender id
  revealed: 0, timer: null,
  recStart: null, raf: null,
  race: null,          // { running, audio_ms, lineup:[...], rows:{id:{...}}, first }
  audio: null,         // play-along <audio>
  models: pref.get('dv.bmodels', 'active'),  // 'active' | 'all' | a catalogue id
  devs: pref.get('dv.bdevs', null),          // devices to race on; null = whatever dictation uses
};
S.sfx = pref.get('dv.sfx', true);
S.play = pref.get('dv.play', false);

/// Synth SFX. Oscillators only, no audio files. The AudioContext is created
/// on a click, because browsers don't allow sound before a user gesture.
const SFX = (() => {
  let ctx = null;
  const ac = () => (ctx ||= new (window.AudioContext || window.webkitAudioContext)());
  const tone = (f, at, dur, type = 'square', gain = 0.03) => {
    if (!S.sfx || !ctx) return;
    const t = ctx.currentTime + at, o = ctx.createOscillator(), v = ctx.createGain();
    o.type = type;
    o.frequency.setValueAtTime(f, t);
    v.gain.setValueAtTime(0.0001, t);
    v.gain.exponentialRampToValueAtTime(gain, t + 0.005);
    v.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(v).connect(ctx.destination);
    o.start(t); o.stop(t + dur + 0.02);
  };
  const seq = (notes, step, dur, type, gain) => notes.forEach((f, i) => tone(f, i * step, dur, type, gain));
  return {
    unlock: () => { try { ac().resume(); } catch (_) { /* no audio device: stay silent */ } },
    tick:   () => tone(2200 + Math.random() * 500, 0, 0.016, 'square', 0.010),
    miss:   () => tone(150, 0, 0.09, 'sawtooth', 0.025),
    arm:    () => seq([660, 990], 0.07, 0.08, 'triangle', 0.04),
    rec:    () => tone(880, 0, 0.07, 'sine', 0.05),
    good:   () => seq([523, 659, 784, 1047], 0.09, 0.16, 'triangle', 0.05),
    meh:    () => seq([392, 330, 262], 0.11, 0.18, 'triangle', 0.045),
    step:   () => tone(1320, 0, 0.03, 'triangle', 0.02),
    win:    () => seq([784, 988, 1175, 1568, 1568], 0.08, 0.15, 'square', 0.025),
  };
})();

const grade = (wer) => wer === 0 ? 'S' : wer < 0.02 ? 'A' : wer < 0.05 ? 'B' : wer < 0.10 ? 'C' : wer < 0.20 ? 'D' : 'F';
const pct = (x) => `${(x * 100).toFixed(x < 0.1 ? 1 : 0)}`;
const clips = () => S.snap.clips || [];
const clip = () => clips().find((c) => c.id === S.bench.clip) || clips()[0] || null;

/// What a race covers: one model or all of them, on one device or several.
/// Stale picks (model deleted, GPU gone) quietly fall back instead of erroring.
const installed = () => S.snap.models.filter((m) => m.installed);
const benchModels = () => {
  const m = S.bench.models;
  return m === 'all' || installed().some((x) => x.id === m && x.id !== S.snap.active_model) ? m : 'active';
};
const benchDevs = () => {
  const d = (S.bench.devs || [cfg().device]).filter(devOk);
  return d.length ? d : ['cpu'];
};
const raceScope = () => {
  const m = benchModels();
  return { models: m === 'all' ? 'all' : m === 'active' ? undefined : [m], devices: benchDevs() };
};
/// "4 models × 2 devices", from what's actually on the board.
const lineupSummary = (lineup) => {
  const n = (k) => new Set(lineup.map((x) => x[k])).size;
  const m = n('model'), d = n('device');
  return `${m} model${m === 1 ? '' : 's'}${d > 1 ? ` × ${d} devices` : ` on ${DEV[lineup[0]?.device] || '?'}`}`;
};

function benchSetup() {
  const sel = benchModels(), others = installed().filter((x) => x.id !== S.snap.active_model);
  const opts = [`<option value="active" ${sel === 'active' ? 'selected' : ''}>${esc(activeModelName())} · active</option>`,
    ...others.map((x) => `<option value="${esc(x.id)}" ${sel === x.id ? 'selected' : ''}>${esc(x.name)}</option>`),
    ...(others.length ? [`<option value="all" ${sel === 'all' ? 'selected' : ''}>All installed (${others.length + 1})</option>`] : [])];
  const on = benchDevs();
  const chips = devices().map((d) => `<button class="${on.includes(d.device) ? 'on' : ''}" ${d.ok ? `data-act="bench_dev" data-dev="${d.device}"` : 'disabled'}
      title="${esc(d.ok ? `race on ${DEV_LONG[d.device]}` : `${DEV_LONG[d.device]} unavailable: ${d.reason}`)}">${DEV[d.device]}</button>`).join('');
  return `<span class="select"><select data-bmodels aria-label="models to race">${opts.join('')}</select></span>
    <span class="seg devs" aria-label="devices to race on">${chips}</span>`;
}

/// The result on screen, normalised: a read-along take or a race row.
function result() {
  const b = S.bench;
  if (b.view === 'take') {
    const t = b.take;
    return t && t.score ? { score: t.score, ms: t.asr_ms, audio_ms: t.audio_ms, model: t.model,
      sub: `latency ${f1(t.latency_ms)} ms`, pace: t.wpm, paceLabel: 'your pace' } : null;
  }
  const r = b.race?.rows[b.view];
  if (!r?.score) return null;
  const audio = b.race.audio_ms, words = clip()?.words || r.score.ref_words;
  return { score: r.score, ms: r.ms, audio_ms: audio, model: r.name, device: r.device,
    sub: `${DEV[r.device] || r.device} · load ${f1(r.load_ms)} ms`, pace: words / (audio / 60000), paceLabel: 'voice pace' };
}

const opSpan = (o, i) => {
  const word = o.op === 'del' ? o.r : (o.h ?? o.w);
  if (!word) return '';
  const tip = o.op === 'sub' ? ` data-ref="${esc(o.r)}"` : o.op === 'del' ? ' title="missed"' : o.op === 'ins' ? ' title="not in the script"' : '';
  // Already-revealed words render settled (`done`) so a re-render mid-reveal
  // doesn't re-shimmer the whole paragraph.
  return `<span class="w ${o.op} ${i < S.bench.revealed ? 'on done' : ''}" data-i="${i}"${tip}>${esc(word)}</span>`;
};

function termBody() {
  const ops = result()?.score.ops;
  if (ops) {
    const done = S.bench.revealed >= ops.length;
    return ops.map(opSpan).join(' ') + (done ? '' : ' <span class="caret">▌</span>');
  }
  const c = clip();
  if (!c) return `<span class="pw pre">No benchmark clips yet.\n\nDrop a pair into %APPDATA%\\DivineVoice\\bench (or bench/ in the repo and rebuild):\n  classic.mp3  — the audio\n  classic.txt  — exactly what it says, numbers as words\n\nThen come back here.</span>`;
  return c.script.split(/\s+/).map((w) => `<span class="pw">${esc(w)}</span>`).join(' ');
}

function termTitle() {
  const r = result(), c = clip();
  if (r) return `~/divinevoice $ judge --model "${esc(r.model)}"${r.device ? ` --device ${esc(r.device)}` : ''}`;
  return c ? `~/divinevoice $ bench --clip ${esc(c.id)}` : '~/divinevoice $ ls bench/';
}

function benchStatus() {
  const b = S.bench, mode = S.snap.status.mode, hk = keycaps(cfg().hotkey, 'small'), c = clip();
  if (!c) return '<span class="dim">Waiting for clips.</span>';
  const race = b.race;
  if (race?.running) {
    const done = Object.values(race.rows).filter((x) => x.score || x.error).length;
    return `<span class="rec-dot"></span><b class="mono">RACING ${done}/${race.lineup.length}</b>
      <span class="dim">same tape · ${lineupSummary(race.lineup)}${S.play ? ' · playing along' : ''}</span><span class="spacer"></span>
      <button class="btn ghost" data-act="race_cancel">Stop</button>`;
  }
  if (b.armed) {
    const live = {
      recording:    `<span class="rec-dot"></span><b class="mono">REC <span id="rec-t">00.0</span>s</b><span class="dim">read the script out loud</span>`,
      transcribing: `<span class="dot warn"></span><b class="mono">JUDGING…</b><span class="dim">Parakeet is listening back</span>`,
    }[mode] || `<span class="dot rec"></span><b class="mono">ARMED</b><span class="dim">${cfg().hotkey_mode === 'toggle' ? 'Tap' : 'Hold'} ${hk} and read. Dictation comes here, not to your cursor.</span>`;
    return `${live}<span class="spacer"></span>
      ${when(b.take?.score, () => `${benchSetup()}<button class="btn" data-act="race">${I.models}Race my take</button>`)}
      <button class="btn ghost" data-act="bench_disarm">Done reading</button>`;
  }
  return `${benchSetup()}
    <button class="btn primary" data-act="race_clip">▶ ${race ? 'Run again' : 'Run'}</button>
    <span class="spacer"></span>
    <label class="switch" title="hear the clip while the models chew on it"><input type="checkbox" data-act="play" ${S.play ? 'checked' : ''}><i></i><span class="dim">play along</span></label>
    <a class="link mono" data-act="bench_arm" style="font-size:12px" title="arm the hotkey and read the script yourself">or read it →</a>`;
}

function benchScores() {
  const r = result();
  if (!r) return '';
  const s = r.score, g = grade(s.wer);
  const done = S.bench.revealed >= s.ops.length;
  // The hanko slams once per verdict, not on every repaint of this strip.
  const key = `${S.bench.view}|${s.wer}|${r.ms}`, fresh = done && S.bench.stamped !== key;
  if (fresh) {
    S.bench.stamped = key;
    if (['S', 'A'].includes(g)) setTimeout(() => { const el = document.querySelector('#bscores .grade-l'); if (el) burstAt(el, 34, 1.3); }, 260);
  }
  return `<div class="stats bstats ${done ? 'in' : ''} ${fresh ? 'fresh' : ''}">
    ${tile('accuracy', pct(1 - Math.min(s.wer, 1)), '%', `${s.ref_words - s.errors}/${s.ref_words} words`, true)}
    ${tile('wer', pct(s.wer), '%', `${s.errors} error${s.errors === 1 ? '' : 's'}`)}
    ${tile('asr', f1(r.ms), 'ms', r.sub)}
    ${tile('speed', f1(r.audio_ms / Math.max(r.ms, 0.1)), '×rt', `${(r.audio_ms / 1000).toFixed(1)}s of audio`)}
    ${tile(r.paceLabel, f1(r.pace), 'wpm', 'words per minute')}
    <div class="stat grade g-${g}"><div class="label">grade<b>評価</b></div><div class="grade-l">${g}</div></div>
  </div>`;
}

function raceBoard() {
  const r = S.bench.race;
  if (!r) return '';
  const rows = r.lineup.map((c) => ({ ...c, ...(r.rows[c.id] || {}) }));
  const best = rows.filter((x) => x.score).sort((a, b) => a.score.wer - b.score.wer || a.ms - b.ms)[0];
  const order = r.running ? rows : rows.slice().sort((a, b) =>
    (a.score ? 0 : 1) - (b.score ? 0 : 1) || (a.score?.wer ?? 9) - (b.score?.wer ?? 9) || (a.ms ?? 9e9) - (b.ms ?? 9e9));
  // Same model on the CPU, if it raced too: the number people actually want.
  const vsCpu = (x) => {
    const cpu = x.device !== 'cpu' && rows.find((y) => y.model === x.model && y.device === 'cpu' && y.ms);
    return cpu ? `<span class="b-vs ${cpu.ms > x.ms ? 'up' : 'down'}">${f1(cpu.ms / x.ms)}× vs CPU</span>` : '<span class="dim">done</span>';
  };
  const phase = (x) => x.error ? `<span class="b-err" title="${esc(x.error)}">✕ ${esc(gist(x.error))}</span>`
    : x.score ? vsCpu(x)
    : x.phase ? `<span class="b-bar"><i style="width:${{ load: 15, warm: 30 }[x.phase] ?? (30 + 70 * (x.run - 1) / x.of)}%"></i></span><span class="mono dim">${x.phase === 'run' ? `run ${x.run}/${x.of}` : x.phase}</span>`
    : '<span class="dim">queued</span>';
  return `<div class="section-label">race · same tape · ${lineupSummary(r.lineup)} ${when(!r.running && best, '· click a row to see what it heard')}</div>
    <div class="board">${order.map((x, i) => `
      <div class="b-row ${best && x.id === best.id && !r.running ? 'best rim on' : ''} ${S.bench.view === x.id ? 'viewing' : ''}" ${x.score ? `data-act="bench_view" data-id="${esc(x.id)}"` : ''}>
        <span class="b-rank">${r.running ? '·' : x.score ? `#${i + 1}` : '–'}</span>
        <span class="b-name">${esc(x.name)} ${engChip(x.engine)}<span class="chip dev ${x.device === 'cpu' ? '' : 'gpu'}">${DEV[x.device] || x.device}</span></span>
        <span class="b-phase">${phase(x)}</span>
        <span class="b-num">${x.ms ? `${f1(x.ms)} ms` : ''}</span>
        <span class="b-num">${x.xrt ? `${f1(x.xrt)}×` : ''}</span>
        <span class="b-num b-wer">${x.score ? `${pct(x.score.wer)}%` : ''}</span>
      </div>`).join('')}</div>`;
}

function viewBench() {
  const b = S.bench, c = clip();
  if (c && !b.clip) b.clip = c.id;
  const tabs = clips().map((x) =>
    `<button class="${c && c.id === x.id ? 'on' : ''}" data-act="bench_pick" data-id="${esc(x.id)}" title="${x.origin === 'user' ? 'your clip' : 'built in'}">${esc(x.title)}</button>`).join('');
  return `${head('Benchmark', 'Same tape, any model, CPU or GPU. Accuracy, speed, a grade, a winner.')}
    <div class="row" style="margin-bottom:10px">
      ${when(tabs, `<div class="seg">${tabs}</div>`)}
      ${when(c, () => `<span class="dim mono" style="font-size:12px">${c.words} words${c.origin === 'user' ? ' · your clip' : ''}</span>`)}
      <span class="spacer"></span>
      <button class="btn ghost" data-act="sfx" title="sound effects">${S.sfx ? I.sound : I.mute}${S.sfx ? 'sfx on' : 'sfx off'}</button>
    </div>
    <div class="term ${b.armed ? 'armed' : ''}">
      <div class="term-bar"><i></i><i></i><i></i><span id="term-title">${termTitle()}</span>
        ${when(b.view !== 'take' && b.take, '<button class="term-back" data-act="bench_view" data-id="take">← your take</button>')}</div>
      <div class="term-body" id="term-body">${termBody()}</div>
      <div class="term-prog ${b.race?.running && !b.race.first ? 'scan' : ''}" id="term-prog"><i id="rec-bar"></i></div>
    </div>
    <div class="row bstat" id="bstat">${benchStatus()}</div>
    ${when(b.take?.error, () => `<div class="err-line" style="padding:6px 0">✕ ${esc(b.take.error)}</div>`)}
    <div id="bscores">${benchScores()}</div>
    <div id="board" class="fill">${raceBoard()}</div>`;
}

// Targeted refreshers: the reveal timer and race events must not rebuild the
// whole page (it would restart animations and steal focus).
const benchPart = (id, html) => paintPart(document.getElementById(id), html);
const refreshBench = () => {
  if (S.page !== 'bench') return;
  benchPart('bstat', benchStatus());
  benchPart('bscores', benchScores());
  benchPart('board', raceBoard());
  const tt = document.getElementById('term-title'); if (tt) tt.innerHTML = termTitle();
  document.getElementById('term-prog')?.classList.toggle('scan', !!(S.bench.race?.running && !S.bench.race.first));
};

/// Reveal the current result word by word: shimmer + tick per word, a low
/// blip per miss, and a verdict jingle at the end.
function startReveal() {
  const b = S.bench;
  clearInterval(b.timer);
  b.revealed = 0;
  benchPart('term-body', termBody());
  const tt = document.getElementById('term-title'); if (tt) tt.innerHTML = termTitle();
  const ops = result()?.score.ops || [];
  const per = Math.max(14, Math.min(45, 2800 / Math.max(ops.length, 1)));
  b.timer = setInterval(() => {
    const i = b.revealed;
    if (i >= ops.length) {
      clearInterval(b.timer);
      document.querySelector('#term-body .caret')?.remove();
      const s = result()?.score;
      if (s) (['S', 'A'].includes(grade(s.wer)) ? SFX.good : SFX.meh)();
      refreshBench();
      return;
    }
    const el = document.querySelector(`#term-body .w[data-i="${i}"]`);
    if (el) {
      el.classList.add('on');
      const caret = document.querySelector('#term-body .caret');
      if (caret) el.after(caret);
      el.scrollIntoView({ block: 'nearest' });
      (ops[i].op === 'ok' ? SFX.tick : SFX.miss)();
    }
    b.revealed = i + 1;
  }, per);
}

/// Progress bar: read-along clock vs. the script's ETA, or the play-along
/// audio's position.
function progressLoop() {
  const b = S.bench;
  cancelAnimationFrame(b.raf);
  const eta = (clip()?.words || 100) / READ_WPS;
  const frame = () => {
    const bar = document.getElementById('rec-bar');
    if (b.recStart != null) {
      const s = (performance.now() - b.recStart) / 1000;
      const t = document.getElementById('rec-t'); if (t) t.textContent = s.toFixed(1).padStart(4, '0');
      if (bar) { bar.style.width = `${Math.min(100, (s / eta) * 100)}%`; bar.classList.toggle('over', s > eta); }
    } else if (b.audio && !b.audio.paused && b.audio.duration) {
      if (bar) bar.style.width = `${(b.audio.currentTime / b.audio.duration) * 100}%`;
    } else {
      return; // nothing to animate; next start() re-arms the loop
    }
    b.raf = requestAnimationFrame(frame);
  };
  b.raf = requestAnimationFrame(frame);
}

const stopAudio = () => { const a = S.bench.audio; if (a) { a.pause(); S.bench.audio = null; } };

const benchDisarm = () => {
  stopAudio();
  if (!S.bench.armed) return;
  S.bench.armed = false;
  S.bench.recStart = null;
  ipc('bench_disarm');
};

// A hidden page must never keep eating dictation (Rust disarms too; belt + braces).
document.addEventListener('visibilitychange', () => { if (document.hidden) { benchDisarm(); refreshBench(); } });

/// Under the device picker: where it ACTUALLY runs if that's not where you
/// asked, else why the greyed-out GPUs are grey.
function engineNote() {
  const m = S.snap.model;
  if (m.state === 'ready' && m.note) return `<div class="dev-note warn" title="${esc(m.note)}">⚠ ${esc(gist(m.note))}</div>`;
  const bad = devices().filter((d) => !d.ok);
  if (!bad.length) return '<div class="dev-note">GPU or CPU: same model, same accuracy. Changing either reloads it.</div>';
  return bad.map((d) => `<div class="dev-note" title="${esc(d.reason)}"><b>${DEV[d.device]}</b> ${esc(gist(d.reason))}</div>`).join('');
}

// ── speed ────────────────────────────────────────────────────────────────
//
// Reference numbers from one machine (speed.js, measured with `bench --json`
// and `race`), so you can pick a model and a device before downloading
// 3 GB of anything. Two series, CPU and DirectML: neutral ink and accent,
// legend + a number on every bar, so it's never colour alone. Lower is
// better. Bars past 4× the median get cut with a break mark and keep their
// true number; a log axis would lie about how much slower they are.

const SPEED = window.DV_SPEED || null;
const SP_DEVS = ['cpu', 'directml'];
const SP_METRICS = [
  { id: 'idle', name: 'Sentence',     long: 'Eight phrases, 1.3 to 5.2 s, each after 5 s of silence and 2 s of holding the hotkey (when a GPU gets primed). Push-to-talk as you actually use it.' },
  { id: 'warm', name: 'Back to back', long: 'The same eight phrases with no pause, so a GPU never gets to clock down.' },
  { id: 'long', name: '40 s clip',    long: 'A 40-second monologue. Throughput: where GPUs earn their keep.' },
  { id: 'cold', name: 'First one',    long: 'Your first sentence after the model loads and warms up.' },
  { id: 'load', name: 'Load',         long: 'Loading the model from disk, once per start or model swap.' },
];
S.speed = pref.get('dv.speed', 'idle');
const fms = (v) => (v < 1000 ? `${Math.round(v)} ms` : `${(v / 1000).toFixed(v < 10000 ? 2 : 1)} s`);
const avgWer = (r) => r.wer.reduce((a, b) => a + b, 0) / r.wer.length;

function viewSpeed() {
  if (!SPEED) return `${head('Speed')}<div class="empty">No reference numbers in this build.</div>`;
  const m = SP_METRICS.find((x) => x.id === S.speed) || SP_METRICS[0];
  const val = (r, d, k = m.id) => r.dev[d]?.[k];
  const best = (r, k = m.id) => Math.min(...SP_DEVS.map((d) => val(r, d, k)).filter((v) => v > 0));
  const rows = SPEED.rows.slice().sort((a, b) => best(a) - best(b));
  const all = rows.flatMap((r) => SP_DEVS.map((d) => val(r, d))).filter((v) => v > 0).sort((a, b) => a - b);
  const cap = Math.min(all[all.length - 1], 4 * (all[Math.floor(all.length / 2)] || 1));

  const bar = (r, d) => {
    const v = val(r, d), err = r.dev[d]?.error;
    if (err) return `<div class="sp-bar ${d} na" title="${esc(err)}"><span class="sp-v">won't run here</span></div>`;
    if (!(v > 0)) return `<div class="sp-bar ${d} na"><span class="sp-v">—</span></div>`;
    // The race: every bar grows for as long as its number says, so the slow
    // ones arrive last. Cut bars take the full time and then some.
    return `<div class="sp-bar ${d} ${v > cap ? 'over' : ''}" data-sp="${esc(r.id)}|${d}" style="--t:${raceT(r, d)}s">
      <i style="width:calc((100% - 62px) * ${Math.max(0.015, Math.min(v, cap) / cap).toFixed(4)})"></i><span class="sp-v">${fms(v)}</span></div>`;
  };
  const raceT = (r, d) => { const v = val(r, d); return v > 0 ? (0.35 + 1.5 * Math.min(v, cap * 1.15) / cap).toFixed(2) : 0.3; };
  const rowT = (r) => Math.max(...SP_DEVS.map((d) => Number(raceT(r, d)))) + 0.1;
  // Who wins this metric for this model, and by how much.
  const verdict = (r) => {
    const [c, g] = SP_DEVS.map((d) => val(r, d));
    if (!(c > 0) || !(g > 0)) return `<span class="sp-win cpu">CPU only</span>`;
    const gpu = g < c, x = (gpu ? c / g : g / c);
    return x < 1.1 ? '<span class="sp-win">tie</span>'
      : `<span class="sp-win ${gpu ? 'gpu' : 'cpu'}">${gpu ? 'GPU' : 'CPU'} ${f1(x)}×</span>`;
  };

  // The four answers people come here for, computed from the data, never typed in.
  const pairs = SPEED.rows.flatMap((r) => SP_DEVS.filter((d) => val(r, d, 'idle') > 0).map((d) => ({ r, d })));
  const snap = pairs.slice().sort((a, b) => val(a.r, a.d, 'idle') - val(b.r, b.d, 'idle'))[0];
  const fast = pairs.slice().sort((a, b) => val(a.r, a.d, 'long') - val(b.r, b.d, 'long'))[0];
  const acc = SPEED.rows.slice().sort((a, b) => avgWer(a) - avgWer(b) || best(a, 'idle') - best(b, 'idle'))[0];
  const gpuWins = SPEED.rows.filter((r) => val(r, 'directml', 'idle') > 0 && val(r, 'directml', 'idle') < val(r, 'cpu', 'idle')).length;
  const rig = SPEED.rig;

  return `${head('Speed', 'One machine, every model, CPU vs GPU. Yours will differ: <a class="link" data-act="page" data-page="bench">race it →</a>')}
    <div class="row sp-rig">
      <span class="chip">${I.speed}${esc(rig.cpu)}</span><span class="chip">${esc(rig.gpu)}</span>
      <span class="chip">${esc(rig.ram)}</span><span class="chip">${esc(rig.threads)} threads</span>
      <span class="spacer"></span><span class="dim mono" style="font-size:11px">${esc(rig.when)}</span>
    </div>
    <div class="stats sp-stats">
      ${tile('snappiest sentence', fms(val(snap.r, snap.d, 'idle')).split(' ')[0], fms(val(snap.r, snap.d, 'idle')).split(' ')[1], `${esc(snap.r.name)} · ${DEV[snap.d]}`, true)}
      ${tile('fastest 40 s clip', fms(val(fast.r, fast.d, 'long')).split(' ')[0], fms(val(fast.r, fast.d, 'long')).split(' ')[1], `${esc(fast.r.name)} · ${DEV[fast.d]}`)}
      ${tile('fewest errors', avgWer(acc).toFixed(1), '% wer', `${esc(acc.name)} · avg of ${acc.wer.length} clips`)}
      ${tile('gpu wins a sentence', `${gpuWins}/${SPEED.rows.length}`, 'models', gpuWins * 2 < SPEED.rows.length ? 'mostly a CPU job' : 'the GPU earns it')}
    </div>
    <section class="card sp-card fill-card">
      <div class="row" style="margin-bottom:4px">
        <div class="seg">${SP_METRICS.map((x) => `<button class="${x.id === m.id ? 'on' : ''}" data-act="speed_metric" data-id="${x.id}">${x.name}</button>`).join('')}</div>
        <span class="spacer"></span>
        <span class="sp-key"><i class="cpu"></i>CPU</span><span class="sp-key"><i class="directml"></i>DirectML</span>
      </div>
      <p class="desc" style="margin:12px 0 10px">${m.long} Lower is better.</p>
      <div class="sp-rows">${rows.map((r) => `<div class="sp-row" style="--t:${rowT(r).toFixed(2)}s">
        <div class="sp-name"><b>${esc(r.name)}</b>${engChip(r.engine)}</div>
        <div class="sp-bars">${SP_DEVS.map((d) => bar(r, d)).join('')}</div>
        ${verdict(r)}
        <span class="sp-wer" title="word error rate on the two built-in clips">${avgWer(r).toFixed(1)}%</span>
      </div>`).join('')}</div>
      ${when(rig.note, () => `<p class="sp-foot">${esc(rig.note)}</p>`)}
      <div class="tip" id="sp-tip"></div>
    </section>`;
}

/// Bar hover: everything we measured for that model on that device.
document.addEventListener('mouseover', (e) => {
  const tip = document.getElementById('sp-tip');
  if (!tip || !SPEED) return;
  const b = e.target.closest?.('[data-sp]');
  if (!b) { tip.classList.remove('on'); return; }
  const [id, d] = b.dataset.sp.split('|');
  const r = SPEED.rows.find((x) => x.id === id), x = r.dev[d];
  tip.innerHTML = `<div class="tip-h">${esc(r.name)} · ${DEV[d]}</div><div class="tip-g">
    <span>sentence</span><b>${fms(x.idle)}</b><span>back to back</span><i>${fms(x.warm)}</i>
    <span>first one</span><i>${fms(x.cold)}</i><span>40 s clip</span><i>${fms(x.long)} · ${f1(x.long_xrt)}× real-time</i>
    <span>load</span><i>${fms(x.load)}</i><span>wer</span><i>${r.wer.map((w) => `${w.toFixed(1)}%`).join(' · ')}</i></div>`;
  const card = b.closest('.sp-card').getBoundingClientRect(), br = b.getBoundingClientRect();
  tip.style.left = `${Math.min(br.left - card.left + 40, card.width - 250)}px`;
  const above = br.top - card.top - tip.offsetHeight - 6;
  tip.style.top = `${above >= 0 ? above : br.bottom - card.top + 6}px`; // no room above: hang below
  tip.classList.add('on');
});

function viewAdvanced() {
  const c = cfg();
  const fb = c.fbdirector != null;
  const platformControl = IS_MAC
    ? `<section class="card"><h2>Output compatibility <b class="j">互換</b><span class="pill off">macOS</span></h2>
        <p class="desc" style="margin-bottom:0">HID Type and the Windows Interception driver are unavailable on macOS. Use Paste for the normal path, or Unicode for apps that block pasting.</p></section>`
    : `<section class="card">
        <h2>Interception <b class="j">傍受</b> ${S.snap.interception ? '<span class="pill ok">driver on</span>' : `<span class="pill err">driver off</span> ${driverLink()}`}</h2>
        <p class="desc">Hardware IDs Type must never inject through, one per line (your KVM's own HID gadget).</p>
        <textarea data-key="skip_hwids" data-lines rows="3" placeholder="VID_1209&amp;PID_4B4D">${esc(c.skip_hwids.join('\n'))}</textarea>
      </section>`;
  return `${head('Advanced', 'Knobs for people who read the source.')}
    <div class="cols">
      <section class="card">
        ${h2('Typing', '打鍵')}
        <p class="desc">${IS_MAC ? 'Set how long to wait before restoring clipboard text after Paste.' : 'Unicode/Type speed and the Paste clipboard dance.'}</p>
        <div class="grid2">
          ${when(!IS_MAC, () => num('type_delay_ms', c.type_delay_ms, 'ms/char', '0 = flat out · 5 = KVM-safe', 0, 100))}
          ${num('paste_settle_ms', c.paste_settle_ms, 'ms', 'before clipboard restore', 0, 2000)}
        </div>
      </section>
      <section class="card">
        ${h2('Engine', '機関')}
        <p class="desc">CPU threads for ONNX Runtime ≈ your physical P-cores. Device and language live on <a class="link" data-act="page" data-page="general">Core</a>.</p>
        ${num('intra_threads', c.intra_threads, 'threads', '0 = ORT guesses · change reloads the model', 0, 64)}
      </section>
      ${platformControl}
      ${when(!IS_MAC, () => `<section class="card">
        ${h2('fbdirector bus', '転送')}
        <p class="desc">Claim the shortcut so fbdirector doesn't forward it to the remote box.</p>
        <div class="row">${sw('fbdirector', fb, 'Enabled')}
          ${when(fb, () => `${S.snap.status.bus ? '<span class="pill ok">connected</span>' : '<span class="pill warn">waiting</span>'}
            <input type="text" data-key="fbdirector" value="${esc(c.fbdirector)}" style="flex:1;width:auto">`)}</div>
      </section>`)}
      ${when(IS_MAC, '<section class="card"><h2>Start at login</h2><p class="desc" style="margin-bottom:0">Start at login is not available on macOS yet.</p></section>')}
      <section class="card wide">
        <div class="row">
          <div>${h2('Logging', '記録')}<p class="desc" style="margin:0"><span class="mono">debug</span> also logs transcript text. Applies on restart.</p></div>
          <span class="spacer"></span>
          ${select('log_level', ['error', 'warn', 'info', 'debug', 'trace']
            .map((l) => `<option ${c.log_level === l ? 'selected' : ''}>${l}</option>`).join(''), 'width:130px')}
          <button class="btn ghost" data-act="open" data-what="config">${I.folder}config.toml</button>
          <button class="btn ghost" data-act="open" data-what="logs">${I.folder}Logs</button>
        </div>
      </section>
    </div>`;
}

function viewAbout() {
  const s = S.snap;
  const link = (url, text) => `<a class="link" data-act="url" data-url="${esc(url)}">${esc(text)}</a>`;
  return `<div class="about">
      <div class="about-m"><img src="/mascot.webp" alt="the DivineVoice mascot, a pink pixel devil-cat" draggable="false"></div>
      <div>
        <p class="hn">${hexOf('about')} · 概要 · ABOUT</p>
        <h1>DIVINE<b>//</b>VOICE</h1>
        <p class="lede">Local push-to-talk dictation. NVIDIA Parakeet on your CPU or GPU, text wherever your cursor is: through Parsec, through a hardware KVM, through whatever.</p>
        <div class="cave"><b>洞窟版 · cave edition</b><br>Finger hold key. Mouth make words. Finger let go. Words appear. No cloud see words. CPU already awake. GPU want fight? Race. Loser go home.</div>
        <div class="row"><span class="pill">v${esc(s.version)}</span><span class="chip">GPL-2.0-or-later</span><span class="chip">no cloud · no telemetry</span></div>
      </div>
    </div>
    <section class="card">
      <dl class="kv">
        <dt>author</dt><dd>Magnus Leatti (${link('https://github.com/layer07', 'layer07')})</dd>
        <dt>config</dt><dd class="mono">${esc(s.paths.config)}</dd>
        <dt>data</dt><dd class="mono">${esc(s.paths.home)}</dd>
        <dt>models</dt><dd class="mono">${esc(s.paths.models)}</dd>
        <dt>speech model</dt><dd>${link('https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3', 'NVIDIA Parakeet TDT 0.6B')} (CC-BY-4.0) via ${link('https://github.com/altunenes/parakeet-rs', 'parakeet-rs')}</dd>
        <dt>onnx exports</dt><dd>${link('https://huggingface.co/istupakov', 'istupakov on HuggingFace')}</dd>
        <dt>output</dt><dd>${IS_MAC ? 'Paste and Unicode keystrokes on macOS' : `${link('https://github.com/oblitum/Interception', 'Interception')} by oblitum, optional`}</dd>
        <dt>type</dt><dd>${link('https://github.com/isaozler/kode-mono', 'Kode Mono')} and ${link('https://www.jetbrains.com/lp/mono/', 'JetBrains Mono')}, SIL OFL 1.1, inside the exe</dd>
      </dl>
    </section>`;
}

// ── chrome: nav + footer ─────────────────────────────────────────────────

/// The rail is built once; after that only `.on` moves, and the ink slides
/// to it on a spring instead of the highlight blinking from row to row.
const renderNav = () => {
  const nav = $('#nav');
  if (!nav.childElementCount) {
    if (IS_MAC) { document.querySelector('.wordmark').textContent = 'DivineVoice'; }
    nav.innerHTML = `<span class="ink" id="nink"></span>${(IS_MAC ? ['general', 'models', 'overlay', 'output', 'filters', 'files', 'audio', 'perf', 'bench', 'speed', 'history', 'advanced', 'about'].map((id) => [id, PAGES[id]]) : Object.entries(PAGES)).map(([id, p]) =>
      `<button class="nav-item" data-act="page" data-page="${id}" title="${esc(p.name)} · ${p.jp}">${p.icon}<span>${p.name}</span><em>${hexOf(id)}</em></button>`).join('')}`;
  }
  let on = null;
  nav.querySelectorAll('.nav-item').forEach((b) => { const hit = b.dataset.page === S.page; b.classList.toggle('on', hit); if (hit) on = b; });
  if (on) $('#nink').style.transform = `translateY(${on.offsetTop}px)`;
};

// ── motion bits: pills that slide, numbers that roll, sparks ─────────────
//
// Pages are rebuilt from strings, so anything that should MOVE between two
// states has to remember the old state across the rebuild: SEG holds where
// each pill sat, ODO the number each odometer last showed. Both keyed by
// page + position, so a different page never inherits them.

const SEG = new Map(), ODO = new Map();
const segKey = (s, i) => `${S.page}:${s.closest('[id]')?.id || ''}:${i}`;
const segSnap = (root) => root.querySelectorAll('.seg').forEach((s, i) => {
  const p = s.querySelector('.pl');
  if (p) SEG.set(segKey(s, i), [p.offsetLeft, p.offsetWidth]);
});
const odoH = (v) => [...String(v)].map((d) => (d >= '0' && d <= '9'
  ? `<span class="od"><span style="transform:translateY(${-d * 1.15}em)">${'0123456789'.split('').map((x) => `<i>${x}</i>`).join('')}</span></span>`
  : `<span>${esc(d)}</span>`)).join('');
const odoRoll = (el, v) => {
  [...String(v)].forEach((d, i) => { const c = el.children[i]; if (c?.classList.contains('od')) c.firstElementChild.style.transform = `translateY(${-d * 1.15}em)`; });
};

/// After any (re)paint of `root`: pills land where they were, then slide;
/// odometers start at what they showed, then roll.
const decorate = (root, entering = false) => {
  root.querySelectorAll('.seg').forEach((s, i) => {
    let p = s.querySelector('.pl');
    if (!p) { p = document.createElement('span'); p.className = 'pl'; s.prepend(p); }
    const b = s.querySelector('button.on');
    if (!b) { p.style.width = '0'; return; }
    const old = !entering && SEG.get(segKey(s, i));
    if (old && (old[0] !== b.offsetLeft || old[1] !== b.offsetWidth)) {
      p.style.left = `${old[0]}px`; p.style.width = `${old[1]}px`;
      void p.offsetWidth; p.classList.add('go');
    }
    p.style.left = `${b.offsetLeft}px`; p.style.width = `${b.offsetWidth}px`;
  });
  const rolls = [];
  root.querySelectorAll('.odo[data-odo]').forEach((el) => {
    const v = el.dataset.odo, k = `${S.page}:${el.dataset.k}`;
    const was = entering ? null : ODO.get(k);
    ODO.set(k, v);
    const from = was != null && was.length === v.length && /\d/.test(v) ? was : v.replace(/\d/g, '0');
    el.innerHTML = odoH(was === v ? v : from);
    if (was !== v) rolls.push([el, v]);
  });
  if (rolls.length) { void root.offsetWidth; rolls.forEach(([el, v]) => odoRoll(el, v)); }
};

/// Repaint one part of a page in place, keeping its motion state.
const paintPart = (el, html) => { if (!el) return; segSnap(el); el.innerHTML = html; decorate(el); };

/// Colours for the canvases, resolved through a probe so color-mix() and
/// oklch() come back as something a 2D context can paint with.
const COL = {};
const readCols = () => {
  const p = document.createElement('i');
  document.body.append(p);
  for (const k of ['acc', 'g1', 'g3', 'fg', 'line', 's3', 'warn', 'info']) { p.style.color = `var(--${k})`; COL[k] = getComputedStyle(p).color; }
  p.remove();
  COL.sp = [COL.g1, COL.acc, COL.g3, COL.fg];
};

/// Sparks: one canvas over everything, awake only while something flies.
const RM = matchMedia('(prefers-reduced-motion: reduce)').matches;
const rnd = (a, b) => a + Math.random() * (b - a);
const FX = { cv: null, x: null, ps: [], on: false, last: 0 };
FX.size = () => {
  const d = Math.min(2, devicePixelRatio || 1);
  FX.cv.width = innerWidth * d; FX.cv.height = innerHeight * d; FX.x.setTransform(d, 0, 0, d, 0, 0);
};
FX.add = (p) => {
  if (RM || document.hidden) return;
  p.age = p.age || 0; FX.ps.push(p);
  if (!FX.on) { FX.on = true; FX.last = performance.now(); requestAnimationFrame(FX.tick); }
};
FX.tick = (now) => {
  const dt = Math.min(0.05, (now - FX.last) / 1000), x = FX.x;
  FX.last = now;
  x.clearRect(0, 0, innerWidth, innerHeight);
  FX.ps = FX.ps.filter((p) => {
    p.age += dt;
    if (p.age < 0) return true;
    if (p.age >= p.life) return false;
    const k = p.age / p.life;
    x.save();
    if (p.t === 'fly') {
      const e = 1 - (1 - k) ** 3, u = 1 - e;
      const px = u * u * p.x + 2 * u * e * p.cx + e * e * p.x1, py = u * u * p.y + 2 * u * e * p.cy + e * e * p.y1;
      x.globalAlpha = k < 0.85 ? 1 : (1 - k) / 0.15;
      x.fillStyle = p.c; x.shadowColor = p.c; x.shadowBlur = 10;
      x.beginPath(); x.arc(px, py, p.s * (1 - e * 0.5), 0, 7); x.fill();
    } else {
      if (p.drag) { p.vx *= p.drag ** (dt * 60); p.vy *= p.drag ** (dt * 60); }
      p.vy += (p.g || 0) * dt; p.x += (p.vx || 0) * dt; p.y += (p.vy || 0) * dt;
      x.globalAlpha = 1 - k;
      if (p.t === 'dot') { x.fillStyle = p.c; x.shadowColor = p.c; x.shadowBlur = 8; x.beginPath(); x.arc(p.x, p.y, p.s * (1 - k * 0.6), 0, 7); x.fill(); }
      else { x.strokeStyle = p.c; x.lineWidth = 3 * (1 - k) + 0.5; x.shadowColor = p.c; x.shadowBlur = 14; x.beginPath(); x.arc(p.x, p.y, p.s + (1 - (1 - k) ** 3) * p.grow, 0, 7); x.stroke(); }
    }
    x.restore();
    return true;
  });
  if (FX.ps.length) requestAnimationFrame(FX.tick);
  else { FX.on = false; x.clearRect(0, 0, innerWidth, innerHeight); }
};
const sparks = (x, y, n, P = 1) => {
  for (let i = 0; i < n; i++) {
    const a = rnd(0, Math.PI * 2), v = rnd(70, 320) * Math.sqrt(P);
    FX.add({ t: 'dot', x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 60, g: 700, s: rnd(1.3, 2.7), c: COL.sp[i % COL.sp.length], life: rnd(0.35, 0.8), drag: 0.955 });
  }
};
const ring = (x, y, s, grow, c = COL.acc, life = 0.6) => FX.add({ t: 'ring', x, y, s, grow, c, life });
/// Sparks out of the middle of an element.
const burstAt = (el, n = 22, P = 1) => {
  const r = el.getBoundingClientRect();
  sparks(r.left + r.width / 2, r.top + r.height / 2, n, P);
  ring(r.left + r.width / 2, r.top + r.height / 2, Math.min(r.width, r.height) / 3, 40);
};

// ── the stage: the scope around the mic, and the words flying out ────────
//
// Recording: the bars are your voice. Rust sends a three-band voice shape
// (body, vowels, and sibilants) every 10 ms, with mic level as a fallback
// while the first frame arrives. Idle: a still ring, zero frames.
// Transcribing: a sweep. On the way out of recording the ring burns into
// particles that fly to the window on the right.

const SCOPE = { raf: 0, t0: 0, mode: 'idle', burn: 0, lv: 0, lvT: 0, bands: [] };
const scopeGeo = () => {
  const cv = $('#scope'), st = $('#stage'), mic = $('#mic');
  if (!cv || !st || !mic) return null;
  const r = st.getBoundingClientRect(), m = mic.getBoundingClientRect(), d = Math.min(2, devicePixelRatio || 1);
  if (cv.width !== Math.round(r.width * d)) { cv.width = Math.round(r.width * d); cv.height = Math.round(r.height * d); }
  const x = cv.getContext('2d');
  x.setTransform(d, 0, 0, d, 0, 0);
  return { x, w: r.width, h: r.height, cx: m.left - r.left + m.width / 2, cy: m.top - r.top + m.height / 2, r };
};
const scopeDraw = (now = performance.now()) => {
  const g = scopeGeo();
  if (!g) return false;
  const { x, w, h, cx, cy } = g, t = (now - SCOPE.t0) / 1000, mode = SCOPE.mode, N = 72;
  x.clearRect(0, 0, w, h);
  const burn = SCOPE.burn ? Math.min(1, (now - SCOPE.burn) / 420) : 0;
  SCOPE.lv += (SCOPE.lvT - SCOPE.lv) * (SCOPE.lvT > SCOPE.lv ? 0.45 : 0.1);
  const lv = SCOPE.lv;
  $('#mic')?.style.setProperty('--lv', lv.toFixed(3));
  for (let i = 0; i < N; i++) {
    const a = (i / N) * Math.PI * 2 - Math.PI / 2;
    let len;
    if (mode === 'recording') {
      const band = SCOPE.bands.length && SCOPE.bands[Math.floor(i * SCOPE.bands.length / N)];
      // The high band is quiet but carries the consonants people see most, so
      // lift it a little. This mirrors the DSP's own sibilant compensation.
      const voice = band ? Math.min(1, band[0] * .40 + band[1] * .35 + band[2] * .50) : lv;
      len = 4 + 46 * voice;
    }
    else if (mode === 'transcribing') { const d = ((a - t * 4) % (Math.PI * 2) + Math.PI * 2) % (Math.PI * 2); len = 3 + 16 * Math.max(0, 1 - d / 1.2); }
    else len = 3 + 1.5 * Math.sin(a * 6);
    len *= 1 - burn;
    if (len < 0.5) continue;
    const r0 = 82, c = Math.cos(a), s = Math.sin(a);
    x.strokeStyle = mode === 'transcribing' ? COL.warn : (i % 9 === 0 ? COL.g1 : COL.acc);
    x.globalAlpha = mode === 'idle' ? 0.35 : 0.85;
    x.lineWidth = 2.4; x.lineCap = 'round';
    x.beginPath(); x.moveTo(cx + c * r0, cy + s * r0); x.lineTo(cx + c * (r0 + len), cy + s * (r0 + len)); x.stroke();
  }
  x.globalAlpha = 1;
  return mode !== 'idle' || burn < 1;
};
const scopeLoop = () => {
  cancelAnimationFrame(SCOPE.raf);
  const frame = (now) => { if (!document.hidden && S.page === 'general' && scopeDraw(now)) SCOPE.raf = requestAnimationFrame(frame); };
  SCOPE.raf = requestAnimationFrame(frame);
};
/// The words leave: particles from the ring's tips curve into the window.
const scopeFly = () => {
  const g = scopeGeo(), tgt = $('#tgt');
  if (!g || !tgt) return;
  const tr = tgt.getBoundingClientRect();
  for (let i = 0; i < 46; i++) {
    const a = rnd(0, Math.PI * 2), r0 = rnd(84, 108);
    const x0 = g.r.left + g.cx + Math.cos(a) * r0, y0 = g.r.top + g.cy + Math.sin(a) * r0;
    const x1 = rnd(tr.left + 16, tr.right - 16), y1 = rnd(tr.top + tr.height * 0.4, tr.bottom - 30);
    FX.add({ t: 'fly', x: x0, y: y0, x1, y1, cx: (x0 + x1) / 2 + rnd(-40, 40), cy: Math.min(y0, y1) - rnd(30, 110),
      s: rnd(1.6, 3), c: COL.sp[i % COL.sp.length], life: rnd(0.55, 0.9), age: -rnd(0, 0.25) });
  }
};

/// Status changed: move the stage in place. Never a rebuild, so the canvas,
/// the ring and the odometer keep running.
const stageSync = (prev) => {
  const mode = S.snap.status.mode;
  $('#app').dataset.st = mode;
  const st = $('#state');
  if (IS_MAC) { if (st) { st.textContent = MODE_TEXT[mode] || mode; $('#sth').innerHTML = stageHint(); } SCOPE.mode = mode; if (mode !== 'recording') { SCOPE.lvT = 0; vuSet(0); } return; }
  if (!st) return;
  if (st.textContent !== (MODE_TEXT[mode] || mode)) {
    st.textContent = MODE_TEXT[mode] || mode;
    st.classList.remove('swap'); void st.offsetWidth; st.classList.add('swap');
  }
  $('#statej').textContent = MODE_JP[mode]?.[1] || '';
  $('#sth').innerHTML = stageHint();
  SCOPE.mode = mode;
  if (mode !== 'recording') { SCOPE.lvT = 0; vuSet(0); }
  if (prev === 'recording' && mode !== 'recording') { SCOPE.burn = performance.now(); scopeFly(); }
  if (mode === 'recording') SCOPE.burn = 0;
  $('#tgt')?.classList.toggle('hit', mode === 'injecting');
  scopeLoop();
};
/// Audio page's meter: 32 cells, green → amber → accent, lit up to the level.
const VU_N = 32;
const vuHtml = () => `<div class="vu" id="vu">${Array.from({ length: VU_N }, (_, i) => `<i class="${i >= VU_N * 0.85 ? 'h' : i >= VU_N * 0.65 ? 'w' : ''}"></i>`).join('')}</div>`;
const vuSet = (v) => {
  const vu = document.getElementById('vu');
  if (!vu) return;
  const n = Math.round(v * VU_N);
  [...vu.children].forEach((c, i) => c.classList.toggle('on', i < n));
};

// The state word drops its glitch class when the glitch is over.
document.addEventListener('animationend', (e) => { if (e.target.id === 'state') e.target.classList.remove('swap'); });

function macDock() {
  const bar = $('#bar'), e = S.snap.perf?.entries?.[0], mode = S.snap.status.mode;
  if (!$('#dock-wave')) bar.innerHTML = `<div class="dock-mic" aria-hidden="true">${I.audio}</div><div class="dock-main"><div class="dock-line" aria-live="polite"><b id="dock-state"></b><span id="dock-text"></span></div><span id="dock-details" class="dock-details"></span><canvas id="dock-wave" aria-hidden="true"></canvas></div><div class="dock-metric"><strong id="dock-ms"></strong><span>ms to text</span></div><div class="dock-model"><span id="dock-art"></span><span><b id="dock-model-name"></b><small id="dock-model-device"></small></span></div>`;
  $('#dock-state').textContent = MODE_TEXT[mode] || mode;
  $('#dock-text').textContent = S.lastHeard || '';
  $('#dock-ms').textContent = e ? Math.round(e.total_ms) : '—';
  $('#dock-details').textContent = e ? `${e.words} words · ${f1(e.inject_ms)} ms delivery · ${f1(wps(e))} words/s` : '';
  $('#dock-model-name').textContent = activeModelName();
  const active = S.snap.models.find((m) => m.id === S.snap.active_model);
  $('#dock-model-device').textContent = [DEV[S.snap.model.device] || S.snap.model.device, active?.langs].filter(Boolean).join(', ');
  const art = $('#dock-art');
  if (art.dataset.model !== String(S.snap.active_model)) { art.dataset.model = String(S.snap.active_model); art.innerHTML = modelArt(S.snap.active_model); }
  drawDockWave();
}
function drawDockWave() {
  const cv = $('#dock-wave'); if (!cv) return;
  const r = cv.getBoundingClientRect(), d = Math.min(2, devicePixelRatio || 1);
  if (!r.width || !r.height) return;
  if (cv.width !== Math.round(r.width*d) || cv.height !== Math.round(r.height*d)) { cv.width = Math.round(r.width*d); cv.height = Math.round(r.height*d); }
  const x = cv.getContext('2d'); x.setTransform(d, 0, 0, d, 0, 0); x.clearRect(0, 0, r.width, r.height);
  const paths = waveContours(SCOPE.bands, r.width, r.height, Math.max(2, Math.floor(r.width / 2)));
  if (!paths.length) { x.strokeStyle = COL.acc; x.globalAlpha = .6; x.lineWidth = 1.2; x.beginPath(); x.moveTo(0, r.height/2); x.lineTo(r.width, r.height/2); x.stroke(); x.globalAlpha = 1; return; }
  const colors = [COL.acc, COL.g1, COL.fg || '#fff'];
  paths.forEach((path, i) => { x.fillStyle = colors[i]; x.fill(new Path2D(path)); });
}

const renderChrome = () => {
  if (!S.snap) return;
  const s = S.snap, c = cfg(), ms = modelState(), mode = s.status.mode;
  const dl = s.download && !s.download.error ? s.download : null;
  const p50 = s.perf?.entries.length ? f1(s.perf.summary.p50_total_ms) : null;
  const dotCls = mode === 'idle' ? 'ok' : mode === 'recording' ? 'rec' : 'warn';

  // Crown: where you are, what it's doing, how fast it's been doing it.
  document.body.classList.toggle('recording', mode === 'recording');
  $('#app').dataset.st = mode;
  const crumb = `${S.page}`;
  if ($('#tb-crumb').dataset.page !== crumb) {
    $('#tb-crumb').dataset.page = crumb;
    $('#tb-crumb').innerHTML = `/ <span>${esc(PAGES[S.page].name.toUpperCase())}</span> <b>${PAGES[S.page].jp}</b>`;
  }
  if (!document.getElementById('theme-panel')) paint(c.theme);
  $('#tb-theme').innerHTML = `${swatch(theme(c.theme), 'big')}<span class="tb-tn">${esc(theme(c.theme).name)}</span><svg viewBox="0 0 12 12" class="caret"><path d="M3 4.5l3 3 3-3"/></svg>`;
  $('#tb-status').innerHTML = `
    <span class="meter-t">${when(p50, () => `p50 <b>${p50} ms</b>&nbsp;&nbsp;`)}asr <b>${s.model.state === 'ready' ? esc((DEV[s.model.device] || s.model.device).toLowerCase()) : esc(s.model.state)}</b></span>
    <span class="tb-mode ${mode}"><i></i>${esc(MODE_TEXT[mode] || mode)}<b>${MODE_JP[mode]?.[0] || ''}</b></span>`;
  void dotCls;

  if (IS_MAC) {
    $('#nav-foot').innerHTML = `<span class="mac-label">Downloaded</span><div class="mac-covers">${installed().map((m) => `<button data-act="model_use" data-id="${esc(m.id)}" aria-label="Use ${esc(m.name)}" title="${esc(m.name)}" class="${m.id === s.active_model ? 'on' : ''}">${modelArt(m.id)}</button>`).join('')}</div>`;
    macDock();
    return;
  }
  $('#nav-foot').innerHTML = `
    <span class="label">push-to-talk · ${esc(c.hotkey_mode)}</span>
    ${keycaps(c.hotkey, 'small')}
    <span class="label" style="margin-top:4px">output</span>
    <span class="v">${esc(c.inject_mode.replace('_', '-'))}</span>`;

  $('#bar').innerHTML = `
    <span class="item"><span class="dot ${ms.cls}"></span><b>${esc(activeModelName())}</b>${esc(ms.text)}</span>
    ${when(dl, () => `<span class="item dl-mini">${I.dl.replace('<svg', '<svg width="12" height="12"')}<span class="ldb"><i style="width:${Math.floor(dl.done / Math.max(dl.total, 1) * 100)}%"></i></span>${Math.floor(dl.done / Math.max(dl.total, 1) * 100)}%</span>`)}
    <span class="spacer"></span>
    ${when(c.fbdirector != null, `<span class="item">fb:${s.status.bus ? 'ok' : '--'}</span>`)}
    ${when(s.interception, '<span class="item">hid:on</span>')}
    <span class="item">v${esc(s.version)}</span>`;
};

/// Re-render the page, keeping focus + caret in whatever input you were typing in.
const render = () => {
  if (!S.snap) return;
  const a = document.activeElement;
  const keep = a && a.id ? { id: a.id, s: a.selectionStart, e: a.selectionEnd } : null;
  const top = $('#page').scrollTop;
  const entering = S.page !== render.last;
  render.last = S.page;
  renderNav();
  segSnap($('#page'));
  // the inner scroll boxes keep their place too (same page only)
  const fills = entering ? [] : [...document.querySelectorAll('#page .fill, #page .sp-rows')].map((f) => f.scrollTop);
  $('#page').innerHTML = `<div class="page ${entering ? 'enter' : ''}">${PAGES[S.page].view()}</div>`;
  decorate($('#page'), entering);
  $('#page').scrollTop = top;
  document.querySelectorAll('#page .fill, #page .sp-rows').forEach((f, i) => { if (fills[i]) f.scrollTop = fills[i]; });
  renderChrome();
  if (S.page === 'general') { SCOPE.mode = S.snap.status.mode; scopeDraw(); if (SCOPE.mode !== 'idle') scopeLoop(); }
  if (keep) {
    const el = document.getElementById(keep.id);
    if (el) { el.focus(); try { el.setSelectionRange(keep.s, keep.e); } catch (_) { /* number inputs say no */ } }
  }
};

// ── toasts ───────────────────────────────────────────────────────────────

const toast = (kind, msg) => {
  const t = document.createElement('div');
  t.className = `toast ${kind}`;
  t.textContent = msg;
  $('#toasts').append(t);
  setTimeout(() => { t.classList.add('bye'); setTimeout(() => t.remove(), 300); }, kind === 'error' ? 6000 : 2600);
};

// ── Rust → us ────────────────────────────────────────────────────────────

const ON = {
  hello: (d) => {
    // First look and no model yet: Core can't do anything for you, Models can.
    if (!S.greeted && d.model.state === 'missing') S.page = 'models';
    S.greeted = true;
    S.snap = d; S.mics = d.mics || []; render();
  },
  state: (d) => { S.snap = { ...d, mics: undefined }; render(); },
  mics:  (d) => { S.mics = d; render(); toast('info', `${d.length} input device${d.length === 1 ? '' : 's'} found`); },
  status: (d) => {
    const prev = S.snap.status?.mode;
    if (IS_MAC && d.mode === 'recording' && prev !== 'recording') SCOPE.bands = [];
    S.snap.status = d;
    stageSync(prev);
    renderChrome();
    // Benchmark: start/stop the reading clock with the hotkey.
    const b = S.bench;
    if (b.armed && d.mode === 'recording' && b.recStart == null) {
      b.recStart = performance.now();
      SFX.rec();
      if (b.view !== 'take' || b.take) { b.take = null; b.race = null; b.view = 'take'; clearInterval(b.timer); b.revealed = 0; benchPart('term-body', termBody()); }
      progressLoop();
    } else if (d.mode !== 'recording') {
      b.recStart = null;
    }
    refreshBench();
  },
  download: (d) => {
    S.snap.download = d;
    // 10 Hz: poke the bar in place instead of re-rendering the page.
    const card = d && $(`[data-model="${d.id}"]`);
    const fill = card && $('.fill', card);
    if (fill && !d.error) {
      const pct = Math.min(100, (d.done / Math.max(d.total, 1)) * 100);
      fill.style.width = `${pct}%`;
      $('.dl-pct', card).textContent = `${pct.toFixed(1)}%`;
      $('.dl-bytes', card).textContent = `${fmtBytes(d.done)} / ${fmtBytes(d.total)}`;
    } else if (S.page === 'models') render();
    renderChrome();
  },
  learned: (d) => {
    S.learning = false;
    S.learnErr = d.error ? `${d.binding}: ${d.error}` : null;
    if (d.binding && !d.error) { ipc('set', { key: 'hotkey', value: d.binding }); S.slam = true; }
    render();
    if (S.slam === false && d.binding && !d.error) { const k = $('.keys.big'); if (k) setTimeout(() => burstAt(k, 26), 120); }
  },
  history_add: (e) => {
    S.snap.history = [e, ...S.snap.history].slice(0, cfg().history_max);
    S.freshHist = e.id;
    if (S.page === 'history') render();
    else if (IS_MAC && S.page === 'general') { const rows = $('#core-rows'); if (rows) rows.innerHTML = macCoreRows(); }
    else if (S.page === 'general') { const b = $('#tgt-body'); if (b) b.innerHTML = tgtBody(true); }
  },
  toast: (d) => toast(d.kind, d.msg),
  // 20 Hz while recording, only while the window is visible (ui.rs).
  level: (v) => {
    if (S.snap?.status.mode !== 'recording') return;
    SCOPE.lvT = v;
    vuSet(v);
  },
  bands: (bands) => {
    if (S.snap?.status.mode !== 'recording' || !Array.isArray(bands)) return;
    SCOPE.bands.push(...bands);
    SCOPE.bands = SCOPE.bands.slice(-72);
    if (IS_MAC) drawDockWave();
  },
  heard: (d) => {
    if (Array.isArray(d?.wave)) SCOPE.bands = d.wave.slice(-72);
    if (typeof d?.text !== 'string') return;
    S.lastHeard = d.text;
    if (IS_MAC) macDock();
    if (S.page === 'general') {
      const words = document.getElementById('read-words');
      if (words) words.innerHTML = coreReadAlong();
      const target = document.getElementById('tgt-body');
      if (target) target.innerHTML = tgtBody(true);
    }
  },

  // ── benchmark ──
  bench_take: (d) => {
    const b = S.bench;
    b.take = d; b.view = 'take'; b.race = null;
    if (S.page !== 'bench') return;
    refreshBench();
    if (d.score) startReveal();
  },
  race_start: (d) => {
    S.bench.race = { running: true, audio_ms: d.audio_ms, lineup: d.lineup, rows: {}, first: null };
    refreshBench();
  },
  race_step: (d) => {
    const r = S.bench.race; if (!r) return;
    r.rows[d.id] = { ...(r.rows[d.id] || {}), phase: d.phase, run: d.run, of: d.of };
    if (d.phase === 'load') SFX.step();
    benchPart('board', raceBoard());
  },
  race_result: (d) => {
    const r = S.bench.race; if (!r) return;
    r.rows[d.id] = { ...(r.rows[d.id] || {}), ...d };
    // Clip runs: the first verdict in (your active model — it races first)
    // goes straight to the terminal. A read-along take keeps showing yours.
    if (!r.first && d.score && !S.bench.take) {
      r.first = d.id;
      S.bench.view = d.id;
      if (S.page === 'bench') { refreshBench(); startReveal(); }
      return;
    }
    (d.error ? SFX.miss : SFX.step)();
    benchPart('board', raceBoard());
  },
  race_end: (d) => {
    const r = S.bench.race; if (!r) return;
    r.running = false;
    stopAudio();
    const won = !d.cancelled && Object.values(r.rows).some((x) => x.score);
    if (won) SFX.win();
    refreshBench();
    if (won) { const best = document.querySelector('#board .b-row.best'); if (best) burstAt(best, 30, 1.2); }
  },
  // ── files ──
  files: (d) => { if (!S.snap) return; S.snap.files = d; refreshFiles(); },
  files_drag: (d) => {
    S.drag = d.on ? d : null;
    veil();
    const z = document.getElementById('f-drop');
    if (z) { z.classList.toggle('hot', !!S.drag); z.innerHTML = filesDrop(); }
  },
  files_added: (d) => {
    const extra = [d.already && `${d.already} already in the list`, d.skipped && `${d.skipped} not audio`].filter(Boolean).join(' · ');
    if (d.added) toast('ok', `${d.added} file${d.added === 1 ? '' : 's'} queued${extra ? ` · ${extra}` : ''}`);
    else toast(d.already ? 'info' : 'error', extra || 'nothing to transcribe in there');
    S.drag = null; veil();
    if (d.added && S.page !== 'files') ACT.page({ dataset: { page: 'files' } });
  },
  perf: (d) => {
    S.snap.perf = d;
    // Don't yank the table out from under someone typing in perf_max.
    if (S.page === 'perf' && !document.activeElement?.matches('input')) render();
    if (IS_MAC && S.page === 'general') { const rows = $('#core-rows'); if (rows) rows.innerHTML = macCoreRows(); }
    // Core: the new run lands in the window, the odometer rolls to it.
    if (S.page === 'general') {
      const b = $('#tgt-body'); if (b) b.innerHTML = tgtBody(true);
      const lat = $('#lat'), v = d.entries[0]?.total_ms;
      if (lat && v != null) { lat.dataset.odo = String(Math.round(v)); decorate($('#stage')); }
      const metrics = document.getElementById('run-metrics'); if (metrics) metrics.innerHTML = runMetrics();
    }
    renderChrome();
  },
};

// Scripts Rust runs via evaluate_script don't always surface on window.onerror,
// so catch here and ship the stack home to the log.
window.dv = {
  recv: (m) => {
    try { (ON[m.ev] || ((d) => console.warn('unhandled', m.ev, d)))(m.data); }
    catch (e) { ipc('jserror', { msg: `recv ${m.ev}: ${e && e.stack || e}` }); }
  },
};

// ── us → Rust ────────────────────────────────────────────────────────────

/// Two-click guard for destructive buttons. First click arms, second fires,
/// three seconds of hesitation disarms.
const armed = (tag, fire) => {
  if (S.confirm === tag) { S.confirm = null; fire(); return; }
  S.confirm = tag;
  render();
  setTimeout(() => { if (S.confirm === tag) { S.confirm = null; render(); } }, 3000);
};

const ACT = {
  page: (el) => {
    if (S.page === 'bench' && el.dataset.page !== 'bench') benchDisarm(); // leaving = dictation back to your cursor
    S.page = el.dataset.page; S.confirm = null; render(); $('#page').scrollTop = 0;
    veil();
  },
  // ── benchmark ──
  bench_pick: (el) => {
    const b = S.bench;
    if (b.race?.running) return; // one tape at a time
    b.clip = el.dataset.id; b.take = null; b.race = null; b.view = 'take'; b.revealed = 0; clearInterval(b.timer);
    stopAudio();
    if (b.armed) ipc('bench_arm', { reference: clip().script }); // re-arm against the new script
    render();
  },
  // ▶ Run benchmark: the clip, every installed model, active one first.
  race_clip: () => {
    const b = S.bench, c = clip();
    if (!c || b.race?.running) return;
    SFX.unlock(); SFX.arm();
    b.take = null; b.view = 'take'; b.revealed = 0; clearInterval(b.timer);
    benchPart('term-body', termBody());
    ipc('race', { clip: c.id, ...raceScope() });
    stopAudio();
    if (S.play) {
      b.audio = new Audio(`/clip/${encodeURIComponent(c.id)}`);
      b.audio.play().then(progressLoop).catch(() => { b.audio = null; });
    }
  },
  play: (el) => { S.play = !S.play; pref.set('dv.play', S.play); el.checked = S.play; },
  // "or read it yourself →": arm against the clip's script.
  bench_arm: () => {
    const c = clip(); if (!c) return;
    SFX.unlock(); // the click is our one chance to get an AudioContext
    stopAudio();
    Object.assign(S.bench, { armed: true, take: null, race: null, view: 'take', revealed: 0 });
    clearInterval(S.bench.timer);
    ipc('bench_arm', { reference: c.script });
    SFX.arm();
    render();
  },
  bench_disarm: () => { benchDisarm(); render(); },
  race: () => ipc('race', raceScope()),
  // Device chips are multi-select, but never zero: an empty race is a no-op with extra steps.
  bench_dev: (el) => {
    const d = el.dataset.dev, cur = benchDevs();
    const next = Object.keys(DEV).filter((x) => x === d ? !cur.includes(d) : cur.includes(x));
    if (!next.length) return;
    S.bench.devs = next; pref.set('dv.bdevs', next);
    refreshBench();
  },
  race_cancel: () => { ipc('race_cancel'); stopAudio(); },
  bench_view: (el) => {
    S.bench.view = el.dataset.id;
    render();
    startReveal();
  },
  sfx: () => { S.sfx = !S.sfx; pref.set('dv.sfx', S.sfx); SFX.unlock(); render(); },
  step: (el, e) => {
    const input = document.getElementById(el.dataset.for);
    if (!input) return;
    const by = Number(input.step) || 1, k = e && e.shiftKey ? 10 : 1;
    const next = Math.min(Number(input.max), Math.max(Number(input.min), (Number(input.value) || 0) + Number(el.dataset.d) * by * k));
    if (next === Number(input.value)) return;
    input.value = next;
    input.dispatchEvent(new Event('change', { bubbles: true })); // same path as typing
  },
  // Both go to the tray. Real quitting lives in the tray menu, on purpose.
  win_min: () => ipc('win_min'),
  win_close: () => ipc('win_close'),
  set: (el) => {
    if (el.classList.contains('tile') && !el.classList.contains('on')) burstAt(el, 18, 0.8);
    ipc('set', { key: el.dataset.k, value: el.dataset.v });
  },
  // Same, but data-v is JSON: booleans and null survive the trip.
  fset: (el) => ipc('set', { key: el.dataset.k, value: JSON.parse(el.dataset.v) }),
  filter_add: () => {
    const input = document.getElementById('filter-word');
    const word = input?.value.trim();
    if (!word || cfg().filter_words.includes(word)) return;
    ipc('set', { key: 'filter_words', value: [...cfg().filter_words, word] });
    input.value = '';
  },
  filter_remove: (el) => {
    const index = Number(el.dataset.index);
    ipc('set', { key: 'filter_words', value: cfg().filter_words.filter((_, i) => i !== index) });
  },
  // ── files ──
  files_browse: () => ipc('files_browse'),
  files_stop:   () => ipc('files_stop'),
  files_save:   () => ipc('files_save'),
  files_clear:  () => armed('files', () => { stopFilePlay(); ipc('files_clear'); }),
  files_copy:   (el) => ipc('files_copy', el.dataset.id ? { id: Number(el.dataset.id) } : {}),
  files_retry:  (el) => ipc('files_retry', { id: Number(el.dataset.id) }),
  files_reveal: (el) => ipc('files_reveal', { id: Number(el.dataset.id) }),
  files_remove: (el) => {
    const id = Number(el.dataset.id);
    if (S.fplay.id === id) stopFilePlay();
    ipc('files_remove', { id });
  },
  // ▶ the original: one at a time, a second click stops it.
  files_play: (el) => {
    const id = Number(el.dataset.id), was = S.fplay.id;
    stopFilePlay();
    if (was !== id) {
      const a = new Audio(`/file/${id}`);
      S.fplay = { id, audio: a };
      a.onended = () => { stopFilePlay(); refreshFiles(); };
      a.play().catch(() => { toast('error', "can't play it: the file moved, or this window doesn't speak that format"); stopFilePlay(); refreshFiles(); });
    }
    refreshFiles();
  },
  learn: () => {
    S.learnErr = null;
    S.learning = !S.learning;
    ipc(S.learning ? 'learn' : 'learn_cancel');
    render();
  },
  mics: () => ipc('mics'),
  model_download: (el) => ipc('model_download', { id: el.dataset.id }),
  model_cancel: () => ipc('model_cancel'),
  model_use: (el) => { if (el.classList.contains('btn')) burstAt(el, 18, 0.8); ipc('model_use', { id: el.dataset.id }); },
  theme_menu: () => {
    if (document.getElementById('theme-panel')) { themeClose(); return; }
    const p = document.createElement('div');
    p.id = 'theme-panel'; p.className = 'theme-panel'; p.setAttribute('role', 'dialog');
    p.innerHTML = themePanel();
    const r = $('#tb-theme').getBoundingClientRect(); // hang it off the button, right-aligned
    p.style.top = `${r.bottom + 6}px`;
    p.style.right = `${Math.max(6, innerWidth - r.right)}px`;
    document.body.append(p);
    $('#tb-theme').classList.add('open');
    p.querySelector('.tp-tile.on')?.scrollIntoView({ block: 'center' });
  },
  theme_pick: (el) => {
    const id = el.dataset.id;
    paint(id);
    pref.set('dv.theme', id);
    S.snap.config.theme = id; // so the close below doesn't snap back before Rust confirms
    themeClose();
    ipc('set', { key: 'theme', value: id });
    const r = $('#tb-theme').getBoundingClientRect();
    sparks(r.left + r.width / 2, r.bottom, 22);
  },
  speed_metric: (el) => { S.speed = el.dataset.id; pref.set('dv.speed', S.speed); render(); },
  autostart: (el) => ipc('autostart', { on: el.checked }),
  autostart_flip: () => ipc('autostart', { on: !S.snap.autostart }),
  model_info: (el) => { S.info = S.info === el.dataset.id ? null : el.dataset.id; render(); },
  // Right-click ▸ Benchmark: straight to the race, active model, current device.
  bench_go: () => { ACT.page({ dataset: { page: 'bench' } }); ACT.race_clip(); },
  model_delete: (el) => armed(`del:${el.dataset.id}`, () => ipc('model_delete', { id: el.dataset.id })),
  model_dir: () => ipc('model_dir', { path: $('#custom-dir').value }),
  history_delete: (el) => ipc('history_delete', { id: Number(el.dataset.id) }),
  history_clear: () => armed('clear', () => ipc('history_clear')),
  perf_clear: () => armed('perf', () => ipc('perf_clear')),
  copy: (el) => ipc('copy', { id: Number(el.dataset.id) }),
  open: (el) => ipc('open', { what: el.dataset.what }),
  url: (el) => ipc('url', { url: el.dataset.url }),
};

// ── themes ───────────────────────────────────────────────────────────────
//
// A theme is a bag of --io-* variables (themes.js) poured over :root as
// inline styles, "default" (impulse-doom) too: it carries gradient ends
// theme.css can't hold without leaking them into the rest. Hover a
// tile = preview on the whole app, live. Leave = back to what you had. Click
// = keep it (config.toml, plus localStorage so the next launch paints the
// right colours before Rust even says hello).

const THEMES = window.DV_THEMES || [];
const THEME_GROUPS = [['dark', 'dark'], ['light', 'light'], ['retro', 'phosphor'], ['extreme', 'extreme'], ['a11y', 'accessible']];
const theme = (id) => THEMES.find((t) => t.id === id) || THEMES[0];
const tri = (t) => ['--io-accent', '--io-surface-raised', '--io-text-primary'].map((k) => t?.vars[k] || 'transparent');
let painted = null;
const paint = (id) => {
  if (painted === id) return;
  const t = theme(id), root = document.documentElement;
  [...root.style].filter((p) => p.startsWith('--io-')).forEach((p) => root.style.removeProperty(p));
  if (t) Object.entries(t.vars).forEach(([k, v]) => root.style.setProperty(k, v));
  root.dataset.mode = t?.mode || 'dark';
  painted = id;
  readCols();
  if (S.page === 'general' && S.snap) scopeDraw();
};

/// The terminal's swatch: the theme's ground, its accent as the frame and the
/// prompt, its text colour as the cursor.
const swatch = (t, cls = '') => {
  const [acc, , txt] = tri(t), bg = t?.vars['--io-surface-base'] || 'transparent';
  return `<span class="swatch ${cls}" style="background:${bg};border-color:${acc};color:${acc}"><b>❯</b><i style="background:${txt}"></i></span>`;
};
const GROUP_JP = { dark: '闇', light: '光', retro: '蛍光', extreme: '極', a11y: '見易' };

function themePanel() {
  const cur = cfg().theme;
  let n = 0;
  return `<div class="tp-head"><span>theme</span><b id="tp-name">${esc(theme(cur).name)}</b><span class="spacer"></span><span class="dim" id="tp-desc">${esc(theme(cur).desc)}</span></div>
    <div class="tp-body">${THEME_GROUPS.map(([mode, label]) => {
      const ts = THEMES.filter((t) => t.mode === mode);
      return when(ts.length, () => `<div class="tp-label">${GROUP_JP[mode] || ''}<span>${label}</span></div><div class="tp-grid">${ts.map((t) =>
        `<button class="tp-tile ${t.id === cur ? 'on' : ''}" data-act="theme_pick" data-id="${t.id}" title="${esc(t.desc)}" style="--d:${n++}">${swatch(t)}<span>${esc(t.name)}</span></button>`).join('')}</div>`);
    }).join('')}</div>
    <div class="tp-foot">hover to try one on · click keeps it · <kbd>Esc</kbd> puts yours back</div>`;
}

const themeClose = () => {
  const p = document.getElementById('theme-panel');
  if (!p) return;
  p.remove();
  $('#tb-theme').classList.remove('open');
  paint(cfg().theme); // a preview never outlives the panel
};

document.addEventListener('mouseover', (e) => {
  const p = document.getElementById('theme-panel');
  if (!p) return;
  const tile = e.target.closest('.tp-tile');
  const t = tile ? theme(tile.dataset.id) : theme(cfg().theme);
  if (tile || !e.target.closest('#theme-panel')) {
    paint(t.id);
    $('#tp-name').textContent = t.name;
    $('#tp-desc').textContent = t.desc;
  }
});

// ── right-click menu ─────────────────────────────────────────────────────
//
// WebView2's own menu (Back / Refresh / Save as / Print) is a web page's
// menu, and this isn't a web page. Ours does app things: swap the device,
// swap the model, race it, grab the last transcript, get out of the way.
// Text fields keep the native one: cut/copy/paste is what you want there.

const ctxHtml = () => {
  const s = S.snap, c = cfg(), last = s.history[0];
  const item = (act, label, attrs = '', hint = '') =>
    `<button class="ctx-item" data-act="${act}" ${attrs}><span>${label}</span>${when(hint, `<span class="ctx-hint">${hint}</span>`)}</button>`;
  const devs = devices().map((d) => devBtn(d, c.device === d.device)).join('');
  const models = s.models.filter((m) => m.installed).map((m) =>
    item(m.id === s.active_model ? 'noop' : 'model_use', `<i class="ctx-dot ${m.id === s.active_model ? 'on' : ''}"></i>${esc(m.name)}`, `data-id="${m.id}"`, (ENG[m.engine] || [m.engine])[0]));
  return `<div class="ctx-head"><span class="dot ${modelState().cls}"></span>${esc(MODE_TEXT[s.status.mode] || s.status.mode)}<span class="spacer"></span>v${esc(s.version)}</div>
    <div class="ctx-label">run on</div><div class="seg ctx-seg">${devs}</div>
    ${when(models.length > 1, () => `<div class="ctx-label">model</div>${models.join('')}`)}
    <div class="ctx-sep"></div>
    ${item('files_browse', `${I.files}Transcribe audio files…`)}
    ${item('bench_go', `${I.bench}Benchmark this setup`)}
    ${when(last, () => item('copy', `${I.copy}Copy last transcript`, `data-id="${last.id}"`))}
    ${item('open', `${I.folder}Open logs`, 'data-what="logs"')}
    ${when(!IS_MAC, () => item('autostart_flip', `<i class="ctx-dot ${s.autostart ? 'on' : ''}"></i>Start at login`))}
    <div class="ctx-sep"></div>
    ${item('win_min', IS_MAC ? 'Minimise' : 'Minimise to tray', '', IS_MAC ? '⌘M' : 'Esc')}
    ${item('win_close', IS_MAC ? 'Close window' : 'Close to tray', '', IS_MAC ? '⌘W' : 'Alt+F4')}`;
};

const ctxClose = () => document.getElementById('ctx')?.remove();
document.addEventListener('contextmenu', (e) => {
  if (e.target.closest('input, textarea')) return;
  e.preventDefault();
  ctxClose();
  const m = document.createElement('div');
  m.id = 'ctx'; m.className = 'ctx'; m.setAttribute('role', 'menu');
  m.innerHTML = ctxHtml();
  document.body.append(m);
  // Open where you clicked, flipped back inside the window near the edges.
  // offset*, not getBoundingClientRect: the open animation scales it to 96%
  // and the rect would lie by exactly that much.
  m.style.left = `${Math.max(6, Math.min(e.clientX, innerWidth - m.offsetWidth - 6))}px`;
  m.style.top = `${Math.max(6, Math.min(e.clientY, innerHeight - m.offsetHeight - 6))}px`;
});
// Any click closes it: inside, after the item's action runs (bubbling hits
// the action handler first); outside, straight away.
document.addEventListener('click', () => setTimeout(ctxClose), true);
document.addEventListener('mousedown', (e) => {
  if (!e.target.closest('#theme-panel, #tb-theme')) themeClose();
}, true);
window.addEventListener('blur', ctxClose);
document.addEventListener('wheel', ctxClose, { passive: true });

document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-act]');
  // Inputs keep their native toggle: preventDefault on a checkbox click makes
  // the browser undo the flip AFTER our handler runs.
  if (el && ACT[el.dataset.act]) { if (el.tagName !== 'INPUT') e.preventDefault(); ACT[el.dataset.act](el, e); }
});

/// Every settings input is `data-key=<config field>`. Coerce by kind, ship it.
const valueOf = (el) => {
  const k = el.dataset.key;
  if (el.type === 'checkbox') {
    if (k === 'fbdirector') return el.checked ? '127.0.0.1:17879' : null;
    return el.checked;
  }
  if ('num' in el.dataset) return Number(el.value) || 0;
  if ('lines' in el.dataset) return el.value.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
  if (k === 'input_device' || k === 'fbdirector') return el.value.trim() || null;
  return el.value;
};

document.addEventListener('change', (e) => {
  if (e.target.matches('[data-bmodels]')) { S.bench.models = e.target.value; pref.set('dv.bmodels', e.target.value); return; }
  if (e.target.matches('[data-model-use]')) { if (e.target.value) ipc('model_use', { id: e.target.value }); return; }
  const el = e.target.closest('[data-key]');
  if (el) ipc('set', { key: el.dataset.key, value: valueOf(el) });
});

// The titlebar is ours, so dragging is too: mousedown anywhere on it that
// isn't a button hands the drag to Windows (Rust calls drag_window()).
// Double-click does nothing — there is no maximise, by design.
$('#titlebar').addEventListener('mousedown', (e) => {
  if (e.button === 0 && !e.target.closest('button')) { e.preventDefault(); ipc('win_drag'); }
});
$('#titlebar').addEventListener('dblclick', (e) => e.preventDefault());

document.addEventListener('keydown', (e) => {
  // While rebinding, the keyboard belongs to the hook. Don't let Space click
  // buttons or Tab wander off.
  if (S.learning) { e.preventDefault(); return; }
  if (IS_MAC && e.metaKey && !e.altKey && !e.ctrlKey && !e.shiftKey && ['m', 'w'].includes(e.key.toLowerCase())) { e.preventDefault(); if (e.key.toLowerCase() === 'm') ACT.win_min(); else ACT.win_close(); return; }
  if (e.key === 'Escape') { if (document.getElementById('theme-panel')) themeClose(); else if (document.getElementById('ctx')) ctxClose(); else if (!IS_MAC && !e.target.matches('input, textarea, select')) ACT.win_min(); return; }
  if (e.key === 'Enter' && e.target.id === 'custom-dir') ACT.model_dir();
  if ((e.key === 'Enter' || e.key === ' ') && e.target.id === 'f-drop') { e.preventDefault(); ACT.files_browse(); }
  if (e.key === 'Enter' && e.target.matches('input[data-key]')) e.target.blur();
});

// The spark canvas, and the first theme paint before the first frame (not
// after hello: localStorage remembers what Rust will say).
FX.cv = $('#fx'); FX.x = FX.cv.getContext('2d'); FX.size();
addEventListener('resize', () => { FX.size(); if (IS_MAC && S.snap) drawDockWave(); });
paint(pref.get('dv.theme', 'default'));
document.fonts?.ready.then(() => { if (S.snap) { segSnap($('#page')); decorate($('#page')); renderNav(); } });

// Refresh relative timestamps without spamming Rust.
setInterval(() => { if (S.page === 'history' && !document.activeElement?.matches('input')) render(); }, 30000);

ipc('hello');
})();
