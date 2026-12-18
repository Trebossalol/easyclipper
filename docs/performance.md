# Fast vs Accurate performance

Easyclipper uses **two** media strategies. Preset / hotkey / CLI clips stay on Fast; the cutter / GIF / downscale use Accurate.

## Fast (stream-copy)

| | |
|---|---|
| When | Presets, OS hotkeys, CLI `easyclipper clip`, quick-action overlay |
| Method | `ffmpeg -ss … -i … -t … -c copy -avoid_negative_ts make_zero` |
| Quality | Keyframe-aligned (± OBS GOP, often ~2 s) |
| Goal | Trim feels instant after the OBS file is stable |

Targets (from plan / `docs/latency.md`):

- **T_poll** p50 &lt; 1.5 s, p95 &lt; 3 s  
- **T_trim** p50 &lt; 500 ms, p95 &lt; 1.5 s (≤60 s keep, 1080p60 SSD)  
- Hotkey → toast **T_feedback** p50 &lt; 2 s (thumbnail may lag)

## Accurate (re-encode)

| | |
|---|---|
| When | Cutter keep-ranges, overwrite/new file, downscale, GIF |
| Method | Re-encode H.264 + AAC; GIF via palette |
| Encoder | Prefer `h264_nvenc` → `h264_amf` → `h264_qsv`; else `libx264 -preset veryfast` |
| Quality | Frame-accurate ranges (min 0.2 s); GIF keep ≤ 12 s |
| Speedups | Single probe per job, HW encode when present, async thumbnails after save |

Aim: ≥2× faster wall time than legacy Electron `libx264 -preset medium` for a typical 30 s cut on a reference machine with HW encode available.

## How to measure

```bash
RUST_LOG=info easyclipper clip --seconds 30
# prints T_poll / T_trim / T_total
```

Cutter timings appear in UI status after save (`encoder` name + duration). Document CPU/GPU/disk and OBS replay settings with any published numbers.

## What not to do

Do not switch preset hotkeys to Accurate for “exact length” by default — that recreates the legacy “eternity” path. Offer Accurate only in the cutter.
