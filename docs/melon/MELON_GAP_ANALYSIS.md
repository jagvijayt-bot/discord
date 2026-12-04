# Melon × Serein — Gap Analysis

**Date:** 2026-12-04
**Baseline commit:** `d7e2ce9` (`chore: import Serein upstream baseline`)
**Repository:** `/Users/jass/discord/serein`
**Method:** static audit of source and docs. No build, test suite, app launch, or live Discord session was run for this report.

> **The Melon specification document is not in this workspace.** A search found only
> `docs/melon/branding/melon-icon-1024.png` and `melon-icon-rounded-1024.png`. This analysis is
> therefore organized around the 15 areas supplied in the brief. Where the spec's exact bar is
> unknown, I state the assumption and give a minimal and an ambitious estimate.

**Working tree state:** application files were being edited by other in-progress work while this
audit ran. At audit time the dirty files included `apps/desktop/src/{main,native_login,sign_in}.rs`,
`crates/discord-api/src/login.rs`, `crates/discord-gateway/src/remote_auth.rs`, and
`crates/platform/src/lib.rs`, with webview-size debug prints, hosted-web-login promotion, and QR
fingerprint work. Run `git status --short` before planning from this file. References are to the
working tree at audit time; where the baseline differs materially, I say so. Line numbers drift as
the tree changes; use the symbol name if a cited line has moved.

**Sibling work:** `docs/melon/MELON_BRANDING_AUDIT.md` proposes the concrete Melon identity
(`shop.melondev.melondiscord`, `Melon Discord.app`, `melon-discord` data directory). This gap
analysis treats that proposal as the likely direction but not as approved fact.

## Verdict in one paragraph

Serein is not a greenfield client. It already has a working native Discord client with a Wasm
extension sandbox, a token-based theme engine, a full voice/video stack, an account switcher,
notifications, packaging, and a substantial test/demo harness. The gaps are narrower and more
specific than the brief implies: **brand identity is Serein-specific in 65 hardcoded
`cz.viceverse.serein` occurrences and 1,179 `Serein` occurrences in Rust and Fluent catalogs**,
**accounts are serial rather than concurrent**, **CSS theme import does not exist**,
**plugins have no dependency model or in-app developer tools**, **Spotify is presence-only**,
**reduced motion / accessibility settings / safe mode / config backups / corrupt-store recovery
are missing**, **there is no in-app performance dashboard**, and **update trust stops at TLS +
SHA-256 + macOS codesign**. Several large items are architectural, not cosmetic.

## Status legend

- **Exists** — a working code path was traced. Not proof it was tested or is live-compatible.
- **Partial** — some path exists, but a required behavior, platform, or UX is absent.
- **Missing** — no code path found.
- **Unverified** — code exists, but no live/manual evidence in the repo or in this audit.

Effort: **S** ≤ 1 week, **M** 1–3 weeks, **L** 4+ weeks / architectural.

---

## Area 1 — Multiple accounts, switching, per-account isolation

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Saved-account roster | Exists | `crates/model/src/lib.rs:205-271`, `MAX_SAVED_ACCOUNTS = 8` at `:219`; `crates/local-store/src/lib.rs:645-658`, `:1743-1830` | Identity-only entries; tokens never stored in SQLite. Roster is bounded to 8 and ordered by last use. Damaged rows are skipped. |
| Account switcher UI | Exists | `crates/ui/src/account_menu.rs:314-490`; sign-in screen saved accounts at `apps/desktop/src/sign_in.rs:659-700` | Rows show avatar, display name, handle, forget button. “Add an account” row present. |
| Switch execution | Partial | `apps/desktop/src/main.rs:8016-8035`; `apps/desktop/src/sign_in.rs:293-335`; `sign_in.rs:302-315` | Switching ends the current session, reads that account’s saved token, then reconnects. It is **not instant** and there is only one live session. A voice call is torn down. |
| Add / forget account | Exists | `apps/desktop/src/sign_in.rs:316-345`; `main.rs:8029-8035` | Add ends the session and shows sign-in; forget removes token, roster row, and that account’s cache. |
| Credential storage | Exists | `crates/platform/src/lib.rs:308-321`; `apps/desktop/src/credentials.rs:13-31` | One OS credential-store entry per account: `<service>.discord-session.<id>`, plus a separate launch entry. Serialized worker; 10 s read timeout. Plaintext file only when no OS store exists. |
| Per-account data isolation | Exists (data), Partial (settings) | `crates/local-store/src/lib.rs:415-440` (messages keyed by `account`), `:1743`; extension scopes at `apps/desktop/src/extensions.rs:1167-1205` | Messages, drafts, channel preferences, presence, and extension data are account-scoped. **Device preferences, keybinds, theme selection, and the custom font are singletons** (`app_preferences` at `local-store:596-598`; theme variant at `main.rs:8010-8014`). |
| Concurrent online accounts | Missing | one `State`, one `Connection`, one gateway in `apps/desktop/src/main.rs` (`connection` field around `:1150`, `state` at `:1140`); `client-core` is a single-account coordinator | The app cannot show two accounts online at once or receive notifications for both. |
| Device identity isolation | Partial | `crates/discord-api/src/device.rs:1-12`; `docs/storage-policy.md:35-49` | Discord cookies + installation ID are install-wide, like a browser profile. Tokens are per account. |
| Switcher failure handling | Exists | `main.rs:5596-5624` | Missing token marks `has_token=false`, warns, and keeps the entry so the owner can sign in again. |

**Doc drift:** `README.md:262` and `docs/threat-model.md:24` describe an explicit Storage opt-in
for unencrypted login files. The code has no such toggle: the plaintext fallback is automatic and
only when no OS credential store exists (`crates/platform/src/lib.rs:353-366`). Correct the docs
or add the toggle; do not plan the feature from the README.

**Effort to spec: S** if “multiple accounts with switching and per-account data” is the bar —
this is already implemented. **L** if the spec means simultaneous accounts, per-account windows,
or per-account settings/themes; that changes `client-core::State`, `Connection`, `session-cache`,
and most of the `Desktop` root.

**Not verified:** live keychain prompts on macOS, real token handoff between accounts, and
plaintext fallback on a Linux machine without Secret Service.

---

