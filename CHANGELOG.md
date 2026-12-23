# Changelog

## 0.7.0 · unreleased

**No browser inside.**

- **The window is native on Windows.** Our own Win32 window, drawn with
  Direct2D and DirectWrite. WebView2 is gone from the Windows build, and so
  are the six processes it kept running next to a dictation tool. Linux and
  macOS keep the webview for now.
- **New look, from scratch.** Every model has a cover, drawn in code: a fan
  with a plume per language, a leaf in squares for int8, rings, a ribbon. The
  room takes the active model's colours. Switch models and the covers trade
  places while the colour wipes across.
- **You see your voice.** Hold the key and the bar at the bottom grows into
  the window: three layers, body, vowels and the s, from the real samples. Let
  go, a line reads through it, and each word climbs out of the piece of sound
  it came from. Every dictation keeps its shape in the list.
- **A bar over the taskbar.** Dictate into any program and a dot comes up in
  the middle of the main screen, opens, and your voice runs through it and
  bends its edge. Let go: a line reads it, the words climb out, it leaves.
  Under them: release to text in ms, how many words, and how many a second
  the model makes at that pace. A long dictation shows its last two lines.
  Three of them: Flow is round and your voice bends its edge, Blocks is
  square and made of cells that click into place, Orb is a circle with your
  voice around it and the words come out of the middle. In the theme's
  colour or any other.
  It has its own page: style, colour, size, how solid the background is (down to none at
  all), and whether it shows the words and the numbers. The bar shows up
  while you drag.
  Clicks go through, focus stays where it was, nothing runs in between.
  `overlay = false`, or the switch, and it's gone.
- **Filters.** Takes out the uh, the "the the" and whatever words you put on
  the list, before anything is typed. Rules, not a model: about ten
  microseconds. "um" only goes when you're speaking English, because in
  Portuguese it's a word. On by default; `filters = false`, or the switch, and
  the text goes straight through. The benchmark always scores the raw words.
- **A mic button.** Hold it to try dictation without leaving the window.
- **For everybody:** Tab, arrows, Enter and Esc reach everything, with a ring
  you can see. Screen readers get names, states and news. Text contrast is at
  least 4.5:1 in all 41 themes, and a test keeps it there. Animations off in
  Windows means off here.
- **Resizes and maximises**, down to 960x640. The sidebar folds.
- **Quiet:** nothing is drawn while the window is in the background or closed.
- **New icon:** five bars of a voice. The tray keeps its status light.
- **History** entries carry the shape of the clip (`wave` in history.json).
  Old files still load; the shape is just missing.
- Start it twice and the second one brings up the first one's window.
- `--sandbox [clip [file...]]`: a second instance for working on the UI.

## 0.6.0 · 2026-12-12

**The settings window speaks DivineTerminal now.**

- **New skin, same app.** Kode Mono and JetBrains Mono (both OFL, inside the
  exe, so it looks the same offline), a rail with hex numbers and a sliding
  ink, page heads with the kanji in outline and a gradient word, cards whose
  corner ticks grow when you look at them. All 40 themes still work: the new
  look is mixed from their `--io-*` colours.
- **Core is a stage.** The status word glitches between states, a ring of
  bars around the mic is your voice while you hold the key (a real mic level,
  measured every 50 ms on the capture thread, sent only to a visible window)
  and a sweep while it thinks. Audio gets a level meter fed by the same
  number. On release the ring burns into
  particles that fly into a window showing what the last runs delivered.
  The release → text number rolls like an odometer.
- **impulse-doom is the default theme**, DivineTerminal's own: impulse's
  chocolate room, corpo-doom's #FF005D wire, a pink-to-violet gradient. It
  takes the `default` id, so anyone on the stock theme gets it; the old
  default is still in the picker as **corpo-doom**. 41 themes now.
- **The chosen thing gets the comet rim:** the output mode, the active model,
  the race winner. Output modes carry a tiny live demo of how each one types.
