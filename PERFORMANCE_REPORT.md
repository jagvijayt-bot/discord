# Performance report

**Date:** 2026-12-04
**Build:** debug (`--features demo`), not release. These are provisional numbers.

## Baseline

| Metric | Value | Method |
|---|---:|---|
| Idle RSS | 45.2 MiB | `ps -o rss` on the running app with the hosted login webview open |
| Idle CPU | 0.0% | `ps -o %cpu` after several minutes idle |
| Startup time | not measured | no instrumentation yet |
| Frame time / FPS | not measured | no capture permission; metrics exist behind `FrameMetrics` |

The debug binary is unoptimized and includes line tables; a release build will differ.

## Goals from the specification

| Goal | Target | Status |
|---|---:|---|
| Idle RAM | 150–250 MB or lower | not measured on the main UI; 45 MiB observed on the login screen |
| Idle CPU | ~1% or lower | 0.0% observed idle; needs a longer sample |
| Rendering | display refresh, up to 120 FPS | not measured |
| Startup | under 2 s to a responsive cached interface | not measured |
| Background work | minimal | not profiled |

## Existing performance machinery

- `FrameMetrics` in `apps/desktop/src/main.rs` samples frame callback time with a bounded report.
- `SEREIN_MEMORY_DIAGNOSTICS=1` emits a memory report every 30 seconds.
- Message timeline is virtualized; image/media caches are bounded.
- Frames are requested event-driven; an idle window requests no continuous repaint.

## Next measurements

1. Release build (`cargo build --release --locked`) on the M1.
2. Idle RSS/CPU over 10 minutes on the signed-in main UI.
3. Startup to first responsive frame, measured with a timestamp at process start and first
   `FrameMetrics` sample.
4. 60 FPS scroll through a long synthetic channel with the timeline virtualizer.
5. Voice call + screen share memory/CPU, compared with the upstream numbers in the README.

No optimization is claimed until these are measured.
