# Milestone 4 — Quick-action overlay + Accurate cutter

German-first UI. No Logitech / G HUB / Action Ring.

## Quick-action overlay

- Tray: **Schnellaktion**, or hotkey `QUICK_ACTION_HOTKEY` (default `Ctrl+Shift+Space`)
- Title (optional), tag toggles, length pick from presets
- Keyboard: `1`–`n` select preset, `Enter` clip (Fast stream-copy), `Esc` close
- After save: import + optional rename/tags; confirm toast

## Accurate cutter

Open from Bibliothek → **Zuschneiden** on a selected clip.

- Multi-range keep (start/end seconds, min 0.2 s)
- Overwrite existing file **or** write a new library file
- Downscale: Original / 1080p / 720p / 480p
- GIF export (total keep ≤ **12 s**)
- Encoder detection: `h264_nvenc` → `h264_amf` → `h264_qsv` → software `libx264` **veryfast**
- Single probe per job; thumbnail refresh runs **after** save (non-blocking)

Preset / hotkey / CLI clips stay on the **Fast** `-c copy` path.