- **Engine card** gets a model picker (installed models) and a load line.
- **Speed bars race:** each grows for as long as its number says. **Perf**
  gets the median split of a run (resample, queue, asr, deliver) as one bar,
  from the times Rust already measures. **Benchmark's** grade is an ink hanko.
- **Nothing scrolls the page.** Window is 1200×780 (was 1100×720), still
  fixed, still no maximise, and every page fits it. Only lists that can grow
  without end (models, runs, history, the race board, files) scroll, inside
  their own box, and keep their place when the page repaints.
- **New Output tab** (0x01): the four ways the words land, with bigger live
  demos, and the typing knobs they use (also still on Advanced). Core keeps
  the stage, the shortcut and the engine; the mode chip on the stage links
  here.
- **New icon:** a pink mic on a violet stand, drawn at every size from 16 to
  256, so the window and the taskbar stop blowing up the 32px tile. The tray
  keeps its status light as a dot on the mic: red while recording, amber
  while transcribing, blue while typing.
- **About** credits the author: Magnus Leatti (layer07).

## 0.5.0 · 2026-11-04

**Files: the voice notes you don't have time to hear.**

- **New Files tab.** Drop audio anywhere on the window (it jumps to the tab),
  click to browse, or drop a whole folder: a WhatsApp export opens one level
  down. Each file queues, decodes and transcribes with live progress, then
  sits there with its text, a ▶ to hear the original, copy, retry (another
  model?) and *show in folder*.
  - **Formats:** Ogg/Opus (WhatsApp, Telegram), `.opus`, MP3, M4A/MP4, AAC,
    WAV, FLAC, WebM/MKV.
  - **Output:** one document or one file per audio; TXT, Markdown, or SRT
    subtitles with sentence timing (several files share one clock, back to
    back). Order by name (chronological for WhatsApp's names), file date, or as
    dropped. Copy or Save…, with native dialogs.
  - **Its own model:** pick any installed model and device for files. It
    loads its own copy, so dictation keeps working while a podcast chews; a
    CPU copy stays warm for a minute, a GPU one leaves at once and parks the
    dictation model off the card meanwhile, like a race.
  - **Long audio** is cut only past two minutes, at the quiet spots. Voice
    notes go in whole: every cut costs a stray full stop.
- **Opus decoding.** symphonia reads Ogg but has no Opus decoder; libopus now
  decodes it (`unsafe-libopus`, the reference decoder transpiled to Rust: no C
  toolchain). WhatsApp-profile Opus (16 kHz VoIP, 16 kbps) transcribes at the
  same accuracy as the MP3 it came from, give or take what 16 kbps throws away.
- **`divinevoice transcribe <files|folders>`**: the Files tab without the
  window. Merged to stdout or `--out file`, one file each with `--out folder/`,
  `--format txt|md|srt`.
- **Fix: "600 ,000" in what you dictate.** Parakeet's number formatter puts a
  space before thousands groups; only the benchmark judge was fixing it. Now
  every transcript is.

## 0.4.0 · 2026-11-03

**Linux. And a Mac port from outside.**

- **Linux** (X11, Wayland, even a TTY). Built and tested natively on Arch:
  - **Hotkey** read straight from `/dev/input`, so it works under any
    compositor. It hears keys but can't swallow them (that would mean grabbing
    the whole keyboard), so bind a key that does nothing on its own: F13–F24,
    Pause, a lone RCtrl.
  - **Paste and Type** through a uinput virtual keyboard. Unicode mode falls
    back to Paste. If nothing can type, the transcript waits on your clipboard.
  - Config in `~/.config/DivineVoice`, models and logs in
    `~/.local/share/DivineVoice`. Settings window on WebKitGTK, tray via
    AppIndicator, *Start with Windows* via `~/.config/autostart`.
  - CPU only for now. Same accuracy as Windows (Unified int8: AlterMann 3.4%,
    Leftmost 3.8% WER), 23–25× real-time on a Ryzen 7 5825U.
  - Needs the `input` group. Build steps in the README.
