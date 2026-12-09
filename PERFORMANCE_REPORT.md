# Performance report

**Date:** 2026-12-06
**Build:** Windows 11 x64, Rust `1.100.1` `x86_64-pc-windows-gnu`, workspace release profile.

This pass measured the release profile, audited idle repaints, and removed per-frame work from
the message/markdown, embed, avatar and attachment paths. The 2026-12-04 debug baseline is kept
at the end for history.

## Release binary

The shipped executable was already built with whole-program optimisation, so there is no
compatible flag left that makes the shipped EXE meaningfully smaller.

| Item | Value |
|---|---:|
| Shipped `dist-win/Melon Discord.exe` | 100,340,224 bytes |
| `.text` (code) | 48,564,224 bytes |
| `.rdata` (read-only data) | 48,602,624 bytes |
| `.pdata` + `.xdata` (unwind) | 2,944,528 bytes |
| Debug sections (`.debug_*`) | none |
| Symbol table (`.symtab`) | none |

Profile audit:

| Setting | Before | After | Reason |
|---|---|---|---|
| `lto` | `"fat"` | `"fat"` | Smallest code and fastest runtime; release builds only. |
| `codegen-units` | `1` | `1` | Whole-program optimisation; the build cost is accepted for releases. |
| `strip` | `"symbols"` | `"symbols"` | Removes the symbol table from the shipped binary. |
| `debug` | `"line-tables-only"` | `false` | The shipped PE has no `.debug_*` sections, so line tables were never in the EXE. The old value only made local release compiles emit DWARF that linking then discarded. |
| `panic` | unwind | unwind | `apps/desktop/src/voice.rs` and `crates/discord-voice/src/camera.rs` call `std::panic::catch_unwind` around OS camera drivers. `panic = "abort"` would abort the process instead of reporting "Camera device discovery failed" / "Camera worker failed". |

**Measured size delta of this pass: 0 bytes.** The reason is visible in the PE section table:
the EXE is already stripped of debug information, and `.text` + `.rdata` account for 97% of its
size. A smaller EXE would require `panic = "abort"` (breaks camera panic recovery) or
`opt-level = "s"`/`"z"` (slower runtime). Both were rejected.

## Idle CPU and repaint audit

egui/eframe only runs a frame when something requests one. The audit found no unconditional
`request_repaint()` in the idle path, and no code change was needed in
`apps/desktop/src/main.rs`. Every timer is gated on live state:

| Wake source | Interval | Gate |
|---|---|---|
| Voice heartbeat (`main.rs`) | 1 s | only while a call is active; input, media and devices wake themselves |
| Steady refresh (`main.rs`) | half a refresh | only when the user opts in, window focused, not minimised/occluded |
| Login window (`main.rs`) | 1 s | only while the hosted login view exists |
| Interactions / verification (`main.rs`) | 250 ms / 1 s | only while that operation is busy |
| Typing indicator (`typing.rs`) | 80 ms | only while someone is typing and animation is on |
| Animated avatars/GIFs (`avatars.rs`) | 16 ms, paint-only | only while an animation exists, the window is focused and GIF animation is enabled |
| Relative timestamps (`markdown.rs`) | 20 s | only when a visible message contains a `t` timestamp |
| Code-block "Copied" state (`markdown.rs`) | 200 ms | only for 1.5 s after a copy |
| Skeleton rows (`skeleton.rs`) | 33 ms | only while a loading skeleton is visible |
| Performance overlay (`performance.rs`) | 500 ms | only while the overlay is enabled |
| Confetti (`party.rs`) | 16 ms | returns immediately when no burst is alive |

The earlier 0.0% idle observation is consistent with this: an idle signed-out window has no
timer armed. A signed-in idle window can still wake for the 20 s relative-timestamp refresh and
for server-driven events, which is intended.

## Hot-path changes

### BiDi pre-check (`crates/ui/src/markdown.rs`)