## Area 2 — Sign-in: native form, QR, hosted webview

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Native email/phone + password form | Exists | `apps/desktop/src/native_login.rs:802-921`; `crates/discord-api/src/login.rs` | Sends Discord’s own `/auth/login`; zeroized password; fixed error labels; one attempt at a time. |
| MFA (TOTP, SMS, backup code) | Exists | `native_login.rs:995-1092`; `login.rs` MFA routes | SMS resend and method switching are implemented; codes live in zeroized buffers. |
| QR login | Exists | `native_login.rs:1196-1260`; `QrWorker` at `:565`; `crates/discord-gateway/src/remote_auth.rs:17` | Remote-auth v2 over `wss://remote-auth-gateway.discord.gg`, RSA-OAEP ticket exchange, four renewals, pause while form submits. |
| Hosted webview | Exists | `apps/desktop/src/sign_in.rs:733-756`; `crates/platform/src/lib.rs` `LoginView`; `docs/authentication.md:142-154` | Temporary native webview (WKWebView/WebView2/WebKitGTK), origin-checked handoff, 10-minute expiry, ephemeral session. |
| Where each is reachable | Partial | Baseline: web login only inside the “More options” disclosures (`sign_in.rs:1112`; baseline panel at `:1210-1230`). Working tree: primary “Open Discord’s login page” button above the OR divider at `native_login.rs:827-849` | The native form is the baseline UI. The dirty working tree changes the visual priority to webview-first. Decide which is Melon’s primary path; the current uncommitted edit is not a finished design. |
| Token paste | Exists | `sign_in.rs:1112-1224`, field at `:1194-1218` | Owner-supplied session token, still gated by the authorization checkbox and `SessionSecret::from_owner_input`. |
| Saved-account restore | Exists | `sign_in.rs:659-700`; `credentials.rs:112-191`; `main.rs:5596` | Startup reads the launch entry; “Use another account” cancels. 10 s timeout. |
| Security key / passkey in native form | Missing by design | `docs/authentication.md:137-138` | Hosted webview is the documented fallback. |
| Captcha | Exists | `native_login.rs:1093-1150`; `docs/authentication.md:121-123` | hCaptcha appears only when Discord asks; second challenge stops the attempt. |
| Live validation | Unverified | `docs/authentication.md:152` | “No real owner-controlled session was supplied or exercised during implementation; the live milestone remains blocked.” |

**Effort to spec: S.** The three sign-in modes and the credential pipeline already exist. The
work is product decisions and UX cleanup, not protocol construction: choose the primary
surface, localize the remaining status strings, remove or land the webview debug edits, and
verify on a real account.

**Blocker:** live sign-in cannot be claimed until an owner-controlled account exercise is done.
The webview may also violate Discord’s ToS independently of the native form; that is a policy
risk, not a code gap. The dirty tree also changes `LoginApi::remote_auth` to carry the QR
session’s own fingerprint instead of the login page’s `/experiments` value, which indicates the
QR exchange was still being corrected. Treat QR as implemented but unverified until that change
lands and a real QR scan succeeds.

---

## Area 3 — Theme engine

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Color tokens | Exists | `crates/ui/src/design.rs:219-260` | 18 named colors: 7 surfaces, 4 text, 5 actions, 2 mentions, plus optional 2-stop backdrop. Aliases `canvas`/`surface`. |
| Built-in presets | Exists | `design.rs:82-140`, `:339-400` | 7 variants (Serein, Eclipse, Slate, Nightfall, Ember, Verdant, Afterglow), each with light/dark; legacy keys still resolve. |
| Theme editor | Exists | `crates/ui/src/theme_editor.rs:175-230`, `:457-1020` | Basics / Background / Colors / Advanced; live preview, validation, save-as-copy rules. `docs/theme-api.md:20` claims an 8-installed-theme limit, but I found no enforcement in `apps/desktop/src/extensions.rs` or `extensions_ui.rs`; treat that limit as unverified. |
| Import / export package | Exists | `apps/desktop/src/extensions.rs:501` (file picker filter), `:1493-1520` (export); `crates/ui/src/extensions_ui.rs:2141-2170` | `.serein-extension` JSON package, import unreviewed, export from editor. Native file dialogs. |
| Background image | Exists | `docs/theme-api.md:157-211`; `design.rs:497-526` (`set_background_image`), `:830` (`paint_background_image`) | One embedded PNG/JPEG ≤2 MiB, 4,096 px edge, 4 MP, 32 MiB decode; per-section opacity for six surfaces; window or chat target. |
| Fonts | Exists | `apps/desktop/src/font_import.rs`; `crates/local-store/src/lib.rs:599-610`; `crates/ui/src/settings.rs:1339`; `crates/ui/src/fonts.rs:5`, `:766` | One TTF/OTF applied immediately, persisted, reset to Inter. `MAX_CUSTOM_FONT_BYTES` is **32 MiB** (`fonts.rs:5`) although `docs/design.md:63` says 8 MiB; the error text says 32 MiB. Doc drift. |
| Radius / spacing / type metrics | Exists (theme-level) | `design.rs:1232-1345`; `extensions::ThemeStyle` in `crates/extensions/src/lib.rs:470-510`; `docs/theme-api.md:40-60` | Widget/window/menu radius, item spacing, button padding, control height, five font sizes plus icon size. Omitted fields inherit. |
| Per-control / user-editable radius/spacing | Missing | only theme packages and the editor | There is no Appearance control for radius or density outside a theme. |
| CSS theme import / conversion | Missing | no CSS parser dependency; grep finds only syntax highlighting (`crates/ui/src/highlight.rs:1913`) | The engine is a fixed egui palette, not a DOM with selectors. No converter, no CSS variables, no `url()` support. |
| Per-account themes | Missing | theme variant is device-wide (`local-store:596-598`, `main.rs:8010`) | A theme selection survives logout and is shared by all accounts. |
| Contrast guarantees | Exists for opaque presets | `docs/design.md:218-220` | Unit test asserts body ≥7:1, muted ≥4.5:1, accent text ≥4.5:1 for opaque presets. Gradients are not certified. |
| Theme shop | Exists | `extensions/catalog.json` (11 themes, 10 plugins); `extensions_ui.rs` | Hash-pinned catalog, previews, install/update/disable. Catalog URL is Serein’s GitHub. |

**CSS conversion feasibility (blunt):** a faithful import of Vencord/BetterDiscord CSS is **not
feasible** in this architecture. Those themes target DOM selectors, pseudo-classes, layout, and
load remote fonts/images. Serein renders custom-painted egui widgets from 18 semantic colors.
What is feasible is a **CSS-variable translator**: parse `:root` (and a small allowlist of
selectors), map Discord variables such as `--background-primary`, `--background-secondary`,
`--background-tertiary`, `--text-normal`, `--text-muted`, `--header-primary`,
`--interactive-normal`, `--brand-experiment`, `--channeltextarea-background`,
`--background-mentioned`, `--background-message-hover` onto the 18 tokens, reject everything
else with a report, and preview before saving. That covers color-only themes, which are the
common case. Estimate **M** for the translator; **L/not feasible** for selector/layout parity.

**Effort to spec: S** for token/preset polish, **M** for the CSS variable translator plus any
token expansion (every new token means touching all `design::palette` call sites), **L** if the
spec demands arbitrary CSS fidelity.

