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
