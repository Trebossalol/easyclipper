# Bibliothek & Einstellungen (Milestone 3)

German-first library UI on top of the M2 tray/hotkey shell. Layout targets Electron Easy Clip parity: dark teal theme, left sidebar, thumbnail grid, OBS status pill in the header.

## Features

- **Chrome:** left sidebar (Bibliothek / Schneiden / Einstellungen sections), header with live OBS status pill + clip presets
- **Bibliothek:** thumbnail grid, search, Alle/Unbenannt/24 Std. filters, tag chips, rename, play, reveal, delete, assign tags
- **Thumbnails:** JPEG via ffmpeg after import (placeholder while missing/loading)
- **Tags:** create/delete in Einstellungen; stored in `tags.json`
- **Folder watcher:** imports new videos under `CLIP_OUTPUT_DIR` (skips raw `Replay …` dumps)
- **Einstellungen:** OBS, Speicher, Tags, Presets/Hotkeys, Autostart, Über
- **Windows release:** `windows_subsystem = "windows"` — no console window; logs go to `%APPDATA%\EasyClipper\logs\`
- **Persistence:** `%APPDATA%\EasyClipper\` → `config.json`, `clips.json`, `tags.json`, `thumbnails/`

## Run

```bash
cargo run -p easyclipper-ui --release
```

Tray: Bibliothek / Einstellungen / Clip-Presets / Beenden.

## Out of scope

Cutter / GIF / downscale: [overlay-cutter.md](overlay-cutter.md). Windows packaging / autostart / migration: [packaging.md](packaging.md).