---

## Area 4 — Extensions / plugin system

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Wasm runtime | Exists | `crates/extensions/Cargo.toml:12` (`wasmi 2.0.4`); `crates/extensions/src/runtime.rs:7-80` | Interpreter, no imports/WASI, 16 MiB linear memory, 10M fuel, 128 recursion, strict limits, one fresh store per invocation. |
| Manifest / API version | Exists | `crates/extensions/src/lib.rs:366-384`, `:973-980` | `api_version`, id, name, version, author, license, source, kind, capabilities, actions. Unknown versions/fields reject. |
| Permissions / consent | Exists | `lib.rs:95-190` (61 capabilities); `docs/extensions.md:127-180`; enable flow in `apps/desktop/src/extensions.rs:1014-1086` | Per-capability consent; update needs renewed consent; grants are account-scoped. |
| Lifecycle | Exists | `extensions.rs:1014` (enable), `:1345` (disable), `:886-905` (logout/cleanup); `docs/extensions.md:20-40` | Download → hash verify → install → enable; disable stops results, removes package and data; logout clears that account’s data. Interrupted disable is recovered on next load. |
| Manager UI | Exists | `crates/ui/src/extensions_ui.rs` (6,963 lines); `crates/ui/src/extension_app.rs` (1,836 lines) | Catalog, previews, badges, capability review, install/update/disable, theme editor entry, import. |
| Dependency handling | Missing | `Manifest` has no dependency field (`lib.rs:366-384`); no resolver anywhere | No “requires plugin X”, no version ranges, no activation ordering, no uninstall guard. |
| In-app developer tools | Missing | only SDK/examples/`manifest_check`; CI at `.github/workflows/ci.yml:102-104` | No invocation inspector, console, fuel/time readout, local-path dev load, or hot reload. |
| Tests | Exists | `crates/extensions/tests/{sandbox,app_contract,sdk,placement}.rs` (3,599 lines); CI runs them | Sandbox escapes, output bounds, SDK contract, lifecycle/placement. Not run in this audit. |
| Catalog integrity | Exists | `extensions/catalog.json`; `extensions.rs:25`; hash/length checks at `:1028-1040` | Packages pinned by SHA-256 and byte length. Catalog URL is Serein’s repo, a rebranding touchpoint. |

**Doc drift:** `docs/architecture.md:23` says “No generic plugin system … is introduced”, which
contradicts the shipped `crates/extensions` system. Read the extension docs, not that sentence.

**Parity risk (sibling inventory):** `PLUGIN_COMPATIBILITY.md` inventories 375 public
Vencord/Equicord plugins and counts 20 existing equivalents, 289 not started, 31 unsupported, and
35 excluded. The current Wasm ABI cannot execute those plugins: they assume a JavaScript/DOM
environment and patching of Discord’s web UI. If Melon’s plugin requirement means Vencord/
Equicord parity, that is a large native port program or a separate JS/DOM compatibility runtime
(**L/XL**), not a manifest dependency field.

**Effort to spec: M** for dependency metadata + resolution + dev console + tests **within the
existing Wasm model**. **L/XL** if the spec means Vencord/Equicord parity, a package ecosystem
with transitive/native dependencies, WASI, or a persistent plugin runtime; the current ABI is
deliberately stateless and import-free, so those are new subsystems, not features.

---

## Area 5 — Animations, transparency/blur, reduced motion, accessibility

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| UI motion | Exists | 18 `animate_*` call sites, e.g. `crates/ui/src/notifications.rs:160-210`, `settings.rs:1803-1810`; `design.rs:2532` | Hover/selection fades, switch knobs, dialog fade, folder expand. All follow egui `animation_time`. |
| Animated media | Exists | `animate_gifs` in `crates/model/src/reading_preferences.rs:45`; profile effects `crates/ui/src/avatars/cosmetics.rs:319-350` | User can disable GIFs; profile effects show a still frame when disabled. |
| Transparency / blur | Exists | `design.rs:409-437` (`set_window_effects`, `window_effects`); `crates/platform/src/window_effects/{macos,dwm,wayland,x11}.rs`; `crates/platform/src/compositor/kwin.rs` | Device-wide opt-in, transparency 0–100, blur switch, restart required to add/remove the alpha-capable surface. Theme overrides at `design.rs:430-437`. |
| Reduced motion | Partial | only the cosmetic “still frame” path; no OS reduce-motion query; no setting | No `prefers-reduced-motion` / `NSWorkspace.accessibilityDisplayShouldReduceMotion` / Windows animation setting. `animation_time` is not set to 0 anywhere. |
| Accessibility settings | Missing | AccessKit is compiled in (`Cargo.toml:25`); labels exist widely | No Settings page for screen reader, high contrast, focus ring, text scaling beyond per-area text sizes, or “reduce transparency”. |
| Screen-reader behavior | Unverified | `docs/design.md:216-217`; `docs/platform-support.md:120` | AccessKit is enabled and many widgets carry labels, but real VoiceOver/Narrator testing is not recorded. |
| Motion at idle | Exists | paint-only animation pass at `crates/ui/src/lib.rs:1566-1600` | Animated avatars and media are gated to visible/hovered states to avoid idle repaint. |

**Effort to spec: S** for a real “Reduce motion” switch (set `animation_time = 0`, skip GIFs,
avatar, and profile-effect playback, suppress hover transitions), **M** for an Accessibility
page with OS-preference integration and contrast/focus controls, **L** only if full screen-reader
parity is demanded.

---

