# Packaging (Milestone 5) — Windows-only v1

## Layout

Shipped tree (portable zip **or** Inno Setup install dir):

```
easyclipper-ui.exe
easyclipper.exe          # CLI
ffmpeg/
  ffmpeg.exe
  ffprobe.exe
README.md
```

At runtime `FfmpegTools::discover()` prefers:

1. `EASYCLIPPER_FFMPEG` / `EASYCLIPPER_FFPROBE`
2. `{exe_dir}/ffmpeg/ffmpeg.exe` (+ `ffprobe.exe`)
3. PATH (`ffmpeg.exe` / `ffprobe.exe`)

## Bundle ffmpeg

From Linux CI or a Windows host:

```bash
./scripts/fetch-ffmpeg-windows.sh
# or
pwsh ./scripts/fetch-ffmpeg-windows.ps1
```

Writes `vendor/ffmpeg/{ffmpeg,ffprobe}.exe` (gitignored). Source: gyan.dev essentials build.

## Portable zip (Windows host)

```powershell
pwsh ./scripts/package-windows-portable.ps1
```

Produces `dist/easyclipper-<ver>-windows-x64-portable.zip`.

## NSIS-style installer (Inno Setup)

Inno Setup is used instead of classic NSIS (same user experience: setup EXE + Start Menu + optional Run-key autostart).

On a Windows machine with [Inno Setup 6](https://jrsoftware.org/isinfo.php):

```powershell
cargo build -p easyclipper-cli -p easyclipper-ui --release
pwsh ./scripts/fetch-ffmpeg-windows.ps1
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DMyAppVersion=0.1.0 packaging\windows\easyclipper.iss
```

Output: `dist/easyclipper-<ver>-windows-x64-setup.exe`.

### Linux CI note

Cross-compiling the iced UI + tray for `x86_64-pc-windows-gnu` from Linux is brittle (GUI deps). **Preferred:** GitHub Actions `windows-latest` workflow (`.github/workflows/release.yml`) builds portable zip + Inno installer and uploads artifacts / GitHub Release on `v*` tags.

## Autostart

- Settings → Autostart toggles `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `Easyclipper`.
- Inno installer task can also create that value at install time.
- Non-Windows builds log a warning and no-op.

## Updates

Settings / boot: optional check against `https://api.github.com/repos/Trebossalol/easyclipper/releases/latest`. Compares tags to `CARGO_PKG_VERSION`; shows a toast if newer. **No auto-download** in v1 (open the Release page manually).

## EasyClip → EasyClipper migration

On first launch, if `%APPDATA%\EasyClipper\config.json` is missing and `%APPDATA%\EasyClip\` exists, the app copies `config.json`, `clips.json`, `tags.json`, and `thumbnails/` into EasyClipper. Existing EasyClipper data is never overwritten.

## Out of scope

Logitech / G HUB / Action Ring — not part of packaging or docs.
