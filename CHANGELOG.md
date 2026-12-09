# Changelog

Notable changes to the Melon Discord fork. Releases are cut from `main` by tag; dates are local.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); prerelease builds carry a suffix such
as `-nightly.1`.

## [Unreleased]

## [1.4.0] — 2026-12-09

### Added

- **Right-click Apps for every bot:** the Apps menu on messages, people and search results now
  also lists apps installed to your own account (unofficial endpoint, see KI-015), works in
  friend DMs and group DMs, groups commands by app, and shows a loading or error row instead of
  nothing. Account-installed commands in servers follow the Use External Apps permission, and
  `/` commands include them too.
- **Voice changer:** Deeper, Higher, Chipmunk, Demon, Robot and Radio presets plus a Custom pitch
  slider (−12…+12) in Settings → Voice & Video and the in-call microphone popout. Hear it with
  the mic test; switch it live during a call. It runs after noise suppression and costs about
  7 µs per 20 ms frame; Off leaves the microphone untouched.
- **Memory budget and Low memory mode:** image textures (128 MiB) and animation frames (64 MiB)
  share one budget with least-recently-used eviction that also frees GPU textures. Low memory
  mode (Settings → General → Graphics) halves the budgets, keeps fewer channels in memory and
  stills off-screen GIFs sooner. The performance overlay shows the breakdown.
- **New built-in plugins** (all 15 languages):
  - **MessagePeek** (on): last message and time under each DM and group DM.
  - **TypingIndicator** (on): typing dots on server channels and collapsed categories.
  - **MarkdownTables** (on): pipe tables render as real tables with aligned columns.
  - **SplitLargeMessages** (on): over-limit messages send as up to 10 ordered parts, keeping
    code blocks intact; the counter shows "Will send as N messages".
  - **HideServers** (on): right-click a server or folder to hide it from the rail; a
    "N hidden" pill brings them back.
  - **BlurNSFW** (off): blurs media in age-restricted channels, revealed on hover or click.
  - **VoiceRejoin** (off): rejoins your last server voice channel after a restart, muted by
    default; never DM or group calls.
  - **Timezones** (off): set someone's UTC offset to see their local time on their profile and,
    optionally, on message timestamps.
- Plugins that are new and on by default switch on once when upgrading from 1.3.0; turning one
  off afterwards sticks.

### Fixed

- **One bot command could hide every bot in a server:** a single command scoped to another
  server or context made the whole command list be rejected, so the Apps menu disappeared.
  Mismatched commands are now dropped one by one.
- **Interaction contexts:** friend DMs and group DMs now use Discord's private-channel context
  (2) instead of the bot-DM context (1).
- **Voice messages at 1.5× / 2× no longer sound high-pitched** (KI-011).
- **Message-menu Copy could copy stale text after a plain click** (KI-012).

## [1.3.0] — 2026-12-08

### Added

- **App backgrounds:** a Settings → Appearance background group with your own PNG/JPEG (up to 8 MB, opacity, Cover/Contain, Full window/Chat only), "Use cover as background" on theme cards and the Theme Editor's cover card, and a gallery of 6 bundled wallpapers.
- **10 built-in plugin additions/upgrades** (all 15 Fluent catalogs updated):
  - **PlatformIndicators:** Desktop / Mobile / Web badges in DM rows, member-list rows, and message headers.
  - **RoleColorEverywhere:** role colors on names, @mentions, typing-bar names, member-list names, and role-group headings.
  - **TypingTweaks:** typist avatars, role-colored names, clickable names that open profiles.
  - **SilentMessageToggle:** composer bell that prefixes `@silent` (SUPPRESS_NOTIFICATIONS) with a right-click "stay silent" sticky mode.
  - **FriendsSince:** "Friends since …" on profile cards.
  - **ViewIcons:** full-resolution avatar/banner viewer with copy-media-link from profile cards and user menus.
  - **FavoriteEmojiFirst:** pinned Favorites section at the top of the emoji picker.
  - **MemberCount v2:** voice / online / total counts on the server rail hover card and a localized member-list header.
  - **SpotifyControls v2:** click-to-scrub seek, volume, shuffle and repeat (macOS, Windows GSMTC, Linux playerctl).
  - **FakeNitro parity:** Discord-accurate code-span rules when rewriting borrowed emoji, the rewrite applies to message edits too, and emoticon conversion / link cleaning are no longer dropped when it runs.