## Area 6 — Voice / video / screen share

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Voice calls and channels | Exists | `crates/discord-voice/src/` (~20k lines); `crates/client-core/src/voice`; `apps/desktop/src/voice.rs` | DM/group/server calls, Opus, RTP, DAVE v1 E2EE, reconnect budget, ringing, push-to-talk. |
| Noise suppression | Exists | `crates/model/src/voice_settings.rs:55-135`; `crates/discord-voice/src/audio.rs:428`, `:580`; `crates/deepfilternet` | Off / WebRTC / RNNoise / DeepFilterNet / Auto (falls back to RNNoise under load). Strength 0–3. |
| Echo cancellation | Exists | `crates/discord-voice/src/audio/echo.rs`; README highlights | Sonora AEC3. |
| Device selection | Exists | `crates/ui/src/voice.rs:2947-3030`; persisted in `apps/desktop/src/app_settings.rs:78-80` | Input/output combo, levels, mic preview, camera device and 15/30 fps. |
| Per-user volume / local mute | Exists | `crates/ui/src/voice.rs:163-245`; `crates/discord-voice/src/lib.rs:52` | 64 slots, persisted overrides, local mute separate from server mute. |
| Screen share | Exists | `crates/discord-voice/src/screen/` (`capture_macos.rs`, `capture_windows.rs`, portal/Linux); `docs/voice.md` | macOS ScreenCaptureKit + system picker, Windows Graphics Capture, Linux portal/PipeWire; 480p–2160p, up to 60 fps. |
| Camera | Exists | `crates/discord-voice/src/camera.rs`; `camera_video.rs` | AVFoundation/MediaFoundation/V4L2; local preview and outgoing video. |
| macOS microphone permission | Partial | `crates/discord-voice/src/audio/permission_macos.rs:7-35` | `AVCaptureDevice` status/request; denial returns text telling the user to open System Settings. No deep link and no preflight UI. |
| macOS screen permission | Partial | `crates/discord-voice/src/screen/capture_macos.rs:31-46`; `SCContentSharingPicker` | Uses the system picker when available, which triggers the OS prompt; failure shows a text hint. No explicit “grant screen recording” onboarding. |
| Camera permission | Partial | `crates/discord-voice/src/camera.rs:644-670` | Requests access lazily; timeout/denial is a fixed error string. |
| Live status | Unverified | `docs/voice.md` gate; README says Linux native capture unverified | Offline tests exist; no live Discord call evidence in this repo. |
| Recording / activities / soundboard | Missing | `docs/design.md:194` says activities and soundboard are disabled | No recording path. |

**Effort to spec: S** for permission onboarding (preflight + “Open System Settings” deep links
+ status in Settings/Voice), **S** for remaining platform polish. The media stack itself is done.
**Blocker:** live interoperability and DAVE behavior are unverified; do not promise them from
code alone.

---

## Area 7 — Spotify integration

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Presence from linked account | Exists | `apps/desktop/src/spotify.rs:1-80`; `crates/discord-api/src/spotify.rs:52-140` | Polls `/users/@me/connections`, fetches Discord’s Spotify token route, then `GET https://api.spotify.com/v1/me/player`, publishes a bounded activity. |
| Playback state read | Exists | `discord-api/src/spotify.rs:119`; decoder `crates/discord-protocol/src/spotify.rs` | Track, artists, album, artwork, progress, timestamps. |
| Playback control (play/pause/next/seek/volume) | Missing | header at `discord-api/src/spotify.rs:1-6` says “No playback control”; only `GET` is implemented | No control methods, no UI transport, no device picker. |
| Credential | Exists (in memory) | `discord-api/src/spotify.rs:88-112` | Discord-issued access token, zeroized, refreshed roughly every 50 min; never persisted. |
| Token scope for control | Unverified / risk | `discord-api/src/spotify.rs:2-4` notes the token route is unofficial and scope support is live-unverified | `user-modify-playback-state` may not be granted. Verify before planning UI. |
| Local Spotify player | Missing | no Spotify audio path; `discord-voice` is voice-only | “Playback control” can only drive an existing Spotify device via Web API, not stream audio inside Melon. |

**Effort to spec: M** if the Discord-issued token can `PUT /v1/me/player/play` etc. Add a
command surface, optimistic UI, retries, and tests. **M/L** if control requires a separate
Spotify OAuth PKCE app (client ID, redirect URI, token storage, consent) because the Discord
token lacks the scope. **Blocker:** scope verification against a real linked account; this audit
could not perform it.

---

## Area 8 — Notifications, dock badge, sounds, per-server settings, launch at login, menu bar

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Desktop notifications | Exists | `crates/platform/src/notifications.rs:95-300`, macOS authorization at `:431-447`; `apps/desktop/src/notification_runtime.rs` | Bounded queue, click activation, per-message avatar, macOS/Windows/Linux backends. |
| Dock / taskbar badge | Exists (macOS/Windows), Missing (Linux) | `crates/platform/src/badge.rs:1-20`; `notification_runtime.rs:147-190` | Unread mentions + DMs, 1 s refresh, `99+` cap. Linux returns “not available”. |
| Notification sounds | Exists | `apps/desktop/src/notification_sounds.rs:1-60`; `assets/sounds` | Message/ring/PTT cues, volume, per-cue toggles, preview. |
| Per-server notification settings | Exists (server-side) | `crates/ui/src/server_notifications.rs:1-120`; `server_menu.rs:53` | Four levels, mute, mention suppression; saved to Discord guild settings, not local per device. |
| Device notification options | Exists | `crates/model/src/notification_preferences.rs`; `crates/ui/src/notification_settings.rs:6-11` | Overview / Sounds / Badges tabs, idle timeout, one-ping-per-DM. |
| Launch at login | Exists (macOS/Windows), Missing (Linux) | `crates/platform/src/startup.rs:11-28`; `crates/platform/src/startup/macos.rs:10`; `apps/desktop/src/startup.rs` | macOS LaunchAgent and Windows `Run` key. Linux returns an explicit “not available”. |
| Menu bar / tray | Exists | `crates/platform/src/app_menu.rs:1-60` (native macOS menu); `crates/platform/src/tray.rs`; `tray/macos.rs:84-210` | Native app menu, status item, show/quit/restart; minimize-to-tray setting. |
| Notification settings UX | Exists | `crates/ui/src/settings.rs:994-1050`; first-run setup at `crates/ui/src/setup.rs:287-310` | Tray availability and status shown; first-run notifications step. |

**Effort to spec: S** for Linux badge/startup if required, **S** for notification permission
guidance. The core is done. If Melon targets macOS first, this area is effectively complete.

---

## Area 9 — Performance: metrics, frame pacing, caches, profiling hooks

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Bounded in-memory state | Exists | `crates/session-cache` (1,806 lines); `docs/architecture.md:15-27` | 500 messages / 4 MiB active timeline, bounded patches and queues. |
| Bounded disk caches | Exists | `crates/local-store/src/lib.rs:403-440`, `:596-640`; `crates/model/src/cache_preferences.rs:6-10` | SQLite byte/page ceilings; media cache 256 MiB–4 GiB, artwork cache 64–512 MiB; retention 7–365 days. |
| Frame metrics | Partial | `apps/desktop/src/main.rs:892-1005` | Counts frames, inputless frames, CPU-µs buckets, reflows, viewport, scale. **Only enabled by `SEREIN_FRAME_DIAGNOSTICS=1` or a demo sample**; not reachable in UI. |
| Memory report | Exists | `crates/ui/src/memory.rs:1-80`; `main.rs:938-950` | Text report of egui textures, font atlas, image working sets. Explicitly excludes allocator/driver/swapchain and process totals. |
| Diagnostics log | Exists | `crates/diagnostics/src/lib.rs:1-45`; Settings > Updates | Opt-in bounded log, no account/message/path data, rotation, copy/save report. |
| Frame pacing / VRR | Exists | `docs/performance.md:193-217`, `:377-418`; `steady_refresh_rate` in `app_settings.rs:60-62` | Steady-refresh offer for G-SYNC/FreeSync, FPS sampling, paint-only animation passes. |
| Replay benchmark / soak | Exists | `tools/replay-bench/src/main.rs` (395 + 235 lines); `cargo replay` alias in `.cargo/config.toml` | Reducer throughput, navigation, ACK reconciliation, soak. |
| In-app performance dashboard | Missing | no Settings page; `Page` enum has no Performance/Advanced entry (`settings.rs:19-43`) | No live FPS graph, frame-time percentiles, cache hit rates, gateway latency, or memory trend. |
| CPU / RSS sampling | Missing | `memory.rs:1-4` says process totals come from OS tools; no `sysinfo` dependency | A dashboard cannot show CPU or process RSS without a new dependency or platform API. |
| Profiling hooks | Exists | `SEREIN_FRAME_DIAGNOSTICS`, `SEREIN_MEMORY_DIAGNOSTICS`, `SEREIN_GATEWAY_DIAGNOSTICS`, `SEREIN_MEMBER_DIAGNOSTICS` (`main.rs:906-962`, `:6025`) | Env-gated; useful for developers, invisible to users. |

