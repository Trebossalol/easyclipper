# Bibliothek & Einstellungen (Milestone 3)

German-first library UI on top of the M2 tray/hotkey shell.

## Features

- **Bibliothek:** list, search, tag filter, rename, play (OS default), reveal in folder, delete to trash, assign tags
- **Thumbnails:** JPEG via ffmpeg after import (async relative to toast feedback)
- **Tags:** create/delete in Einstellungen; stored in `tags.json`
- **Folder watcher:** imports new videos under `CLIP_OUTPUT_DIR` (skips raw `Replay …` dumps)
- **Einstellungen:** OBS (URL/password/scene/exe/RecRBTime hooks), Speicher, Presets/Hotkeys, Tags, Autostart placeholder
- **Persistence:** `%APPDATA%\EasyClipper\` → `config.json`, `clips.json`, `tags.json`, `thumbnails/`

## Run

```bash
cargo run -p easyclipper-ui --release
```

Tray: Bibliothek / Einstellungen / Clip-Presets / Beenden.

## Out of scope

Cutter / GIF / downscale: [overlay-cutter.md](overlay-cutter.md). Windows packaging / autostart / migration: [packaging.md](packaging.md).