`bidi_spans` used to build a `unicode_bidi::BidiInfo` for every non-ASCII run on every frame,
even though emoji and accented Latin text never reorder. It now scans for a reordering character
first, with cheap Unicode-block rejection for the scripts that dominate chat (Latin-1, CJK,
Hangul, kana, emoji/symbols) before calling `bidi_class`. The same helper now serves the
per-paragraph RTL check in `show_run`.

| Case | Before | After | Change |
|---|---:|---:|---:|
| 189-byte emoji + accented Latin run, no RTL | 14,606 ns/op | 1,051 ns/op | **13.9× faster (−92.8%)** |
| 216-byte plain ASCII run (existing fast path) | 38.6 ns/op | 38.7 ns/op | unchanged, as expected |

Method: release-mode Rust harness, 100,000–200,000 iterations of the exact old and new functions
after 1,000 warm-up calls, same input strings, median-free single run on the shared build host
(other agents were building at the same time; the relative numbers are the meaningful part).

### Per-frame allocations removed

| Path | Before | After |
|---|---|---|
| `markdown::show_emoji` | copied every message body into a `String` on every frame | copies only when emoji artwork actually replaced glyphs |
| `markdown::show_emoji` | ran grapheme segmentation + two emoji syntax probes per character for plain ASCII | appends plain ASCII runs directly |
| `attachments::file_kind` | lowercased the file extension and MIME type per call (file card, every frame) | allocation-free case-insensitive tests |
| `attachments::show_subset` | lowercased the filename of every image attachment every frame | allocation-free `.gif`/`.webp` suffix tests |
| `embeds::gif_for_media` | lowercased up to four media URLs per visible GIF/WebP embed every frame | allocation-free case-insensitive suffix test |
| `avatars::show_gif_embed` | lowercased the play/preview URL every frame | allocation-free case-insensitive suffix test |

The suffix helper itself was measured on `"Holiday-Clip.GIF"`:

| Case | Before | After | Change |
|---|---:|---:|---:|
| Case-insensitive `.gif` suffix test | 197.9 ns/op | 11.3 ns/op | **17.5× faster (−94.3%)** |

Method: same harness, 2,000,000 iterations per variant. The old variant allocates a lowercase
copy each call; the new one compares four bytes in place.

### Bounds audit (no change needed)

| Cache | Bound |
|---|---|
| `markdown::FormatCache` | 512 entries and 1 MiB of source + parsed spans, evicting the oldest clock |
| Inline media stills | 96 MiB |
| Inline animation frames | 128 MiB, 240 frames per clip |
| Attachment viewer | 128 MiB |
| Avatar animations | 128 MiB |
| Emoji artwork | 16 MiB (separate pool, not evictable by media) |
| Avatar textures | 64 MiB |
| Decoded source images | 48 MiB |
| Fitted/thumbnail textures | 16 MiB |
| Timeline layout cache | heights keyed by message layout fingerprint; only visible/active rows are measured; re-inspected only when the state revision or folds change |
| Galley cache | owned by egui, keyed by `LayoutJob`, bounded per context |

## Verification