**Where a dashboard can hook in:** extract `FrameMetrics` from `main.rs` into a shared
`ui`/`diagnostics` type; feed a new Settings page from `FrameMetrics`, `MessagingUi::memory_report`
(`memory.rs:68`), `image_cache_usage`, `state.timeline.len()/bytes()`, the gateway report
(`Connection.gateway_report`), and diagnostics. Add CPU/RSS via `sysinfo` or per-platform APIs.

**Effort to spec: M** for the dashboard and metrics plumbing.

---

## Area 10 — Crash recovery, safe mode, config backups, corrupt-store handling

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Draft persistence and restore | Exists | `local-store` drafts table (`:422`); `Operation::SaveDraft`/`LoadDrafts` in `apps/desktop/src/cache.rs`; restore after READY at `main.rs:5900-5915` | Typed drafts survive restart per account/channel. |
| Pending-send recovery within a session | Partial | `recovery_draft` at `main.rs:1503-1518`; call sites `:5906`, `:7861` | Recovers an unconfirmed send from in-memory `state.pending`. A process crash loses pending sends; only the draft text survives if it was saved. |
| Crash report / panic hook | Missing | no `std::panic::set_hook`; diagnostics is opt-in and off by default | A crash leaves no report unless the owner had enabled logging. |
| Safe mode | Missing | no `--safe-mode`, no startup gating of extensions/themes/custom font/GPU | A bad theme or plugin can only be escaped with `Ctrl+Shift+F12` (theme reset, `extensions_ui.rs:3853`) or manual data deletion. |
| Config backup / restore | Missing | no settings export/import; only theme packages export | No full backup of preferences, keybinds, themes, or extension grants. |
| Corrupt-store handling | Missing | `crates/local-store/src/lib.rs:309-318` maps every `rusqlite::Error` to `Unavailable`; `apps/desktop/src/cache.rs:353-363` retries once a second forever; `main.rs:520-526` silently falls back to defaults | No `integrity_check`, no quarantine/rename, no “reset local data” action. A corrupt DB presents as permanently failing reads/saves and default settings, with no explanation. |
| Store migration | Exists | schema migrations throughout `local-store/src/lib.rs:415-760`; `Incompatible` for newer schema | Forward migration is solid; recovery from damaged pages is not. |
| Updater interruption recovery | Exists | `apps/desktop/src/updater_install.rs:286`, backup/restore shell at `:947-960`, `:984-1000` | Separate from app-data corruption. |

**Effort to spec: M.** Concrete work: `PRAGMA quick_check`/`integrity_check` with bounded time;
quarantine `client.sqlite3` to a timestamped sibling and start fresh with a visible one-time
notice; a “Back up settings” export (JSON, no secrets) and restore; `--safe-mode` that skips
themes, extensions, custom font, and saved GPU/API choice; a panic hook that writes a bounded
crash marker.

---

## Area 11 — Updater: mechanism, channels, signature verification, packaging

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Update check | Exists | `apps/desktop/src/updater.rs:21-31`, `:720-742` | GitHub Releases API, hourly check, bounded metadata, trusted-host allowlist at `:465-480`. |
| Channels | Exists (Stable/Nightly) | `updater.rs:558-563`; UI `crates/ui/src/updates.rs:239-250` | Stable excludes prereleases; Nightly requires `nightly.*` prerelease. `Dev` exists as a compile-time build badge (`design.rs:2344-2348`), not an update channel. |
| Integrity | Exists | `updater.rs:774-804` (SHA-256 checksum file), `:925-930` (length + digest) | Download is hashed and length-checked before install. Checksums come from the same GitHub release over TLS. |
| macOS code signature | Exists | `updater_install.rs:740-790` | `codesign --verify --deep --strict`, TeamIdentifier and signing-identifier match, then `spctl --assess`. The signing identifier is hardcoded to `cz.viceverse.serein`, so a rebranded build fails this check until changed. |
| Windows signature | Missing | no Authenticode/WinVerifyTrust check in `updater_install`; release workflow has no `signtool` | Windows installers and the app executable are unsigned. |
| Independent update signature | Missing | no minisign/ed25519 manifest; SHA-256 is the only artifact authentication | A compromised GitHub release or account can serve a valid checksum for a malicious package. |
| Delta updates | Exists | `apps/desktop/src/updater_delta.rs:1-35` (zsync 0.6 block reuse), `updater.rs:829` | Bounded control file, no URLs from the control file. |
| Installers | Exists | `packaging/windows/installer.nsi`; `packaging/appimage`; `packaging/macos/sign-release.sh` | NSIS per-user, AppImage self-update, macOS zip. |
| Rollback | Partial | staged backup in `updater_install.rs:947-1000`; interrupted-update message at `:286` | Backup is for the update transaction, not a user-visible “roll back to previous version”. |

**Effort to spec: S/M.** Add an Ed25519/minisign signature over the release manifest and verify
it with an embedded public key; add Windows Authenticode verification (and signing in CI, which
needs a certificate). Channels are done. For the personal Melon build, `MELON_BRANDING_AUDIT.md`
§3 recommends disabling the Serein update source entirely; a distributed Melon build must instead
repoint it and add the signature layer.

**External blocker:** an Apple Developer ID + notarization credentials and a Windows code-signing
certificate are organizational, not code.

---

