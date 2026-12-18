# Latency measurement (Milestone 1)

Every Fast clip logs three wall-clock phases. The CLI also prints them after a successful `easyclipper clip`.

| Symbol | Definition | M1 target (plan) |
|---|---|---|
| **T_poll** | `SaveReplayBuffer` → source replay file size stable on disk | p50 &lt; 1.5 s, p95 &lt; 3 s |
| **T_trim** | Source ready → trimmed output file closed (stream-copy) | p50 &lt; 500 ms, p95 &lt; 1.5 s (≤60 s keep from ≤10 min 1080p60 on SSD) |
| **T_total** | Save request → trim done (+ best-effort delete of full replay) | informational; hotkey→toast target lands in M2 |

## How to bench

1. Start OBS with **Replay Buffer** enabled (WebSocket on `127.0.0.1:4455`).
2. Let the buffer fill past the preset length you care about (30 s / 60 s).
3. Run with logging:

```bash
RUST_LOG=info easyclipper clip --seconds 30 --output-dir ./Clips
```

4. Record the printed line:

```text
timings: T_poll=…ms  T_trim=…ms  T_total=…ms
```

5. Repeat ≥10 times per preset; note machine (CPU/GPU/disk) and OBS encoder / replay max time.

## Wait strategy (vs legacy)

Legacy Easy Clip polled `GetLastReplayBufferReplay` up to **20 × 500 ms** and only checked `existsSync` — no size stability, no filesystem watcher.

Easyclipper M1:

1. Subscribes to OBS **`ReplayBufferSaved`** (OUTPUTS events) and races that against a **100 ms** `GetLastReplayBufferReplay` poll.
2. Once a path is known, waits until file size is unchanged for **~150 ms**, waking on `notify` directory events when available.

## Fast trim notes

- Uses `ffmpeg -ss START -i IN -t DUR -c copy -avoid_negative_ts make_zero`.
- Cuts are **keyframe-aligned** (OBS GOP often ~2 s). Measured output duration may differ from `--seconds` by roughly one GOP — acceptable for preset/hotkey clips.
- Full OBS replay dump is deleted after a successful trim unless `--keep-replay` is set.

## Related

- Fast vs Accurate overview: [performance.md](performance.md)
- Accurate cutter / GIF / HW encode: [overlay-cutter.md](overlay-cutter.md)

Thumbnail generation is async after import / Accurate save and is **not** included in T_trim.
