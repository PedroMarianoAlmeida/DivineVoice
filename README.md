<p align="center">
  <img src="ui/mascot.webp" width="120" alt="The DivineVoice mascot">
</p>

<h1 align="center">DIVINE<i>//</i>VOICE</h1>

<p align="center"><b>Hold the shortcut. Talk. Let go. Text appears at your cursor.</b></p>

Local push-to-talk dictation for Apple Silicon Macs. Speech recognition runs on
your Mac after you download a model. No cloud, account, or telemetry.

This is the macOS fork of [layer07/DivineVoice](https://github.com/layer07/DivineVoice).

<p align="center">
  <img src="docs/macos-recording.webp" width="820" alt="DivineVoice on macOS recording with Parakeet Ultra">
</p>

<p align="center">
  <img src="docs/macos-model.webp" width="820" alt="DivineVoice on macOS with Parakeet Unified selected">
</p>

## Install

1. Download the Apple Silicon ZIP from [Releases](https://github.com/PedroMarianoAlmeida/DivineVoice/releases).
2. Extract it and move `DivineVoice.app` to Applications.
3. Open DivineVoice, then use its menu bar icon to open Settings.
4. In **Models**, download or select a model. Parakeet Ultra supports 25 languages; Parakeet Unified int8 is a smaller English model.
5. Put your cursor in a text field. Hold the shortcut shown on Core, speak, and release it to send the text.

The default shortcut is **Control + Space**. You can change it on Core. Choose a
shortcut that does not conflict with another app or a macOS keyboard shortcut.

### Permissions

DivineVoice needs these permissions under **System Settings > Privacy & Security**:

- **Microphone** to record your voice.
- **Input Monitoring** to hear the global shortcut.
- **Accessibility** to send text to another app.

Quit and reopen DivineVoice after granting Input Monitoring. If an updated build
is not recognized, remove its old Input Monitoring and Accessibility entries,
add `DivineVoice.app` from Applications again, and restart the app.

The current release is ad-hoc signed and is not notarized. macOS may block it
when first opened. Replacing an ad-hoc signed build can require granting privacy
permissions again.

## Features

- Local dictation with a live waveform and an optional history of transcripts.
- Model selection, language settings, themes, and shortcut rebinding.
- Paste, Paste plain, and Unicode text delivery. Paste restores previous
  clipboard text when available; other clipboard formats are not preserved.
- Filters for filler sounds, repeated short words, padding, and custom words.
- File transcription with text, Markdown, and SRT output.
- CPU benchmarks and performance measurements.

**Overlay: work in progress.** The floating overlay is not available on macOS
yet. The Core window shows the live waveform and latest transcript instead.

The macOS build uses CPU only. HID Type mode, fbdirector, and Start at login are
not available. See the [prerelease notes](https://github.com/PedroMarianoAlmeida/DivineVoice/releases/tag/v0.7.0-macos.1)
for the workflows tested so far.

## Models

| Model | Download | Languages |
| --- | --- | --- |
| Parakeet Ultra | 2.5 GB | 25 languages, detected automatically |
| Parakeet Unified int8 | 660 MB | English |
| Parakeet Unified | 2.5 GB | English |
| Parakeet v3 | 2.5 GB | 25 languages, detected automatically |
| Cohere Transcribe int8 | 3.1 GB | 14 languages; select one in Core |
| Nemotron 3.5 | 2.6 GB | 40 locales |
| Nemotron Streaming | 2.5 GB | English |

Models are downloaded separately from their ONNX export providers on
Hugging Face. You can also select a compatible model folder in **Models**.

## Configuration

Settings are stored in `~/Library/Application Support/DivineVoice/config.toml`.
Models, logs, and optional transcript history are stored in the same directory.
Most settings can be changed in the app. History is off by default. The `debug`
log level also records transcript text.

## Command line

The app includes commands for model management, file transcription, and
benchmarking. The executable is inside the app bundle:

```bash
DV="/Applications/DivineVoice.app/Contents/MacOS/divinevoice"

"$DV" --version
"$DV" models
"$DV" fetch parakeet-ultra
"$DV" transcribe ~/Downloads/voice-note.ogg --out ~/Desktop/transcript.txt
"$DV" transcribe ~/Downloads/voice-note.ogg --format srt --out ~/Desktop/subtitles.srt
"$DV" bench --clip 01_altermann --model parakeet-unified-int8 --device cpu --iters 1
"$DV" race --clip 01_altermann --models active --devices cpu
```

The file and benchmark commands need a compatible model to be downloaded first.
The CLI uses the same configuration and models as the app.

## Build

On an Apple Silicon Mac with Rust and Xcode command-line tools:

```bash
bash scripts/package-macos.sh
cargo test --no-default-features
```

The script writes `target/release/DivineVoice.app`. Pass `--debug` to build a
development bundle at `target/debug/DivineVoice.app`.

## License and credits

DivineVoice is licensed under [GPL-2.0-or-later](LICENSE). The original project
was created by [Magnus Leatti (layer07)](https://github.com/layer07).

Models belong to their makers. The speech engine uses
[parakeet-rs](https://github.com/altunenes/parakeet-rs); ONNX exports are
provided by istupakov, altunenes, bobNight, and onnx-community. Benchmark clips
are credited in [bench/README.md](bench/README.md). Themes are from the
ElectricWizard set. The included Geist font is licensed under the
[OFL](assets/fonts/OFL.txt).