## Area 12 — Settings organization and search

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Page organization | Exists | `crates/ui/src/settings.rs:19-80` | 16 pages in 3 sections: Account, Profile, Messaging Permissions, Storage / Appearance, Chat, Notifications, Voice, Keybinds, Activity, Language & Time, General, Network, Updates / Themes, Extensions. |
| Signed-out pages | Exists | `settings.rs:82-96` | Only Appearance, Language & Time, General, Network, Updates are offered before login. |
| Page search | Exists | `settings.rs:148-200` (keywords), `:723-754` (field) | Matches page label, description, and a hardcoded English keyword blob; auto-jumps to the first match. |
| Per-setting search | Missing | search only filters `Page` entries | A query like “push to talk” jumps to Voice but does not highlight or filter the control. There is no control registry. |
| Deep links / sub-tabs | Partial | notification and messaging-permission sub-tabs at `settings.rs:670-710`; `jump` fields | Only two pages expose sub-navigation. |
| Advanced / developer / performance / accessibility pages | Missing | `Page` enum has none | No place for safe mode, dashboard, accessibility, backups, or extension dev tools. |
| Search localization | Partial | keywords at `settings.rs:151-190` are English literals | Non-English users can only match translated labels/descriptions, not the synonym list. |
| Narrow-window UX | Exists | page picker noted at `settings.rs:44-46` | Sidebar becomes a picker; content scrolling handled. |

**Effort to spec: S** for new pages, **M** for true per-setting search (a metadata registry for
each row: key, page, keywords, anchor; then filter/highlight). **L** only if the spec wants
search across every control and every language with synonyms.

---

## Area 13 — macOS packaging: `cargo xtask package`, bundle id, icon, notarization

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| `cargo xtask package` | Exists | `tools/xtask/src/main.rs:274-340` | Release build with `--no-default-features`, `dist/`, macOS `.app` layout, Linux packages, Windows payload. |
| Info.plist | Exists | `packaging/macos/Info.plist:1-22` | `CFBundleIdentifier = cz.viceverse.serein`, executable `serein`, usage strings for mic/screen/camera. |
| Icon | Exists | `packaging/macos/compile-icon.sh`; `packaging/macos/Serein.icon`, `Serein.icns`; copied at `xtask:365-378` | Icon Composer source + icns; `dist/Serein.app`. |
| Signing | Exists (ad-hoc or Developer ID) | `xtask:450-466` | `SEREIN_SIGNING_IDENTITY` or `-` ad-hoc; verifies after signing. No notarization in xtask. |
| Notarization hook | Exists (CI script) | `packaging/macos/sign-release.sh:60-73` | `codesign --options runtime`, `notarytool store-credentials`, submit, staple, verify. Invoked by `.github/workflows/release.yml:125-137`. |
| Bundle naming | Serein-specific | `Casks/serein.rb`, `packaging/macos/Info.plist`, `xtask:307-340` | Product name, app bundle name, executable name, cask, and artifact names are all Serein. |
| DMG | Missing | release creates a zip (`release.yml:137`) | No `.dmg`. |
| Universal binary | Partial | README says Apple Silicon; `platform-support.md` lists arm64 evidence | No universal2 build. |

**Effort to spec: S** for a new icon and product name in the bundle, **M** for a new bundle id +
keychain/data-directory migration, **S** for a DMG step and a `--notarize` flag that calls the
existing script.

**Blocker:** changing `CFBundleIdentifier` changes TCC permission identity (mic/screen/camera
prompts reset) and, unless migrated, orphans keychain entries and the data directory.

---

## Area 14 — Localization / i18n requirements for new UI

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Fluent catalogs | Exists | `crates/ui/locales/*/main.ftl` (15 catalogs including en-US): cs, de, en-US, es, fr, it, ja, ko, pl, pt-BR, ru, tr, vi, zh-CN, zh-TW; `crates/ui/src/i18n.rs:49-67` | 2,949 English messages; all catalogs contain roughly the same key count. |
| Formatting enforcement | Exists | `crates/ui/src/i18n.rs:562-620` (`every_catalog_formats_every_english_message_without_fallback`) | Fails if a catalog cannot format an English message with counts 0/1/2/5/100. |
| Count / argument support | Exists | `i18n.rs:131-180` | `translate`, `translate_args`, `translate_count`, Fluent select expressions. |
| RTL infrastructure | Partial | `crates/ui/src/rtl.rs`; `docs/design.md` notes bidi unverified | Layout mirroring exists in places; full BiDi editing is unverified. |
| New-UI rule | Process requirement | `AGENTS.md` Localization section | Every new key must be added and translated in all 15 catalogs in the same change. This is a real cost per feature, not optional. |
| Desktop-layer strings | Partial | e.g. `apps/desktop/src/voice.rs:104`, `:378`, `:538-560`; `sign_in.rs:733-756`; `main.rs:8087` | Many status/error strings are English literals outside Fluent. A full localization pass is needed for any Melon-branded UI. |
| Theme/extension UI strings | Partial | `crates/ui/src/extensions_ui.rs:2141` (“Create theme”), `:2155` (“More”); `theme_editor.rs` has several literals | Newer management surfaces are not fully translated. |
| Settings search synonyms | Partial | `settings.rs:151-190` English only | Search quality drops in every non-English locale. |
| IME / BiDi | Unverified | README feature matrix “Partial”; `docs/design.md:216` | No evidence of full IME or bidirectional editing testing. |

**Effort to spec: S per feature** (add keys, translate 15 catalogs, run i18n test); **M** for a
full sweep of hardcoded desktop/status/theme strings. A Melon rebrand that rewrites copy
multiplies this across 840 Serein string occurrences in the catalogs.

---

## Area 15 — Testing infrastructure, commands, demo mode

| Capability | Status | Evidence | What is actually there / what is missing |
|---|---|---|---|
| Workspace check | Exists | `tools/xtask/src/main.rs:516-534`; alias in `.cargo/config.toml` | `cargo xtask check` = `fmt --check`, `clippy -D warnings`, `test --workspace`, `check -p serein --no-default-features`, policy scan. |
| CI | Exists | `.github/workflows/ci.yml:50-51`, extension tests at `:102-104`, packaging at `:68` | Linux/macOS/Windows jobs; extension sandbox/contract/SDK tests; `cargo xtask package`. |
| Demo mode | Exists | `apps/desktop/Cargo.toml:13` (`demo` feature); `main.rs:396`; dozens of `--demo-*` scenarios | Synthetic state, offline fixtures, screenshots, deterministic startup, scenario checks. |
| Fixtures | Exists | `crates/test-support` (3,159 lines); `apps/desktop/tests/fixtures` | Synthetic messages, guilds, users, voice, components, extensions, themes. |
| Auth harness | Exists | `tests/login-handoff.cjs`; README commands list `node tests/login-handoff.cjs` | Node harness for the login bridge. |
| Extension tests | Exists | `crates/extensions/tests` (3,599 lines) | Sandbox, SDK, app contract, placement. |
| Policy/license/fuzz | Exists | `xtask` `policy`, `licenses`, `fuzz`; `deny.toml`; `fuzz/` | Source policy scans, license bundle, fuzz targets. |
| UI screenshot regression | Missing | screenshots are manual evidence under `docs/pr-evidence` | No golden-image or layout regression test. |
| Live Discord E2E | Missing by policy | `AGENTS.md`: live tests need the owner’s explicit developer-session gate; PR automation does not authorize messages, calls or microphone use | Correct for safety; means protocol claims stay unverified. |
| Test execution in this audit | Not run | — | No tests were run for this report. |