- **Voice message waveform player:** the 256-bucket waveform renders with a played/unplayed split, click-and-drag scrubbing, arrow-key seek, and 1× / 1.5× / 2× playback speed.
- **Translate target language persists** across restarts.

### Fixed

- **External links opened nothing on Windows** for Opera GX, Arc, Zen, MSIX/Store browsers and URL routers: the vendored `webbrowser` lookup was replaced with `ShellExecuteW` (with `webbrowser` fallback) behind a strict http/https scheme gate.
- **Link confirmations froze until the next input event:** a repaint is now requested the frame the opening state changes.
- **Deleting (and editing) messages often took 2–3 tries:** the message menu's Copy row was decided from the live text selection every frame, so pressing any row cleared the selection, removed the Copy row, and slid every row under the pointer mid-click. The Copy row is now decided once when the menu opens.
- **One arrow press jumped two tabs** in pill tabs (egui 0.34 also moves focus itself).
- **Gateway login tests flaked under load:** the synthetic server dropped the socket before reading the client's close reply, so the connection reset discarded the 4004 close frame and the client looped through its reconnect backoff. The handshake now drains the reply; login tests pass consistently.
- **CI formatting failures on Windows:** `.gitattributes` now pins `eol=lf` for code/text files and the formatting job strips stray CRLFs, so `cargo fmt --check` passes on every platform.
- **Headless test fixes:** Liquid Glass idle-repaint and cursor-sheen tests (design), reduced-motion settling (ui_fx), first-frame fade-in (voice), and the typing-bar and collapsed-category timing tests.

## [1.2.0] — 2026-12-07

### Added

- **macOS full release & parity:**
  - macOS ARM64 `.dmg` installer (660×420 Retina drag-to-Applications canvas) and macOS in-app updater (`.zip` verification with Developer ID / ad-hoc fallback, Mach-O check, quarantine strip).
  - macOS CI and dual Windows + macOS ARM64 release workflows.
  - **Spotify Dynamic Island album artwork on macOS** via JXA `artworkUrl()` and a bounded, host-allowlisted HTTPS fetch.
  - **macOS Liquid Glass dark/light `NSAppearance` sync** on the native `NSVisualEffectView` (without fighting `ThemePreference::System`).
- **7 native Vencord/Equicord plugins** (with all 15 Fluent translation catalogs updated):
  - **MessageLogger v2:** copy deleted message text, copy full edit history, search session-cached deleted/edited messages in the search panel, and localized earlier-version tooltip.
  - **ShowHiddenChannels:** lock icon, channel `topic` in model/protocol, and read-only click preview showing the channel topic and roles with access (never navigates or fetches history).
  - **RelationshipNotifier:** opt-in session alerts when unfriended, removed from a group DM, or kicked/banned from a server (`GUILD_DELETE` outages with `unavailable: true` are distinguished from actual removals).
  - **UserVoiceShow:** built-in toggle gating voice badges across profiles, member lists, and DM rows, plus clickable DM voice badges to jump into the active channel.
  - **ReadAllNotificationsButton:** opt-in pinned "Mark All Read" rail tile below Home.
  - **VoiceChatDoubleClick:** built-in toggle (on by default to match existing behavior; turning it off enables single-click voice channel join).
  - **Translate:** opt-in single-message inline translation via `translate.googleapis.com` with target-language selector, reversible original/translated toggle, and memory-only bounded cache (nothing written to disk).
