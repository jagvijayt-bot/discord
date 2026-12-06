<p align="center">
  <img src="assets/brand/melon-icon-rounded-1024.png" alt="Melon Discord" width="132" />
</p>

<h1 align="center">Melon Discord</h1>

<p align="center">
  <strong>A Discord client in Rust. GPU-drawn, frosted glass, native, and fast.</strong>
</p>

<p align="center">
  No Electron shell. No embedded web app. egui and wgpu draw every pixel, while the gateway,
  REST, and voice connections go straight to Discord.
</p>

<p align="center">
  <a href="https://github.com/melondevv/discord/actions/workflows/ci.yml"><img src="https://github.com/melondevv/discord/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status" /></a>
  <a href="https://github.com/melondevv/discord/releases"><img src="https://img.shields.io/github/v/release/melondevv/discord?label=release&sort=semver&color=2ea44f" alt="Latest release" /></a>
  <a href="https://github.com/melondevv/discord/releases"><img src="https://img.shields.io/github/downloads/melondevv/discord/total?label=downloads&color=8957e5" alt="Downloads" /></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="MIT OR Apache-2.0" /></a>
</p>

<p align="center">
  <a href="https://github.com/melondevv/discord/releases"><img src="https://img.shields.io/badge/Windows-x64-0078D4?logo=windows11&logoColor=white" alt="Windows x64" /></a>
  <a href="#build-from-source"><img src="https://img.shields.io/badge/macOS-build%20from%20source-000000?logo=apple&logoColor=white" alt="macOS" /></a>
  <a href="#build-from-source"><img src="https://img.shields.io/badge/Linux-build%20from%20source-FCC624?logo=linux&logoColor=black" alt="Linux" /></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/rust-1.100.1-f74c00?logo=rust" alt="Rust 1.100.1" /></a>
</p>

<p align="center">
  <a href="#install"><strong>Install</strong></a> &nbsp;•&nbsp;
  <a href="#features"><strong>Features</strong></a> &nbsp;•&nbsp;
  <a href="#screenshots"><strong>Screenshots</strong></a> &nbsp;•&nbsp;
  <a href="#build-from-source"><strong>Build</strong></a> &nbsp;•&nbsp;
  <a href="#faq"><strong>FAQ</strong></a> &nbsp;•&nbsp;
  <a href="CHANGELOG.md"><strong>Changelog</strong></a>
</p>

---

> [!WARNING]
> **Melon Discord is an unofficial client.** It signs in to Discord with a normal user account
> through Discord's own login page. Automating a user account outside Discord's official bot and
> OAuth2 APIs is against Discord's Terms of Service and can get the account terminated. This
> project is not affiliated with, endorsed by, or supported by Discord Inc., Serein, Vencord, or
> Equicord. Use it at your own risk.

## Why Melon

