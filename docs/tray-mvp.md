# Tray MVP (Milestone 2)

Desktop shell for Fast clips: iced daemon + system tray + OS global hotkeys.

## Run

```bash
cargo run -p easyclipper-ui --release
```

On first launch the app writes `%APPDATA%\EasyClipper\config.json` (or `~/.config/EasyClipper/config.json` on Linux) with default presets and hotkeys, opens a status window, and (when available) a tray icon.

## Default hotkeys

| Preset | Hotkey string (`global-hotkey` syntax) |
|---|---|
| 30 s | `Ctrl+Shift+Digit1` |
| 60 s | `Ctrl+Shift+Digit2` |
| 5 min | `Ctrl+Shift+Digit3` |
| 10 min | `Ctrl+Shift+Digit4` |

Edit `CLIP_PRESETS` in `config.json` to change lengths or bindings. Set `"hotkey": null` to unbind.

## Confirm toast

After each clip (or failure) a small always-on-top window appears for ~3 s with German copy (`Clip gespeichert` / `Clip fehlgeschlagen`) and timing hints (`T_poll` / `T_trim`).

## Single-flight lock

Only one clip runs at a time. Extra hotkey/tray triggers while busy show an info toast (`Clip läuft bereits`).

## Platform notes

| Platform | Tray | Global hotkeys | Notes |
|---|---|---|---|
| **Windows** (target) | Native (`tray-icon`) | Supported | Primary product surface |
| **Linux** (dev) | StatusNotifier via `ksni` (no GTK) | X11 only (`global-hotkey`) | Wayland hotkeys unsupported; tray needs an SNI-capable panel. Closing the status window does **not** quit — use tray **Beenden** or kill the process. |
| **macOS** | Not validated in M2 | Needs main-thread event loop | Deferred with Windows-only v1 |

Headless CI can still `cargo test --workspace` / `cargo check -p easyclipper-ui` without a display; running the UI binary needs a graphical session.

## Config fields (legacy-compatible names)

See `AppConfig` in `easyclipper-core`: `OBS_URL`, `OBS_PASSWORD`, `CLIP_OUTPUT_DIR`, `CLIP_PRESETS`, etc. EasyClip → EasyClipper AppData migration and Windows autostart: [packaging.md](packaging.md).