- **Voice messages:** native microphone recording (`cpal` + lock-free ring buffer + `opus2` + RFC 7845 Ogg/Opus muxer + 256-bucket waveform) from the composer microphone button, uploaded with Discord's `IS_VOICE_MESSAGE` flag (`1 << 13`; unofficial protocol, live Discord send unverified).
- **Corrupt local-store recovery (`KI-009`):** `PRAGMA quick_check(1)` startup verification quarantines damaged databases and sidecars (capped at 3 copies) and starts cleanly with a visible notice instead of silently degrading.
- **Policy guard (`KI-010`):** `cargo xtask policy` permanently rejects `SEREIN_WEB_LOGIN_TEST` in `apps/` and `crates/`.

### Fixed

- **RTCP Sender Reports (RFC 3550):** fixed duplicate SSRC word in `Encryption::sender_report` so sealed sender reports are a spec-compliant 28 bytes (8-byte header + 20-byte sender info), added 5-second sender reports for stream audio (`audio_ssrc`), and derived soundshare audio RTP timestamps from quantized 20 ms wall-clock elapsed time to prevent A/V drift across skipped ticks.
- **Fly-arc animation `NaN`:** clamped `(PI * t).sin()` to `>= 0.0` before `.powf(0.85)` in `eval_fly_arc` so `t = 1.0` lands cleanly on the target size.
- **Startup preference dirty-flag race:** `Settings::observe` keeps default `None` fields (`built_in_plugins`, `animations`, `spotify_island`) unset until changed so startup defaults never mark preferences dirty.
- **Workspace Clippy (`-D warnings`):** fixed all Clippy lints across `apps/desktop`, `crates/ui`, `crates/client-core`, and `crates/discord-api`.

## [1.1.0] — 2026-12-07

### Added

- **Spotify synced lyrics.** Off until you turn it on (it sends the track title, artist, album and
  duration to lrclib.net). Shown in the island, at the top of the window, or off.
- **Spotify island follows your theme** and gets vibe settings: accent from album art or theme,
  start compact or expanded, glass or solid. A track change now slides the old song out and the
  new one in, and paused-island animations no longer snap.
- **Animations.** Images, banners and avatars zoom out of their thumbnail and back; calls ring,
  connect and disconnect with their own transitions; participants and screen shares scale and fade
  in and out; going fullscreen on a stream zooms from its tile. A new **Calls & streams** switch
  in the Animations plugin. A polish pass removes glows and rubbery bounces and shortens slow
  animations.
- **One Plugins page.** Built-in plugins and installed extensions share one card design and one
  list with search and All / Built-in / Installed / Enabled filters.

### Fixed

- **Closed screen shares can be reopened.** Stopping watching a stream in a DM or group call
  marked the streamer as no longer live, so it could not be watched again.
- **Camera video** packets carry the same RTP header extensions and sender reports as screen
  share.

- **In-app updates work.** GitHub spells the release owner `Melondevv` in download links, and
  the updater compared it letter for letter, rejecting every update with "The asset is not from
  the Melon Discord release repository". Owner and repository now compare without case.
- **Screen share announces itself as a screen share** and its video packets carry the RTP header
  extensions Discord's video pipeline expects (stream ID, screen content, playout delay,
  transport sequence), plus an RTCP sender report every 5 seconds. Official clients could not
  see Melon screen shares before; confirmation with an official viewer is still pending.
- **Liquid Glass popups:** the account menu, emoji picker and reaction details now use the glass
  fill, and glass cards share one corner radius.
- **Apps in search results:** right-click a result in the open channel to run a bot's message
  command.
- **Translations:** the Custom RPC panel, screen share and stream controls, theme editor errors,
  the file-size unit and the Spotify island are translated in every language.
- **Bots work again.** One bot with a malformed command made Melon reject every bot in the
  channel with "Application commands are unsupported or exceed the catalog limit"; broken commands
  are now skipped.
- Search highlights use one shared colour.
- CI's format check passes again, so tests run on every push.

Bug fixes.

### Fixed

- **Settings sidebar no longer overlaps itself.** Vertical pill rails reserved the height of a
  single row, so the rest of each section was drawn on top of the next heading, and Log out and
  the version footer landed mid-list. This also fixes the same rail in Friends, Server Settings,
  Roles and the emoji picker.
- **Spotify Dynamic Island works on Windows.** The now-playing bridge waited forever on console
  input and never sent a track; it now reads commands without blocking.