**Effort to spec: S** to add a performance/UI test lane if required. The harness is strong.

---

## Prioritized phase plan

### Phase 0 — Foundation (before branding or feature work)

1. **Freeze and baseline.** Commit or stash the dirty application files (check
   `git status --short`); record `cargo xtask check` and `cargo xtask package` results on a clean
   tree.
2. **Adopt or revise the proposed Melon identity.** `MELON_BRANDING_AUDIT.md` §3 proposes
   `shop.melondev.melondiscord`, `Melon Discord.app`, `melon-discord` data directory, the same
   bundle id for the keychain service and AUMID, and a separate startup/single-instance id.
   Confirm it, then write the constants into one `identity` module rather than 65 scattered
   literals.
3. **Write the migration map** for anything persisted: keychain service/account names, SQLite
   path, window/app data path, Discord device file, extension scopes. The branding audit
   recommends a clean break (separate keychain + data directory, one re-login, optional manual
   history copy) rather than cross-app migration. Confirm that tradeoff explicitly.
4. **Decide account model:** serial switch (today) vs concurrent sessions. If concurrent,
   prototype two `State`+`Connection` instances before UI work; this determines the refactor.

**Exit:** clean build/test baseline, identity constants agreed, migration plan reviewed,
account architecture decision recorded.

### Phase 1 — Auth and branding

1. Apply the new name/mark to loading, sign-in, title bar, settings, tray, installer, bundle,
   notification text, and all 15 locales.
2. Choose the primary sign-in surface. The current working tree promotes hosted webview above
   the native form; the baseline only offered it under “More”. Make that a deliberate product
   decision, keep the other two paths reachable, and remove the `SEREIN_WEB_LOGIN_TEST` /
   webview-size debug instrumentation.
3. Localize the native form, MFA, QR, captcha, and credential status strings.
4. Re-run the auth harness and a real owner-controlled login test.

**Exit:** a Melon-branded app that signs in through the chosen path on macOS, with no Serein
identifier visible in UI or bundle metadata.

### Phase 2 — UI, themes, accessibility

1. Add a global **Reduce motion** setting (set `animation_time=0`, skip GIF/avatar/profile-effect
   playback, suppress hover transitions) and an Accessibility settings page.
2. Expand the theme model only where the spec requires it; keep the 18-token core. Add a
   **CSS variable importer** with a mapping table and an explicit unsupported-feature report.
3. Add per-control radius/density if the spec demands user editing outside themes.
4. Add the missing localization sweep and true per-setting settings search.
5. Rebrand the theme editor/shop strings and catalog URL.

**Exit:** themes can be imported from Melon packages and (colors-only) CSS variables; reduced
motion and accessibility controls work without a theme; all new UI is translated.

### Phase 3 — Plugins

1. **Choose the parity strategy first** using `PLUGIN_COMPATIBILITY.md`: JS/DOM compatibility
   runtime, native port program for the 289 not-started plugins, or a documented Wasm-only
   subset. This decision gates the rest of the phase.
2. Add optional dependency metadata to the manifest (`id`, version range, optional), resolve at
   install/enable, order activation, block uninstall while dependents are enabled.
3. Add an in-app developer panel: load from path, show last invocation input/output class,
   fuel/time, storage, errors; hot reload.
4. Add sandbox/lifecycle tests for dependency cycles, missing deps, version mismatch, uninstall
   guards.
5. Revisit the parity decision after the first slice; do not expand the runtime speculatively.

**Exit:** a recorded parity decision, dependency metadata working in the Wasm path, and a
developer loop that does not require repackaging the host.

### Phase 4 — Integrations

1. **Spotify:** verify the Discord-issued token scope; add play/pause/next/previous/seek/volume
   and a compact player card. If the scope is absent, implement Spotify PKCE OAuth and store
   its refresh token in the OS credential store. Do not promise local streaming.
2. **macOS permissions:** preflight mic/camera/screen status, deep-link to the exact Privacy
   pane, and show status in Voice settings and first-run setup.
3. **Linux gaps** if in scope: dock badge, launch at login.
4. **Concurrent accounts** if chosen in Phase 0: implement per-account sessions and a unified
   unread/notification model. This is the largest item in the plan.

**Exit:** Spotify controls work or are explicitly descoped; permissions are self-service; the
account model matches the Phase 0 decision.

### Phase 5 — Performance, recovery, packaging

1. Extract `FrameMetrics`, add a Settings > Performance page with FPS/frame-time, memory,
   cache usage, gateway latency, and CPU/RSS sampling.
2. Add corrupt-store quarantine + “reset local data”, config export/import, and `--safe-mode`.
3. Add Ed25519/minisign update signatures and Windows Authenticode verification; sign Windows
   release artifacts.
4. Add a DMG step and a `cargo xtask package --notarize` path around the existing script.
5. If not already done in Phase 1, finalize bundle id/icon and run a signed+notarized release.

**Exit:** a signed, notarized Melon build with a working recovery path and an in-app performance
view.

---

## Architectural blockers and large work

1. **Concurrent multi-account sessions.** `client-core::State`, `Connection`, `session-cache`,
   and the `Desktop` root are single-account. Fast switching exists; simultaneous accounts do
   not. This is an **L** refactor with broad blast radius (gateway, notifications, voice,
   extension grants).
2. **Rebranding persisted identity.** 65 occurrences of `cz.viceverse.serein` and 88 of
   `ViceVerse-cz` across code/packaging; 339 `Serein` occurrences in Rust and 840 in Fluent
   catalogs. The updater also hardcodes the release repository URL (`updater.rs:695`) and the
   macOS signing identifier (`updater_install.rs:780`), so both must change for Melon builds.
   The mechanical rename is easy; the keychain/data-directory migration is the risk. Changing
   the bundle id resets macOS TCC permissions.
3. **CSS theme fidelity.** A DOM-oriented CSS theme cannot be faithfully rendered by a fixed
   18-token egui palette. Only a variable-mapping importer is realistic. Do not schedule
   “import any Vencord theme” as a normal feature.
