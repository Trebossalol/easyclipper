# easyclipper

Pure-Rust rewrite of [Easy Clip](https://github.com/Trebossalol/easy-clip): save OBS Replay Buffer clips fast via **stream-copy** trim (not full x264 re-encode).

**Milestone 1 (this branch):** headless CLI + OBS WebSocket v5 + Fast trim. No UI yet (iced lands in M2).

## Workspace

```
crates/
  easyclipper-core/     # OBS client, wait-for-file, save-and-trim pipeline
  easyclipper-ffmpeg/   # ffprobe + ffmpeg stream-copy trim
  easyclipper-cli/      # `easyclipper` binary
docs/
  latency.md            # T_poll / T_trim measurement notes
```

## Requirements

- Rust 1.89+ (edition 2021 workspace; matches `obws`)
- `ffmpeg` and `ffprobe` on `PATH` (or pass `--ffmpeg` / `--ffprobe`)
- OBS Studio with WebSocket enabled (default `127.0.0.1:4455`) and **Replay Buffer** active

## Build

```bash
cargo build -p easyclipper-cli --release
```

## Clip (Fast path)

```bash
# Keep the last 30 seconds of the replay buffer
easyclipper clip --seconds 30

# Custom OBS endpoint / output folder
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

Unit/integration tests cover ffmpeg stream-copy and file-stability waiting **without** a live OBS instance:

```bash
cargo test --workspace
```

## Scope (intentional non-goals for M1)

- iced tray / hotkeys / library UI (M2+)
- Accurate re-encode cutter / GIF / downscale (M4)
- AppData config migration, installer (M5)
- Logitech / G HUB / Action Ring — out of product scope
