# easyclipper

Pure-Rust rewrite of [Easy Clip](https://github.com/Trebossalol/easy-clip): save OBS Replay Buffer clips fast via **stream-copy** trim (not full x264 re-encode).

**Milestones shipped in this tree**

- **M1** — headless CLI + OBS WebSocket v5 + Fast trim  
- **M2** — iced tray app, OS global hotkeys, `config.json`, confirm toast  
- **M3** — clip library, tags, thumbnails, settings, folder watcher  
- **M4** — quick-action overlay + Accurate cutter / GIF / HW encode  
- **M5** — Windows packaging (bundled ffmpeg, portable + Inno setup, autostart, updates, EasyClip migration)

**Windows-only v1.** Linux is best-effort for development (see [docs/tray-mvp.md](docs/tray-mvp.md)).

## Fast vs Accurate

| Mode | Used for | Method |
|---|---|---|
| **Fast** | Presets, hotkeys, CLI, quick overlay | `ffmpeg -c copy` (keyframe-aligned, ±GOP OK) |
| **Accurate** | Cutter, downscale, GIF | Re-encode; HW (NVENC/AMF/QSV) or `libx264 veryfast` |

Details: [docs/performance.md](docs/performance.md), [docs/latency.md](docs/latency.md).

## Workspace

```
crates/
  easyclipper-core/     # OBS, config, library, migration, autostart, updates
  easyclipper-ffmpeg/   # probe, Fast trim, Accurate encode, GIF
  easyclipper-cli/      # `easyclipper` CLI
apps/
  easyclipper-ui/       # iced tray daemon
packaging/windows/      # Inno Setup script
scripts/                # fetch ffmpeg + portable zip helpers
docs/
  packaging.md          # Windows install / CI notes (M5)
  performance.md        # Fast vs Accurate
  …
```

## Requirements

- Rust 1.92+ (edition 2021 workspace; needed by `tray-icon` / `muda`)
- `ffmpeg` / `ffprobe` on `PATH`, **or** bundled next to the EXE (`ffmpeg/ffmpeg.exe` — see packaging)
- OBS Studio with WebSocket (default `127.0.0.1:4455`) and **Replay Buffer** active

## Build

```bash
cargo build -p easyclipper-cli --release
cargo build -p easyclipper-ui --release
```

## Tray app

```bash
cargo run -p easyclipper-ui --release
```

- AppData: `%APPDATA%\EasyClipper\` (`config.json`, `clips.json`, `tags.json`, `thumbnails/`)
- Optional one-shot migration from `%APPDATA%\EasyClip\` when EasyClipper has no config yet
- Default hotkeys: `Ctrl+Shift+Digit1`…`Digit4`; overlay `Ctrl+Shift+Space`
- Autostart (Windows Run key) + optional GitHub Releases update check in Settings

Docs: [tray-mvp](docs/tray-mvp.md) · [library](docs/library-settings.md) · [overlay/cutter](docs/overlay-cutter.md) · [packaging](docs/packaging.md)

## CLI (Fast path)

```bash
easyclipper clip --seconds 30
```

Env: `EASYCLIPPER_OBS_HOST`, `EASYCLIPPER_OBS_PORT`, `EASYCLIPPER_OBS_PASSWORD`, `EASYCLIPPER_OUTPUT_DIR`, `EASYCLIPPER_FFMPEG`, `EASYCLIPPER_FFPROBE`.

Prints **T_poll / T_trim / T_total** on success.

## Windows packaging

1. Fetch ffmpeg into `vendor/ffmpeg/` (`scripts/fetch-ffmpeg-windows.ps1` or `.sh`).
2. Portable zip: `scripts/package-windows-portable.ps1` (Windows host).
3. Installer: Inno Setup `packaging/windows/easyclipper.iss`.
4. CI: `.github/workflows/release.yml` on `v*` tags (windows-latest → zip + setup EXE → GitHub Release).

Full notes: [docs/packaging.md](docs/packaging.md).

## Tests

```bash
cargo test --workspace
```

## Out of scope

- macOS / Linux product packaging (deferred)
- Logitech / G HUB / Action Ring — not part of this product
