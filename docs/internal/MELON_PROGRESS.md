# Melon Discord — progress

**Updated:** 2026-12-06
## Windows x64 — 2026-12-06

Status values are deliberately strict: `Verified` means the real app was exercised.

| Area | Status | Evidence |
|---|---|---|
| Windows release build | Verified | Rust 1.100.1 `x86_64-pc-windows-gnu`, CMake, NASM, WinLibs; release EXE produced |
| Window launch | Verified | Process stays alive, title `Melon Discord`, native window created |
| WebView2 login | Partial | Runtime present and the temporary Discord login window opens; a full live sign-in was not completed in this session |
| Liquid Glass | Implemented | Toggle in Appearance > Window Effects; DWM acrylic backdrop, translucent surfaces, animated aurora, Reduce Motion respected |
| FakeNitro | Implemented | Picker/suggestion bypass, borrowed artwork links, typed markup rewrite, sticker fallback, upsell hidden; focused tests pass |
| Plugins page | Implemented | Extensions merged into Plugins; built-in switches and installable packages in one page; catalogue refresh still wired |
| Animation pass | Implemented | Emoji/sticker hover springs, press response, popup motion, PartyMode confetti; UI suite green |
| UI suite | Verified | 643 passed, 0 failed, 4 ignored |
| Windows installer | Implemented | Per-user NSIS installer, Start Menu shortcut and AUMID, WebView2Loader + MinGW runtime DLLs in payload |
| Runtime DLLs | Verified | WebView2Loader, libstdc++-6, libgcc_s_seh-1 and libwinpthread-1 shipped beside the EXE |

The sections below are the earlier macOS checkpoint, kept for history.

## Earlier macOS checkpoint — 2026-12-04

| Area | Status | Evidence |
|---|---|---|
| Upstream import | Verified | git baseline `d7e2ce9`; source builds |
| Debug build | Verified | `target/debug/serein` links and launches |
| Demo mode | Verified | `--demo` window rendered; GPU adapter Apple M1 (Metal) |
| Melon identity | Applied | bundle `shop.melondev.melondiscord`, display name `Melon Discord`, data dir `melon-discord*`, Keychain service, single-instance id |
| Melon bundle | Verified | `dist/Melon Discord.app`, signed with `ddkfi`, `LSDisplayName=Melon Discord`, 1120×760 window |
| App icon / tray mark | Applied | `MelonDiscord.icns`; `melon-tray.png` menu-bar template; colour mark in sign-in/loading |
| Web login page | Verified | WKWebView loaded `https://discord.com/login`; Discord page rendered |
| Web login handoff | Verified | `token received` logged; temp account reached the app |
| Login across restart | Implemented, live restart pending | build uses `local-file-login` (private 0600 file, no Keychain); unit test `opted_in_private_file_login_never_touches_the_keychain` passes; one live login still needed |
| Window sizing | Verified | AppKit 1120×760; saved collapsed sizes replaced; regression test `a_collapsed_saved_size_restores_the_default_instead_of_replaying_it` passes |
| Native email/password | Existing, unverified live | native form, MFA and captcha paths exist |
| QR sign-in | Blocked (Discord) | ticket exchange `400` captcha then `404` code `20042`; external clients report the same |
| Multiple accounts | Existing (serial) | account roster and switching exist; one active gateway at a time |
| Theme engine | Existing | 18-token palette, presets, theme packages, style metrics |
| Extension runtime | Existing | sandboxed Wasm, capabilities, catalog, permissions |
| Vencord/Equicord inventory | Verified (static) | 377 entries; 33 existing equivalents, 14 partial, 3 implemented |
| CharacterCounter | Implemented | composer count with threshold colours; UI suite passes |
| ReplyTimestamp | Implemented | `[HH:MM]` / date on reply previews; focused UI test passes |
| Platform indicators | Implemented | phone/monitor/globe badge with priority and geometry tests; 24 profile tests pass |
| Voice/video | Existing, unverified live | code paths and docs present; call timer exists |
| Spotify | Presence only | playback controls need a verified token scope |
| Notifications | Existing, branded | native notification path title now Melon Discord |
| Build script | Verified (sandbox) | `scripts/build-melon.sh` builds, assembles, signs, verifies |
| Packaging | Partial | local `.app` works; DMG/ZIP/notarization not produced |
| Built-in plugin controls | Implemented | Settings → Customization → Plugins lists 28 switches |
| Server tools | Implemented | Server info and effective permission dialogs render in demo |
| Chat plugin features | Implemented, live verification pending | Usernames, member totals and bounded session edit history |
| Performance and recovery | Implemented | Demo performance overlay rendered. Safe mode skips themes and extensions for one run |
| UI suite | Verified | Post-restyle run passed 638 tests, 4 ignored |

## Working tree

Uncommitted agent work is being integrated. Committed checkpoints:

- `d7e2ce9` upstream import
- `d409ac1` auth handoff + QR fingerprint
- `3c26f28` project documentation
- `da7949a` Melon identity/branding + native parity batch 1
- `423b808` local build script
- `fddff4b` completed branding sweep + tray mark
- `dab2f12` Vencord equivalence audit

## Next

1. Verify login persistence, safe-mode restart, member totals and edit history in an owner-controlled live session.
2. Finish release packaging and notarization.