Verification is recorded in the final task report (tests and Clippy were run from `S:\` with
`CARGO_TARGET_DIR=C:\mt\d3`). Release build size was verified by parsing the PE section table of
`dist-win/Melon Discord.exe`; the same profile is what the release workflow uses.

## Earlier baseline (2026-12-04, debug build)

| Metric | Value | Method |
|---|---:|---|
| Idle RSS | 45.2 MiB | `ps -o rss` on the running app with the hosted login webview open |
| Idle CPU | 0.0% | `ps -o %cpu` after several minutes idle |
| Startup time | not measured | no instrumentation yet |
| Frame time / FPS | not measured | no capture permission; metrics exist behind `FrameMetrics` |

The debug binary is unoptimized and includes line tables; a release build will differ.

## 1.4.0 memory pass (2026-12-09, macOS demo build)

This pass audited every UI cache that grows with use, put the pixel caches under one shared
`MemoryBudget`, added a low-memory mode, and made the performance overlay report the three cache
categories. **Every number below is demo mode with synthetic fixtures, not a live account.**

Measurement host: macOS 26 arm64, Apple M5, Rust 1.100.1, `--features demo`. The debug binary was
run as `<target>/debug/serein --demo`; RSS was sampled every 5 s with
`ps -o rss= -p <pid>`. The release build is reported separately when available.

| Demo run | 5 s | 30 s | 60 s |
|---|---:|---:|---:|
| Before this pass (HEAD `fbb7567`) | 221 MB | 221 MB | 220 MB |
| After this pass | 194 MB | 194 MB | 139 MB |

Across repeated runs the debug demo process stayed between 194 and 232 MB in both builds; the
spread is allocator/font-atlas/startup noise. The demo fixtures only use about 1.4 MiB of media
stills (`Pixel cache budget: textures 1.4/128.0 MiB, animations 0.0/64.0 MiB` in the memory
diagnostics), so this idle workload never approaches the new ceilings and cannot show the heavy-use
gain. The caps and eviction tests below are what bound heavy use.

The release build (`cargo build --release -p serein --features demo`, 92 MB binary) was measured
after this pass on the same fixture: 147 MB at 10–50 s, settling to 124 MB at 55–60 s. No release
baseline was captured before the pass, so it is a floor rather than a delta.

### Audit: every cache that grows with use

`Bound before` / `Bound after` are bytes plus item count where the cache has one. Low-memory mode
halves every byte and item ceiling.

| Cache | Location | Bound before | Bound after |
|---|---|---|---|
| Avatar/artwork textures | `crates/ui/src/avatars.rs` | 64 MiB, 512 items | 48 MiB, 512 items (24 MiB, 256 low) |
| Emoji textures | `crates/ui/src/avatars.rs` | 16 MiB, 1024 items | 8 MiB, 1024 items (4 MiB, 512 low) |
| Fitted/thumbnail textures | `crates/ui/src/avatars.rs` | 16 MiB | 8 MiB (4 MiB low) |
| Decoded source images | `crates/ui/src/avatars.rs` | 48 MiB | 16 MiB (8 MiB low) |
| Avatar/artwork animation frames | `crates/ui/src/avatars.rs` | 128 MiB, 128 clips | 16 MiB, 128 clips (8 MiB, 64 low) |
| Inline stills | `crates/ui/src/avatars/media.rs` | 96 MiB, 384 items | 24 MiB, 384 items (12 MiB, 192 low) |
| Inline animation frames | `crates/ui/src/avatars/media.rs` | 128 MiB, 96 clips; 40 MiB per clip | 24 MiB, 96 clips; 24 MiB per clip (12 MiB low) |
| Viewer stills | `crates/ui/src/avatars/media.rs` | 128 MiB, no item cap | 24 MiB, 16 items (12 MiB, 8 low) |
| Viewer animation frames | `crates/ui/src/avatars/media.rs` | same 128 MiB pool; 96 MiB per clip | 24 MiB, 16 clips; 24 MiB per clip (12 MiB low) |
| Markdown format cache | `crates/ui/src/markdown.rs` | 1 MiB, 512 entries | unchanged |
| RTL layout cache | `crates/ui/src/rtl.rs` | 8 MiB, 32 layouts, 4 MiB per layout | unchanged |
| Video poster textures | `crates/ui/src/video.rs` | 8 MiB, item ceiling | unchanged |
| Emoji artwork asset/atlas | `crates/ui/src/emoji.rs` | 16 MiB asset, 8 MiB atlas | unchanged |
| egui glyph atlas | egui-owned | no explicit byte bound; grows to cover loaded glyphs (1–4 MiB observed) | unchanged |
| Active message timeline | `crates/session-cache/src/lib.rs` | 500 rows, 4 MiB, 8 revisions/message, 4 KiB revision, 256 KiB revisions | unchanged |
| Dormant channel timelines | `crates/client-core/src/resident.rs` | 8 channels, 1475 rows, 16 MiB | 8 channels, 1475 rows, 16 MiB (4 channels, 737 rows, 8 MiB low) |
| Member list | `crates/model/src/lib.rs` | 200-slot contiguous window | unchanged |
| Member presence | `crates/client-core/src/lib.rs` | 128 KiB per update | unchanged |
| Audio jitter buffer | `crates/discord-voice/src/jitter.rs` | 8 packets, 1275 bytes each | unchanged |
| Video reorder buffer | `crates/discord-voice/src/video_reorder.rs` | 512 packets, 512 KiB, 4 KiB payload | unchanged |
| Video playout queue | `crates/discord-voice/src/video_playout.rs` | 64 frames, 8 MiB | unchanged |
| Video decoder queue | `crates/discord-voice/src/video_receive.rs` | 16 MiB semaphore, 2 MiB frame, 8 decoders | unchanged |
| HTTP response bodies | `crates/discord-api/src/lib.rs` | per-request byte limit | unchanged |

Worst-case steady state for the shared categories is now: 128 MiB textures + 64 MiB animations +
16 MiB messages = **208 MiB**, or 104 MiB in low-memory mode. Font files (57 MiB in this build)
and the glyph atlas sit outside that pool.

Key line anchors: `crates/ui/src/memory_budget.rs:17` (sub-allowances), `:47` (low-memory
halving), `crates/ui/src/avatars.rs:373` and `crates/ui/src/avatars/media.rs:602` (LRU trim),
`crates/session-cache/src/lib.rs:5` (timeline caps), `crates/client-core/src/resident.rs:13-21`
and `:68` (dormant channel scaling), `crates/discord-voice/src/jitter.rs:2`,
`video_reorder.rs:7-8` and `video_playout.rs:8-9` (voice buffers).

### What changed

- New `crates/ui/src/memory_budget.rs`: one allowance object owns the texture and animation
  ceilings and hands out sub-limits to the avatar, emoji, fitted, source, inline-still, inline-frame
  and viewer pools. Sub-limits sum exactly to the category totals (tested).
- `Avatars::trim_to_budget` and `MediaLibrary::trim_to_budget` evict the least-recently-used
  texture or animation first and run on insertion and when low-memory mode lowers a ceiling.
  Dropping an `Animation` also drops its `TextureHandle`, so the GPU allocation is freed.
- Low-memory mode is a persisted switch in Settings → General → Graphics. It halves every pixel
  ceiling, drops dormant message channels from 8 to 4 (16 → 8 MiB), and cuts the off-screen
  animation idle release from 5 s to 750 ms.
- The performance overlay now prints `CACHE`, `TEXTURES used/limit`, `ANIMATIONS used/limit` and
  dormant `MESSAGES` rows next to process `MEMORY`.

### What the owner should measure live

1. Enable PerformanceOverlay (Settings → Plugins) and watch its `MEMORY` line.
2. Open the busiest server, scroll for 5 minutes through image/GIF-heavy channels, open a few
   attachments in the viewer, then read `TEXTURES` and `ANIMATIONS`. Normal mode should stay at or
   below 128 / 64 MB.
3. Join a voice call and watch a screen share for 5 minutes. Video frames are bounded by the
   player/reorder queues above, not by the image budget; `ps -o rss= -p $(pgrep -x serein)`
   every 10 s is the process number that matters.
4. Turn on Low memory mode in Settings → General → Graphics and repeat steps 2–3. Expect
   `TEXTURES` ≤ 64 MB, `ANIMATIONS` ≤ 32 MB, fewer dormant channels, and GIFs outside the viewport
   falling back to stills within a second.
5. Compare against the hard ceiling: the whole process should stay under 500 MB. Report the peak
   `MEMORY` value and the peak `ps` RSS with the channel/call used.