4. **Plugin compatibility, not just dependencies.** The Wasm ABI is stateless, import-free,
   one-shot, while the sibling inventory’s 375 Vencord/Equicord plugins assume JavaScript and
   DOM patching (only 20 have an equivalent, 289 are not started). Dependencies between plugins
   are a new resolver + lifecycle subsystem; running the existing plugin corpus is a separate
   JS/DOM runtime or a 289-plugin native port program. **L/XL.**
5. **Spotify playback.** The existing path only reads playback through Discord’s unofficial
   linked-account token. Control depends on a scope that is explicitly documented as
   live-unverified; fallback OAuth is a separate integration.
6. **Per-setting settings search.** The settings system is page-level, with hardcoded keyword
   blobs. Real search needs a control metadata registry across 16 pages and 15 locales.
7. **Corrupt-store recovery.** Storage opens before the UI; a damaged DB currently degrades
   silently into defaults plus a permanent retry loop. Recovery needs a pre-UI decision and a
   visible post-start notice.
8. **External signing material.** Notarization and Windows Authenticode need Apple/Windows
   certificates. Code hooks exist for macOS; the credentials and Windows signing do not.

---

## Evidence index

- Account roster / switch: `crates/model/src/lib.rs:205-271`; `crates/local-store/src/lib.rs:645-658`, `:1743-1830`; `crates/platform/src/lib.rs:308-321`; `apps/desktop/src/credentials.rs:13-31`; `apps/desktop/src/main.rs:8016-8035`; `apps/desktop/src/sign_in.rs:293-345`; `crates/ui/src/account_menu.rs:314-490`.
- Sign-in: `apps/desktop/src/native_login.rs:802-1260`; `apps/desktop/src/sign_in.rs:659-756`, `:1112-1224`; `crates/discord-api/src/login.rs`; `crates/discord-gateway/src/remote_auth.rs:17`; `docs/authentication.md:98-154`.
- Themes: `crates/ui/src/design.rs:82-140`, `:219-260`, `:339-400`, `:409-510`, `:830`, `:1232-1345`; `crates/ui/src/theme_editor.rs:175-230`, `:457-1020`; `crates/extensions/src/lib.rs:366-384`, `:470-510`; `docs/theme-api.md`.
- Extensions: `crates/extensions/Cargo.toml:12`; `crates/extensions/src/runtime.rs:7-80`; `crates/extensions/src/lib.rs:95-190`, `:366-384`, `:973-980`; `apps/desktop/src/extensions.rs:25`, `:1014-1086`, `:1167-1205`, `:1345`, `:1493`; `crates/ui/src/extensions_ui.rs`; `docs/extensions.md`.
- Motion / transparency: `crates/ui/src/design.rs:406-437`, `:2532-2540`; `crates/platform/src/window_effects/*`; `crates/model/src/reading_preferences.rs:45`; `crates/ui/src/avatars/cosmetics.rs:319-350`; `Cargo.toml:25`.
- Voice: `crates/discord-voice/src/`; `crates/discord-voice/src/audio/permission_macos.rs:7-35`; `crates/discord-voice/src/screen/capture_macos.rs:31-46`; `crates/discord-voice/src/camera.rs:644-670`; `crates/ui/src/voice.rs:163-245`, `:2947-3030`; `docs/voice.md`.
- Spotify: `apps/desktop/src/spotify.rs:1-80`; `crates/discord-api/src/spotify.rs:1-140`.
- Notifications / startup / menus: `crates/platform/src/notifications.rs:95-300`, `:431-447`; `crates/platform/src/badge.rs:1-20`; `apps/desktop/src/notification_runtime.rs:147-190`; `apps/desktop/src/notification_sounds.rs`; `crates/ui/src/server_notifications.rs`; `crates/platform/src/startup.rs:11-28`; `crates/platform/src/app_menu.rs`; `crates/platform/src/tray.rs`.
- Performance: `apps/desktop/src/main.rs:892-1005`; `crates/ui/src/memory.rs:68`; `crates/diagnostics/src/lib.rs:1-45`; `crates/model/src/cache_preferences.rs:6-10`; `tools/replay-bench/src/main.rs`; `docs/performance.md`.
- Recovery / storage: `crates/local-store/src/lib.rs:309-318`, `:403-440`, `:596-640`; `apps/desktop/src/cache.rs:353-363`; `apps/desktop/src/main.rs:520-526`, `:1503-1518`; `apps/desktop/src/updater_install.rs:286`, `:947-1000`.
- Updater / packaging: `apps/desktop/src/updater.rs:21-31`, `:558-563`, `:774-804`; `apps/desktop/src/updater_delta.rs`; `apps/desktop/src/updater_install.rs:740-790`; `tools/xtask/src/main.rs:274-340`, `:450-497`, `:516-534`; `packaging/macos/Info.plist`; `packaging/macos/sign-release.sh:60-73`; `.github/workflows/release.yml:125-137`.
- Settings / i18n / tests: `crates/ui/src/settings.rs:19-80`, `:148-200`, `:723-754`; `crates/ui/src/i18n.rs:49-67`, `:562-620`; `crates/ui/locales`; `apps/desktop/Cargo.toml:13`; `apps/desktop/src/main.rs:396`; `.github/workflows/ci.yml:50-104`.

---

## Top 10 highest-impact next actions

1. **Adopt or revise the proposed Melon identity** (`MELON_BRANDING_AUDIT.md` §3: bundle id,
   keychain service, data dir, AppUserModelID, updater/catalog URLs) and write the migration
   checklist before touching strings.
2. **Clean the working tree:** land or remove the uncommitted webview debug edits (check
   `git status --short`); then decide whether the hosted webview or the native form is the
   primary sign-in path.
3. **Decide serial vs concurrent accounts.** If concurrent, prototype two sessions now; if
   serial, document the limitation and polish the switcher.
4. **Add corrupt-store quarantine and a “Reset local data” action.** This is the highest-value
   reliability fix and is small compared with the rest.
5. **Add `--safe-mode` plus a config export/import.** Together with (4), this removes the
   “delete the data folder” support burden.
6. **Ship a global Reduce Motion setting and an Accessibility page.** Low effort, immediately
   visible, and required by any credible desktop client spec.
7. **Add the Settings > Performance dashboard** by extracting `FrameMetrics` and feeding it
   `memory_report`, cache usage, and gateway stats; add CPU/RSS sampling.
8. **Implement the CSS-variable theme importer** with a strict mapping table and unsupported
   report, then expand tokens only where the spec proves necessary.
9. **Decide the plugin parity strategy before building more plugin plumbing:** JS/DOM
   compatibility runtime, 289 native ports, or a documented Wasm-only subset. Only then add
   dependency metadata and an in-app developer panel. Do not schedule “Vencord plugin support”
   as a manifest feature; it is a runtime project.
10. **Verify Spotify token scope and either ship playback controls or start the PKCE OAuth
    work**; do not build UI on an unverified scope.
