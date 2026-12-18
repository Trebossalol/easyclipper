# Easyclipper

Save clips from the OBS Replay Buffer quickly on Windows. Easyclipper asks OBS to dump the buffer, then trims the last N seconds with a **fast stream-copy** (no full re-encode for normal presets).

The desktop UI is **German-first**. Windows is the supported platform for v1.

## Requirements

- [OBS Studio](https://obsproject.com/) with:
  - **Replay Buffer** enabled and running while you play
  - **WebSocket** server enabled (Tools → WebSocket Server Settings; default `127.0.0.1:4455`)
- **ffmpeg** / **ffprobe** — bundled next to the app in release packages, or available on your `PATH`

## Install

When a release is published, download from [Releases](https://github.com/Trebossalol/easyclipper/releases):

| Package | What you get |
|---|---|
| **Portable zip** | Unpack anywhere; run `easyclipper-ui.exe` |
| **Setup installer** | Start Menu shortcut; optional Windows autostart |

Both include `easyclipper-ui.exe` (tray app), `easyclipper.exe` (CLI), and a local `ffmpeg/` folder.

Until a release exists, build from source (see below).

## First run / OBS setup

1. Start OBS and turn on the **Replay Buffer**.
2. Confirm the WebSocket server is on (and note the password if you set one).
3. Launch **Easyclipper** (`easyclipper-ui.exe`).
4. On first launch it creates `%APPDATA%\EasyClipper\` and opens the status / settings UI.
5. In **Einstellungen**, set the OBS WebSocket URL/password if needed, and choose where clips are saved (default `C:\Clips`).

If you previously used [Easy Clip](https://github.com/Trebossalol/easy-clip), Easyclipper can copy `config.json`, library data, and thumbnails from `%APPDATA%\EasyClip\` once, when Easyclipper has no config yet.

## Fast vs Accurate

| Mode | When | Behavior |
|---|---|---|
| **Fast** | Presets, hotkeys, CLI, quick-action overlay | `ffmpeg` stream-copy (`-c copy`). Very quick; cuts are keyframe-aligned (often within about one OBS GOP, ~2 s). |
| **Accurate** | Library cutter, downscale, GIF | Re-encodes for frame-accurate ranges. Uses hardware encode when available (NVENC / AMF / QSV), otherwise `libx264 veryfast`. |

Use **Fast** for everyday “save the last 30 s / 60 s” clips. Use **Accurate** only when you need a precise cut in the cutter.

## Hotkeys (defaults)

| Action | Hotkey |
|---|---|
| Clip last **30 s** | `Ctrl+Shift+1` |
| Clip last **60 s** | `Ctrl+Shift+2` |
| Clip last **5 min** | `Ctrl+Shift+3` |
| Clip last **10 min** | `Ctrl+Shift+4` |
| Quick-action overlay | `Ctrl+Shift+Space` |

Change lengths and bindings in **Einstellungen** or in `config.json`. Clear a preset’s hotkey to unbind it.

Only one clip runs at a time. After each save (or failure) a short confirm toast appears.

## Tray app

The tray menu covers clip presets, **Bibliothek** (library), **Einstellungen** (settings), **Schnellaktion** (quick overlay), and quit.

In the library you can search, tag, rename, play, reveal in Explorer, delete, open the **Accurate** cutter, and export a short GIF (keep ≤ 12 s).

Optional: enable **Autostart** and **check for updates** (opens the GitHub Releases page when a newer tag exists; no auto-download).

## Config & data

Everything lives under:

```text
%APPDATA%\EasyClipper\
  config.json
  clips.json
  tags.json
  thumbnails\
```

Clip video files are written under your configured output directory (default `C:\Clips`, organized by year/month).

## CLI basics

Headless Fast clip (same OBS + ffmpeg requirements):

```bash
easyclipper clip --seconds 30
```

Useful options / env vars:

| Flag | Env | Notes |
|---|---|---|
| `--host` / `--port` | `EASYCLIPPER_OBS_HOST` / `EASYCLIPPER_OBS_PORT` | WebSocket endpoint (default `127.0.0.1:4455`) |
| `--password` | `EASYCLIPPER_OBS_PASSWORD` | If OBS auth is enabled |
| `--output-dir` | `EASYCLIPPER_OUTPUT_DIR` | Default `C:\Clips` on Windows |
| `--ffmpeg` / `--ffprobe` | `EASYCLIPPER_FFMPEG` / `EASYCLIPPER_FFPROBE` | Override binary paths |
| `--keep-replay` | — | Keep the full OBS dump after trim |

On success the CLI prints the output path and timings (`T_poll` / `T_trim` / `T_total`).

## ffmpeg note

Release builds ship `ffmpeg/` beside the executables. At runtime Easyclipper looks for tools in this order:

1. `EASYCLIPPER_FFMPEG` / `EASYCLIPPER_FFPROBE`
2. `{exe_dir}/ffmpeg/ffmpeg.exe` (+ `ffprobe.exe`)
3. `ffmpeg` / `ffprobe` on `PATH`

If discovery fails, install ffmpeg or use a release package that bundles it.

## Build from source

Needs [Rust](https://www.rust-lang.org/) **1.92+** and ffmpeg/ffprobe on `PATH` (or bundle later via the packaging scripts).

```bash
cargo build -p easyclipper-cli --release
cargo build -p easyclipper-ui --release
cargo run -p easyclipper-ui --release
cargo test --workspace
```

Windows packaging helpers (portable zip, Inno Setup, CI on `v*` tags) live under `scripts/` and `packaging/windows/`.

## Issues

Bug reports and feature requests: [GitHub Issues](https://github.com/Trebossalol/easyclipper/issues).

Please include OBS version, whether Replay Buffer + WebSocket were running, Easyclipper version (or commit), and any toast / CLI error text.
