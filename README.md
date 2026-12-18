# easyclipper

Pure-Rust rewrite of [Easy Clip](https://github.com/Trebossalol/easy-clip): save OBS Replay Buffer clips fast via **stream-copy** trim (not full x264 re-encode).

**Milestones shipped in this tree**

- **M1** — headless CLI + OBS WebSocket v5 + Fast trim  
- **M2** — iced tray app, OS global hotkeys, `config.json`, confirm toast  
- **M3** — clip library, tags, thumbnails, settings, folder watcher  
- **M4** — quick-action overlay + Accurate cutter / GIF / HW encode  

Windows is the product target; Linux is best-effort for development (see [docs/tray-mvp.md](docs/tray-mvp.md)).

## Workspace

```
crates/
  easyclipper-core/     # OBS client, config, clip lock, save-and-trim pipeline
  easyclipper-ffmpeg/   # ffprobe + ffmpeg stream-copy trim
  easyclipper-cli/      # `easyclipper` CLI binary
apps/
  easyclipper-ui/       # iced tray daemon (`easyclipper-ui`)
docs/
  latency.md            # T_poll / T_trim measurement notes
  tray-mvp.md           # tray / hotkeys / Linux limitations
  library-settings.md   # library + settings (M3)
  overlay-cutter.md     # overlay + Accurate cutter / GIF (M4)
```

## Requirements

- Rust 1.89+ (edition 2021 workspace; matches `obws`)
- `ffmpeg` and `ffprobe` on `PATH` (or pass `--ffmpeg` / `--ffprobe`)
- OBS Studio with WebSocket enabled (default `127.0.0.1:4455`) and **Replay Buffer** active

## Build

```bash
cargo build -p easyclipper-cli --release
cargo build -p easyclipper-ui --release
```

## Tray app (M2)

```bash
cargo run -p easyclipper-ui --release
```

- Writes `%APPDATA%\EasyClipper\config.json` on first run (Linux: `~/.config/EasyClipper/config.json`)
- Default hotkeys: `Ctrl+Shift+Digit1`…`Digit4` → 30 s / 60 s / 5 min / 10 min
- Tray menu: clip presets, status window, quit
- Confirm toast after each clip; single-flight lock rejects overlapping jobs

Details: [docs/tray-mvp.md](docs/tray-mvp.md). Library/settings: [docs/library-settings.md](docs/library-settings.md). Overlay/cutter: [docs/overlay-cutter.md](docs/overlay-cutter.md).

## CLI clip (M1 Fast path)

```bash
easyclipper clip --seconds 30

easyclipper clip --seconds 60 \
  --host 127.0.0.1 --port 4455 \
  --password 'your-obs-websocket-password' \
  --output-dir ~/Clips
```

Environment overrides: `EASYCLIPPER_OBS_HOST`, `EASYCLIPPER_OBS_PORT`, `EASYCLIPPER_OBS_PASSWORD`, `EASYCLIPPER_OUTPUT_DIR`, `EASYCLIPPER_FFMPEG`, `EASYCLIPPER_FFPROBE`.

Default output directory: `C:\Clips` on Windows, `$HOME/Clips` elsewhere. Clips are written under `YYYY/MM/`.

On success the CLI prints the output path and **T_poll / T_trim / T_total**. See [docs/latency.md](docs/latency.md).

If OBS is not running or WebSocket is unreachable, the CLI exits with a clear error (no panic).

## Tests

```bash
cargo test --workspace
```

Covers ffmpeg stream-copy, file-stability wait, config round-trip, and clip lock **without** a live OBS instance.

## Out of scope (later)

- Accurate re-encode cutter / GIF / downscale (M4)
- AppData migration from Electron EasyClip, installer (M5)
- Logitech / G HUB / Action Ring — out of product scope