- **Spotify Dynamic Island is on after updating from an older version**, like other new plugins.
- Network requests identify as `MelonDiscord/` instead of `Serein/`.

## [1.0.0] — 2026-12-06

### Added

- **Liquid Glass window mode.** DWM acrylic/Mica blur on Windows, translucent glass panels and
  cards, specular edges, deeper corner radii, and a slow aurora behind the interface. One switch
  in **Settings › Appearance › Window Effects**, persisted between launches, and the normal
  transparency controls return when it is off.
- **Animations plugin.** A single switch for the interface motion system, independent of Reduce
  Motion: reaction fly arcs, particle bursts, count rolls, picker pops, and micro-interactions.
- **Spotify Dynamic Island.** A live now-playing pill with album art, track and artist, and
  play/pause, skip, and seek controls.
- **Pill Morph Tabs.** Selected channel and settings tabs morph into a pill with a travelling
  highlight.
- **FakeNitro.** Custom emoji and stickers from unboosted servers, sent as public CDN images or
  named links.
- **Unified Plugins page.** Built-in Vencord-style switches, installable plugin packages, package
  import, and a consent flow in one place under **Settings › Customization**.
- **Melon identity.** Name, tray mark, window icon, About panel, and 1024 px icon set from the
  owner's `melon-mark.svg`.
- **Windows setup window.** `melon-discord-<version>-setup.exe` opens a branded installer with
  an install ring around the app icon, desktop-shortcut and start-with-Windows switches, update
  and reinstall screens, and light/dark themes. It runs the per-user NSIS installer underneath,
  so `/S` and the other switches still install silently. AppUserModelID for notifications and a
  portable PowerShell install path.
- **Message and user Apps.** Right-click a message or a user to run a bot's context-menu
  commands (for example moderation bots' mute).
- **Discord links open in the app.** Invite links open the join dialog and user links open the
  profile instead of a browser.
- **Built-in auto-updater.** Release builds check GitHub Releases on launch, verify the download,
  and install in place.
- Project documentation: `KNOWN_ISSUES.md`, `PERFORMANCE_REPORT.md`, `ARCHITECTURE.md`,
  `docs/RELEASING.md` and the 1.1 roadmap.
- Complete Vencord/Equicord inventory (`PLUGIN_INVENTORY.json`, `PLUGIN_COMPATIBILITY.md`): 377
  deduplicated entries from 546 source directories.
- Community health files: issue forms, pull request template, code of conduct, security policy,
  and contributing guide.

### Changed

- Discord's hosted web login is now the primary sign-in control, with the native email/password
  form and QR below it.
- The QR ticket exchange sends the QR session fingerprint rather than the login-page fingerprint.
- The release executable is shipped as `Melon Discord.exe`; the Cargo binary name stays `serein`
  so upstream patches keep applying.
- CI is scoped to the fork: format, Clippy, and unit tests on Windows and Linux. Upstream
  packaging, Nix, and package-repository workflows no longer run on push.

### Fixed

- Opening the hosted login no longer collapses the host window to roughly 124×154.
- Branding and update checks no longer read from the upstream repository.
- Liquid Glass now composites on Windows 11 and toggles live without a restart.
- White text on red and green buttons now meets 4.5:1 contrast in dark mode.
- Upload progress, the invite dialog and the delete-message confirmation are now translated.

### Known issues

- Discord rejects QR tickets with code `20042` after captcha; hosted login is the workaround.
- Screen share starts, but other people in the call can't see it yet. Planned for 1.1.0.
- Discord's passkey MFA path fails inside the embedded WKWebView; authenticator-app TOTP is under
  test.
- The Windows binary is unsigned. SmartScreen warns and Smart App Control can block it.
- Live Discord behaviour still depends on Discord's service and your account entitlements; see
  `KNOWN_ISSUES.md`.

## [0.1.0-melon.0] — 2026-12-04

### Added

- Imported Serein upstream (`42d7fc7`) as the project baseline.
- Git baseline commit `d7e2ce9`.
- Local debug build and demo launch on Apple M1.
