# Known issues

## Melon Discord 1.3.0

### KI-011 — Voice message speed-up changes pitch

The 1.5× / 2× voice-message playback rates resample faster (chipmunk-style pitch change), not a
pitch-preserving time-stretch. A WSOLA/granular shifter would be a separate change in the same
output loop (`apps/desktop/src/audio/streaming.rs`).

### KI-012 — Message-menu Copy can grab stale text with a collapsed selection

A plain click on message text leaves egui's *collapsed* label selection; the menu's Copy row
(decided once at menu-open) can copy that cached text even though nothing is visibly selected.
Upstream Serein #1366/#1394 fixes this with a settled-text snapshot at menu-open time plus an
egui change; the 1.3.0 fix stopped the row from moving under the click but did not port that
snapshot.

### KI-013 — Spotify control platform limits

Windows GSMTC has no per-session volume, so the volume slider is a no-op there. macOS reports
repeat as a single boolean, so "repeat one" cannot be represented (it enables repeat-all).

### KI-014 — Backgrounds need window transparency

A custom or bundled background draws through Liquid Glass / window transparency. With both off,
surfaces are opaque and the picture stays hidden; Settings → Appearance shows a hint saying so.

## Windows x64

### KI-W01 — Unsigned executable and Smart App Control

The local build is not code-signed. Windows SmartScreen may warn on first launch, and Smart App
Control can block unsigned build scripts and unsigned executables. The build machine needs Smart
App Control off while compiling; the final binary still carries no publisher signature.

### KI-W02 — GNU runtime DLLs must stay beside the executable

A GNU-toolchain build imports `WebView2Loader.dll`, `libstdc++-6.dll`, `libgcc_s_seh-1.dll` and
`libwinpthread-1.dll`. Missing any of them makes the process exit before it creates a window.
The Windows payload and the NSIS installer include all four.

### KI-W03 — WebView2 Runtime is required for the hosted login window

The temporary Discord login page uses Microsoft Edge WebView2. Windows 11 includes it; Windows
10 may need the Evergreen Runtime from Microsoft. The rest of the native client does not use
WebView2.

### KI-W04 — Full live sign-in not completed here

The Windows smoke test verifies the process, native window, and the opening of the temporary
Discord login window. It does not claim a completed account sign-in or live voice call.

## Earlier macOS issues

## KI-001 — Discord rejects the QR ticket after captcha (code 20042)

- **Symptom:** scan QR, approve on phone, solve hCaptcha, then "Discord answered sign-in with
  HTTP 404."
- **Evidence:** `[qr-exchange] status=400 code=None` followed by
  `[qr-exchange] status=404 code=Some(20042)`.
- **Meaning:** code `20042` is Discord's "Invalid remote authentication ticket".
- **External corroboration:** yapfast issue #281 (2026-11-18) reports the same sequence after
  hCaptcha; another Discord client documents that when Discord rejects the ticket with `20042`,
  the user must start again with a new QR code.
- **Status:** open, Discord-side rejection of the ticket. The QR fingerprint is now sent on the
  exchange (it was previously the login-page fingerprint), but this did not clear `20042`.
- **Workaround:** use the hosted web login (primary button) or native email/password.

## KI-002 — Discord MFA fails in the embedded WKWebView

- **Symptom:** the hosted login reaches Discord's MFA dialog; choosing the passkey/security-key
  path shows "An error occurred. Please try again."
- **Cause:** the embedded webview is not a passkey-capable browser context for Discord's flow.
- **Workaround under test:** choose **Verify with something else** and use an authenticator app
  code; or use the native email/password form, which has its own TOTP step.
- **Status:** open.

## KI-003 — Host window collapsed when the webview opened

- **Symptom:** opening the hosted login shrank the app window to roughly 124×154.
- **Cause:** wry's child WKWebView caused the host window to collapse to its minimum during
  creation.
- **Fix:** the pre-open inner size is restored with `request_inner_size`; later frames keep the
  webview bounds in sync.
- **Status:** fixed and observed at 1120×760 in the user's screenshot. The workaround is not yet
  upstream-quality; revisit if it regresses.

## KI-004 — Build needs an explicit Swift library search path

- **Status:** **resolved in 1.2.0.** `crates/discord-voice/build.rs` and `apps/desktop/build.rs`
  now auto-discover Command Line Tools and Xcode Swift compatibility library directories so
  `cargo build` and `cargo xtask package` work without a custom `~/.cargo/config.toml`.

## KI-005 — Upstream updater can overwrite the Melon app

- **Status:** **resolved.** The in-app updater targets `Melondevv/Melon-Discord` releases,
  compares owner/repo case-insensitively, verifies macOS `.zip` and Windows `.zip` layouts,
  and never pulls upstream Serein releases.

## KI-006 — Branding is still Serein

- **Status:** **resolved.** App name, bundle ID (`shop.melondev.melondiscord`), macOS `.icns` /
  `.dmg` installer artwork, Windows icon/NSIS installer, and network `User-Agent` (`MelonDiscord/`)
  are all Melon Discord branded.

## KI-007 — Vencord/Equicord plugins cannot be loaded as-is

- **Cause:** those plugins patch Discord's JavaScript/DOM. Serein has no DOM or JS runtime;
  extensions are sandboxed Wasm with explicit capabilities.
- **Status:** inventory complete. Each plugin needs a native reimplementation, a Wasm extension,
  or an `Unsupported`/`Excluded` decision.
- **Reference:** `PLUGIN_COMPATIBILITY.md`.

## KI-008 — One active account at a time

- **Cause:** one `client-core::State`, one gateway connection and one active credential.
- **Status:** serial account switching works; simultaneous accounts require a large refactor.

## KI-009 — Corrupt local store degrades silently

- **Status:** **resolved in 1.2.0.** `LocalStore::open_default_recovering` runs
  `PRAGMA quick_check(1)` on startup, moves damaged databases (and `-wal`/`-shm`/`-journal`
  sidecars) into bounded quarantine copies (at most 3 retained), recreates a clean store,
  and displays a localized warning toast without touching Discord credentials.

## KI-010 — Temporary diagnostics in the auth path

- **Status:** **resolved in 1.2.0.** Temporary `[login-webview]` / `[qr-exchange]` hooks and
  `SEREIN_WEB_LOGIN_TEST` are removed from source, and `cargo xtask policy` rejects any
  reintroduction of `SEREIN_WEB_LOGIN_TEST` in `apps/` or `crates/`.