- **macOS port**, contributed by Pedro Almeida: Core Graphics hotkey,
  pasteboard + Command+V, and `scripts/package-macos.sh` builds a signed
  `DivineVoice.app` for local use.
- **Fix: a stalled model download could never finish.** If every byte arrived
  but the final rename failed (an antivirus holding a 2.4 GB file), every retry
  failed with HTTP 416 until you deleted the `.part` by hand. Now it just
  finishes the rename.
- **Fix: raising the max recording length cut long takes short.** The
  watchdog kept the old limit until restart and flipped the tray to idle
  while you were still talking.
- Under the hood: the hotkey's decision logic (`chord.rs`) is shared by
  Windows and Linux, same code, same tests. Each OS only decodes its own key
  events.

## 0.3.2 · 2026-10-29

- **Driver off reads as off.** Without the Interception driver, Type mode's
  pill turns red with an *install it →* link (steps in the tooltip). Nothing
  else needs it: Paste is the default and the app runs fine without it.
- Core ▸ Engine says *No model yet: pick one →* instead of "on missing".

## 0.3.1 · 2026-10-29

- **Fix: fresh installs couldn't download the default model.** The config
  points at Parakeet Ultra before it exists, and the Models page showed it as
  ACTIVE instead of offering Download. A model is now active only once it's on
  disk; until then nothing is, and the status says "No model yet".

## 0.3.0 · 2026-10-28

**GPU, more models, receipts.**

- **CPU, CUDA or DirectML**, one click on Core (CPU stays the default). GPUs are
  probed for real at startup; one that can't come up is greyed out with the
  reason in English, never silently run on the CPU.
- **DirectML first-shape fix.** DirectML only runs fast on the first input
  length it ever sees. GPU clips are now padded to a fixed 6 s bucket, and the
  GPU is primed while you hold the hotkey. Parakeet v3 on an RTX 3080: 304 →
  92 ms per real phrase, ahead of an i9-14900KF's 125 ms.
- **Three new models:** Cohere Transcribe (2B, fewest errors in our race),
  Nemotron 3.5 (40 locales), Nemotron Streaming English. Seven total.
- **ⓘ on every model:** maker, date, size, license, languages, published WER,
  our measured numbers, *pick it if / skip it if*.
- **Language setting** (Cohere needs one; Nemotron 3.5 likes one).
- **Speed tab:** every model, CPU vs DirectML, measured with real phrase
  lengths and pauses.
- **Benchmark:** one model or all, on any set of devices, CPU-vs-GPU board.
- **Start with Windows** (Core, or the right-click menu).
- **40 themes** on the titlebar: hover previews live, click keeps it.
- **Right-click menu** of our own: device, model, benchmark, last transcript.
- **Fixes:** a fresh install no longer sits at "no model" after its first
  download; re-picking a failed model retries; concurrent settings writes can't
  undo each other; GPU races park the dictation model instead of fighting it
  for VRAM; a GPU that dies mid-clip re-runs your sentence on CPU.
- `bench --device --first --gap --press --json`, `race --models --devices`.

## 0.2.0 · 2026-10-28

**First public cut.** Rewritten from a private tool.

- Push-to-talk dictation: hold, talk, let go, text lands at your cursor.
- NVIDIA Parakeet on the CPU via parakeet-rs / ONNX Runtime; Ultra, Unified
  and v3 in a one-click catalogue with resumable downloads.
- Paste / Paste plain / Unicode / Type (Interception HID scancodes: survives
  Parsec and hardware KVMs).
- Benchmark tab: the same tape through every model, word-by-word graded reveal,
  letter grade, leaderboard. Two built-in clips.
- Perf tab: release → text latency, p50/p95, ×real-time, cold-start tax.
- Frameless settings window, tray-first, no Electron.
