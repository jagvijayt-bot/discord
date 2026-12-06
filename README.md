<p align="center">
  <img src="docs/melon/branding/melon-icon-rounded-1024.png" alt="Melon Discord" width="128" />
</p>

<h1 align="center">Melon Discord</h1>

<p align="center">
  <strong>A native Discord desktop client in Rust, with Liquid Glass, FakeNitro, and a Vencord-style plugin stack.</strong>
</p>

<p align="center">
  <a href="https://github.com/jagvijayt-bot/discord"><img src="https://img.shields.io/badge/GitHub-jagvijayt--bot%2Fdiscord-181717?logo=github" alt="GitHub" /></a>
  <img src="https://img.shields.io/badge/Rust-1.100.1-f74c00?logo=rust" alt="Rust 1.100.1" />
  <img src="https://img.shields.io/badge/Windows-x64-0078d4?logo=windows" alt="Windows x64" />
  <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="MIT OR Apache-2.0" />
</p>

---

## What this is

**Melon Discord** is a personal fork of [Serein](https://github.com/ViceVerse-cz/Serein), a native
Discord client written in Rust with egui and wgpu. It talks to Discord's gateway and REST APIs
directly, keeps voice and video local, and renders the whole interface with native GPU drawing
instead of a web wrapper.

This fork is maintained by **MelonDev** at
[github.com/jagvijayt-bot/discord](https://github.com/jagvijayt-bot/discord).

It is not affiliated with, endorsed by, or supported by Discord Inc., Serein, Vencord, or
Equicord. Discord's Terms of Service still apply to the account you sign in with.

## What's different in this fork

### Liquid Glass

A macOS-style glass appearance built for Windows:

- Desktop blur through DWM acrylic / Mica
- Translucent glass panels, cards, menus, and composer
- A slow, animated aurora behind the interface
- Glass specular edges and deeper corner radii
- One switch in **Settings > Appearance > Window Effects**
- Persists across launches
- Respects **Reduce Motion** and theme overrides

It is togglable. Turn it off and the normal custom transparency controls come back exactly as
they were.

### FakeNitro

Use custom emoji and stickers from servers you are not boosted on:

- Any valid server emoji stays selectable in the picker
- `:name:` suggestions include borrowed emoji
- Nitro-only picker locks and upsells are bypassed
- Borrowed artwork is sent as a public Discord CDN image or named link
- Typed `<:name:id>` and `<a:name:id>` markup is rewritten automatically
- Sticker fallback sends the artwork instead of failing the send
- Animated and external emoji keep working in chat
- Native sticker, emoji, upload, and stream-quality paths are kept intact

### One Plugins page

The old **Extensions** page is merged into **Plugins**. One place for:

- Built-in Vencord-style switches
- Installable plugin packages from the catalog
- Package import from this computer
- Plugin search, refresh, grouping, and consent flow

Built-ins include FakeNitro, AlwaysAnimate, NoReplyMention, RevealAllSpoilers, NoNitroUpsell,
PartyMode, MessageLogger, SilentTyping, ShowMeYourName, MemberCount, ServerInfo,
PermissionsViewer, RoleColorEverywhere, TypingTweaks, ShowHiddenChannels,
BetterFolders, BetterGifPicker, BetterUploadButton, ClearURLs, CopyEmojiMarkdown,
ForumListView, ForumRecentActivity, MessageClickActions, NoBlockedMessages,
NoPendingCount, NoProfileThemes, NoTypingAnimation, OnePingPerDM, BiggerStreamPreview,
AnonymiseFileNames, ReverseImageSearch, and the original built-in feature set.

### Animation pass

- Emoji and sticker tiles spring up under the pointer and squeeze on press
- Popups, menus, dialogs, toasts, and pages keep the existing motion system
- Message arrivals, typing dots, switches, selections, and scrolling are animated
- Optional PartyMode confetti on send
- Everything snaps cleanly when Reduce Motion is on

### Windows build

- Native x64 executable
- Per-user NSIS installer, no administrator prompt
- Ships `WebView2Loader.dll` and the required MinGW runtime DLLs
- Start Menu shortcut with the Melon Discord AppUserModelID for notifications
- Installs to `%LOCALAPPDATA%\Programs\Melon Discord`
- User data lives in `%LOCALAPPDATA%\melon-discord`

## Install

Download and run:

```text
melon-discord-0.1.0-setup.exe
```

The installer is per-user and does not require elevation. WebView2 Runtime is required for the
temporary Discord login window; Windows 11 already includes it, and Windows 10 can install it
from Microsoft.

To uninstall, use **Windows Settings > Installed Apps > Melon Discord**, or run the uninstaller
in the install folder.

## Build from source

### Requirements

- Rust `1.100.1` (pinned by `rust-toolchain.toml`)
- CMake
- NASM
- Git
- A C/C++ toolchain:
  - Visual Studio C++ Build Tools (MSVC), or
  - WinLibs MinGW-w64 for the `x86_64-pc-windows-gnu` toolchain
- WebView2 Runtime at runtime

### Windows x64 with MinGW/GNU

```powershell
rustup toolchain install 1.100.1-x86_64-pc-windows-gnu
$env:RUSTUP_TOOLCHAIN = "1.100.1-x86_64-pc-windows-gnu"

# Put CMake, NASM, Git, and the MinGW bin folder on PATH first.
# Build from a path without spaces: BoringSSL's NASM rules do not quote spaces.
cargo build --release --locked --no-default-features
```

Cargo emits `target/release/serein.exe`. Rename it to `Melon Discord.exe` in the package so
Task Manager and the installer show the app name. Copy these files next to it:

```text
packaging/windows/WebView2Loader.dll
packaging/windows/libstdc++-6.dll
packaging/windows/libgcc_s_seh-1.dll
packaging/windows/libwinpthread-1.dll
```

### Windows x64 with MSVC

```powershell
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc
rustup default 1.100.1-x86_64-pc-windows-msvc
cargo build --release --locked --no-default-features
```

Build the installer with NSIS:

```powershell
makensis /NOCD `
  -DVERSION=0.1.0 `
  -DDIST_DIR="<absolute path to dist-win>" `
  -DOUTPUT_DIR="<absolute path to dist-installer>" `
  packaging/windows/installer.nsi
```

The Windows payload needs `Melon Discord.exe`, the four DLLs above, `README.md`, the license
texts, and `THIRD_PARTY_NOTICES.md`. `packaging/windows/setup.ps1` provides a portable per-user
install without NSIS.

## Layout

| Path | Contents |
| --- | --- |
| `apps/desktop` | Window, services, login, updates, uploads, and platform wiring |
| `crates/ui` | egui interface, design system, motion, plugins, settings |
| `crates/client-core` | Session state, permissions, timelines, sends, voice state |
| `crates/discord-api` | REST client and request models |
| `crates/discord-gateway` | Gateway connection, events, compression, recovery |
| `crates/discord-voice` | Voice and video transport |
| `crates/local-store` | SQLite caches and device preferences |
| `crates/extensions` | Wasm extension host and package validation |
| `extensions/` | Theme and plugin catalog, SDK, and packaged releases |
| `vendor/` | Pinned upstream crates with Serein patches |

## Status

The client runs natively on Windows x64, including the native interface, voice stack, theme
system, extension host, and the new glass/fake-nitro paths. The UI suite is green
(643 tests passed, 0 failed, 4 ignored in the last run). See:

- [`TEST_REPORT.md`](TEST_REPORT.md)
- [`MELON_PROGRESS.md`](MELON_PROGRESS.md)
- [`KNOWN_ISSUES.md`](KNOWN_ISSUES.md)
- [`PLUGIN_COMPATIBILITY.md`](PLUGIN_COMPATIBILITY.md)

Live Discord behavior still depends on Discord's service and your account entitlements. The
upstream Serein updater is intentionally disabled in this personal fork; updates are built and
installed locally.

## Credits and licenses

- **Serein** by ViceVerse-cz and contributors: the upstream native client this fork is based on.
  Licensed MIT OR Apache-2.0.
- **Vencord** and **Equicord** contributors: the plugin ideas, names, and behavior this fork's
  built-in features and Rust adaptations follow. Vencord and Equicord are GPL-3.0-or-later; the
  relevant notices and license texts are retained under `extensions/licenses/` and in the
  adapted plugin sources.
- **egui**, **eframe**, **wgpu**, **winit**, **wry**, and the rest of the Rust ecosystem: see
  `THIRD_PARTY_NOTICES.md`.
- Melon branding and the Melon mark belong to MelonDev.

The repository's own code remains MIT OR Apache-2.0 unless a file or package states otherwise.
Third-party artwork, fonts, sounds, and plugin packages keep their own licenses.

---

<p align="center">
  Built by MelonDev. Named after a melon. Runs on Rust.
</p>