Melon Discord is a fork of [Serein](https://github.com/ViceVerse-cz/Serein), a native Rust client
for existing Discord accounts. This fork keeps the native core and adds a Melon identity, a
Liquid Glass look built for Windows 11, a Vencord-style plugin stack, and a Windows installer
that updates itself from GitHub Releases.

| | |
| --- | --- |
| **Native by construction** | Interface, protocol, voice, and storage are Rust crates. The only webview in the app is Discord's temporary login page. |
| **Liquid Glass** | DWM acrylic and Mica blur, translucent panels, specular edges, and a slow aurora behind the interface. One switch in settings, and the normal transparency controls when it is off. |
| **Plugins without a patch loader** | Vencord-style built-in switches plus installable Wasm plugin packages from the catalog. |
| **Voice and video in the box** | Calls, screen share, camera, push-to-talk, echo cancellation, noise suppression, and end-to-end encrypted voice. |
| **Yours locally** | Settings, drafts, and bounded message caches live in SQLite on your machine. No telemetry, no analytics, no Melon backend. |

## Features

### Native Rust and egui

- The interface is drawn by `egui` on `wgpu`: DirectX 12 by default on Windows, Vulkan or OpenGL
  on request with `WGPU_BACKEND`.
- No Chromium, no Node runtime, no bundled web assets for chat. The binary is a single native
  x64 executable plus a handful of runtime DLLs.
- Rendering, gateway, and voice work sit on separate threads, so a busy channel does not stall
  typing or audio.
- Bounded caches and queues everywhere: memory grows with what you scroll, not with what the
  server holds.

### Liquid Glass

A frosted-glass appearance tuned for Windows 11, with graceful fallbacks on Windows 10:

- Desktop blur through DWM acrylic / Mica on the window itself
- Translucent glass panels, cards, menus, popouts, and the composer
- A slow animated aurora behind the interface
- Glass specular edges and deeper corner radii
- One switch in **Settings › Appearance › Window Effects**, persisted across launches
- Respects **Reduce Motion** and theme overrides; turning it off restores the normal
  transparency controls exactly as they were

### Built-in plugins

One **Plugins** page in **Settings › Customization** replaces the old Extensions page. It
combines built-in Vencord-style switches, installable plugin packages, package import, and a
consent flow in one place.

| Plugin | What it does |
| --- | --- |
| **Animations** | Turns the interface motion system on or off, independently of Reduce Motion. Your reaction flies across the message with an arc, burst, and count roll; emoji and sticker pickers pop; micro-interactions (hover lifts, chip pops, toast slides) follow the same system. |
| **Spotify Dynamic Island** | A live now-playing pill that expands from the top of the window with album art, track and artist, and play/pause, skip, and seek controls. Collapses back to a compact pill when idle. |
| **Pill Morph Tabs** | Channel and settings tabs that morph into a pill on selection, with a travelling highlight instead of a hard cut. |
| **FakeNitro** | Keeps custom emoji and stickers from servers you are not boosted on usable. Borrowed artwork is sent as a public Discord CDN image or a named link. |
| **MessageLogger** | Keeps deleted messages and earlier edits for the current session. |
| **ServerInfo / PermissionsViewer** | Read-only server details and effective permissions from the server menu. |
| **MemberCount, ShowHiddenChannels, BetterFolders, BetterGifPicker** | The usual Vencord quality-of-life set, reimplemented natively. |
| **Theme editor and themes** | Edit the active palette in-app, or load token-based theme packages from the catalog. |
| **Wasm extensions** | Install sandboxed extension packages with declared permissions. |

The full built-in list also includes AlwaysAnimate, NoReplyMention, RevealAllSpoilers,
NoNitroUpsell, PartyMode, SilentTyping, ShowMeYourName, TypingTweaks, BetterUploadButton,
ClearURLs, CopyEmojiMarkdown, ForumListView, ForumRecentActivity, MessageClickActions,
NoBlockedMessages, NoPendingCount, NoProfileThemes, NoTypingAnimation, OnePingPerDM,
BiggerStreamPreview, AnonymiseFileNames, ReverseImageSearch, and the original Serein feature
set. Safe mode switches extensions, themes, and built-in plugins off for one run.

### Themes and extensions

- Token-based theme engine with an in-app editor and live preview
- Theme catalog with previews, installable from the app
- Wasm extension host with package validation, scoped permissions, and import from disk
- Extension SDK: [overview](docs/extension-sdk-overview.md), [reference](docs/extension-sdk-reference.md),
  [theme API](docs/theme-api.md)

### Voice, video, and screen share

- Server voice channels, group DM calls, and 1:1 calls
- Push-to-talk, mute/deafen, per-device input and output selection
- Sonora AEC3 echo cancellation and RNNoise noise suppression
- Camera capture and incoming video
- Screen share with hardware encoding where the platform supports it
- DAVE v1 end-to-end encrypted voice

### Windows installer and updates

- Native x64 executable, no runtime interpreter
- Per-user NSIS installer; no administrator prompt and no elevation
- Ships `WebView2Loader.dll` and the MinGW runtime DLLs it needs
- Start Menu shortcut with the Melon AppUserModelID for notifications
- Installs to `%LOCALAPPDATA%\Programs\Melon Discord`
- User data lives in `%LOCALAPPDATA%\melon-discord`
- **Built-in auto-updater** that checks GitHub Releases on launch, verifies the download, and
  installs in place; portable builds can update themselves too

## Screenshots

Captures from the native client. Melon reuses this layout with the Melon theme and Liquid Glass.

| Voice, video, and screen share | Threads and forums |
| :---: | :---: |
| <img src="docs/screenshots/voice-calls-screenshare.png" alt="Voice call with screen share" width="460" /> | <img src="docs/screenshots/threads-forums.png" alt="Threads and forum channels" width="460" /> |

| Server settings and profiles | GIFs, emoji, and reactions |
| :---: | :---: |
| <img src="docs/screenshots/server-settings.png" alt="Server settings" width="460" /> | <img src="docs/screenshots/gifs-and-emojis.png" alt="GIF and emoji picker" width="460" /> |

## Install

Download the latest release from
[**Releases**](https://github.com/melondevv/discord/releases):

| Asset | Use it for |
| --- | --- |
| `melon-discord-<version>-setup.exe` | Recommended. Per-user installer, Start Menu shortcut, uninstall entry, and in-app updates. |
| `melon-discord-v<version>-Windows-X64.zip` | Portable build. Extract anywhere and run `Melon Discord.exe`. |

The installer is per-user and does not require elevation. The app checks GitHub Releases for
updates on launch and installs them in place; you can always download a newer release by hand.

**Requirements**

- Windows 10 or Windows 11, x64
- WebView2 Runtime for the temporary Discord login window. Windows 11 includes it; Windows 10
  can install the Evergreen Runtime from Microsoft.
- A GPU with a working DirectX 12, Vulkan, or OpenGL driver. DirectX 12 is the default on
  Windows; use `WGPU_BACKEND=gl` or `WGPU_BACKEND=vulkan` to override.

**First run**

1. Start Melon Discord.
2. Sign in with Discord's hosted login, the native email/password form, or QR.
3. Complete any MFA step Discord asks for.

Session tokens go to Windows Credential Manager by default. If the credential store is
unavailable, the app can use a private, bounded local file instead. Nothing is sent to a Melon
server.

To uninstall, use **Windows Settings › Installed Apps › Melon Discord**, or run the uninstaller
in the install folder.

> [!NOTE]
> The current Windows binary is unsigned. SmartScreen may warn on first launch, and Smart App
> Control can block unsigned executables. Verify the checksum in the release before running.

## Build from source

### Requirements

- Rust `1.100.1` (pinned by [`rust-toolchain.toml`](rust-toolchain.toml))
- CMake, Git, and a C/C++ toolchain (BoringSSL is built from source)
- NASM on Windows x64
- libclang / LLVM
- WebView2 Runtime at runtime on Windows

The workspace builds with the committed `Cargo.lock`. Use `--locked`.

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
  -DVERSION=1.0.0 `
  -DDIST_DIR="<absolute path to dist-win>" `
  -DOUTPUT_DIR="<absolute path to dist-installer>" `
  packaging/windows/installer.nsi
```

The Windows payload needs `Melon Discord.exe`, the four DLLs above, `README.md`, the license
texts, and `THIRD_PARTY_NOTICES.md`. See
[`packaging/windows/README.md`](packaging/windows/README.md) for the full payload, the NSIS
invocation, and [`setup.ps1`](packaging/windows/setup.ps1), a portable per-user install that
skips NSIS entirely.

### macOS

```sh
xcode-select --install
brew install cmake
cargo build --release --locked
```

The first build compiles BoringSSL and can take several minutes. Packaging helpers live in
[`packaging/macos`](packaging/macos).

### Linux

Install the native development packages for your distribution. On Debian/Ubuntu:

```sh
sudo apt install build-essential cmake git libclang-dev pkg-config \
  libgtk-4-dev libwebkitgtk-6.0-dev libfontconfig1-dev libxkbcommon-dev \
  libwayland-dev libx11-dev libxi-dev libxrandr-dev libxcursor-dev \
  libvulkan-dev libasound2-dev libpulse-dev
cargo build --release --locked
```

Voice needs ALSA/Pulse development headers. Screen share uses PipeWire and GStreamer at
runtime. See [platform support](docs/platform-support.md) for distribution-specific notes.

### Run the checks

```sh
cargo xtask check   # fmt + Clippy + workspace tests + production check
cargo replay        # offline reducer benchmark
```

A synthetic demo is available without an account:

```sh
cargo run --locked --features demo -- --demo
```

## Project layout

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
| `packaging/windows` | NSIS installer, portable setup, runtime DLLs, branding |
| `vendor/` | Pinned upstream crates with Serein patches |

## Status

The client runs natively on Windows x64, including the interface, voice stack, theme system,
extension host, and the glass and plugin paths. The offline test suite is green, but live
Discord behavior still depends on Discord's service, your account entitlements, and your
platform. Read the current reports:

- [Test report](docs/internal/TEST_REPORT.md)
- [Progress log](docs/internal/MELON_PROGRESS.md)
- [Known issues](KNOWN_ISSUES.md)
- [Plugin compatibility](PLUGIN_COMPATIBILITY.md)
- [Platform support](docs/platform-support.md)

## FAQ

### Is this against Discord's Terms of Service?

**Yes, potentially.** Discord's Terms prohibit modifying or using unofficial clients and
automating a normal user account outside the official bot and OAuth2 APIs. This client is an
interoperability project, not an approved Discord product. Using it can lead to rate limits, a
locked account, or account termination. The maintainers cannot restore an account. If that risk
is unacceptable, use the official Discord app.

### Is Melon Discord affiliated with Discord, Serein, Vencord, or Equicord?

No. It is an independent fork of Serein. Vencord and Equicord are credited as the source of many
plugin ideas and behaviours, but this is not their project and is not endorsed by them.

### Is it free?

Yes. The repository's own code is MIT OR Apache-2.0. Third-party artwork, fonts, sounds, and
plugin packages keep their own licenses. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

### Does it need Nitro?

No. FakeNitro covers custom emoji and sticker use without a subscription. Other Nitro-only paths
may still be limited by Discord itself.

### Where is my data stored?

Settings, drafts, and bounded caches live in `%LOCALAPPDATA%\melon-discord` on Windows. Tokens
use Windows Credential Manager by default. There is no telemetry and no Melon backend. See
[storage policy](docs/storage-policy.md).

### How do updates work?

Release builds check GitHub Releases for a newer version and can install it in place. Portable
builds and source builds can be replaced by downloading a newer release. The app never updates
from a third-party server.

### Can I use it on macOS or Linux?

The code builds on macOS and Linux; the published installer currently targets Windows x64. Build
from source for other platforms and expect some platform-specific features to be less tested.
See [platform support](docs/platform-support.md).

### Why is the binary unsigned?

Code signing certificates cost money and this is a personal fork. SmartScreen may warn. Verify
the release checksum before running, or build from source yourself.

## Credits

- **Serein** by ViceVerse-cz and contributors: the upstream native client this fork is based on.
  Licensed MIT OR Apache-2.0.
- **Vencord** and **Equicord** contributors: the plugin ideas, names, and behaviour this fork's
  built-in features and Rust adaptations follow. Vencord and Equicord are GPL-3.0-or-later; the
  relevant notices and license texts are retained under `extensions/licenses/` and in the
  adapted plugin sources.
- **egui**, **eframe**, **wgpu**, **winit**, **wry**, and the rest of the Rust ecosystem: see
  [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Melon branding and the Melon mark belong to MelonDev.

## License

The repository's own code is dual-licensed under either:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option. Third-party libraries, fonts, sounds, and artwork keep their own licenses.

---

<p align="center">
  Built by MelonDev. Named after a melon. Runs on Rust.
</p>
