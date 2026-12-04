# Melon Discord — development plan

**Updated:** 2026-12-04
**Base:** Serein (`ViceVerse-cz/Serein`, commit `42d7fc7`)
**Target:** personal macOS Apple Silicon build

## 1. Product decision

Melon Discord is a private, native macOS fork of Serein. The Rust/egui/wgpu core, Discord
transports, voice stack, local store and Wasm extension runtime stay. We improve the product
in place instead of rewriting it or introducing Electron.

## 2. Baseline (measured)

| Item | Value |
|---|---|
| Machine | Apple M1, 8 GB unified memory, macOS 26.6.2, arm64 |
| Rust | toolchain pinned by `rust-toolchain.toml`: 1.100.1 |
| Xcode | Command Line Tools only (`/Library/Developer/CommandLineTools`) |
| Debug build | succeeds with the Swift library-path workaround in `TEST_REPORT.md` |
| Demo launch | `./target/debug/serein --demo` renders and stays running |
| Live sign-in | Discord web login page loads; MFA step under test |
| Upstream baseline commit | `d7e2ce9 chore: import Serein upstream baseline` |

## 3. Constraints

- One active account connection at a time unless `client-core` is refactored. Switching accounts
  is a full teardown and reconnect.
- Serein extensions are sandboxed, stateless, one-shot Wasm modules with no network or DOM.
  Vencord/Equicord JavaScript plugins cannot be loaded directly; their behavior must be
  reimplemented natively or as bounded extensions.
- Vencord and Equicord are GPL-3.0. Do not copy their source into this MIT/Apache tree.
  Reimplement behavior from observation and documentation.
- The upstream updater must be disabled or repointed before the bundle identifier changes.
- No credentials, tokens or private messages in logs, screenshots, fixtures or reports.

## 4. Phases

### Phase 0 — Foundation (in progress)

- [x] Import upstream, create git baseline.
- [x] Build and launch demo mode.
- [x] Write plugin inventory (Vencord + Equicord).
- [x] Write branding audit and generate 1024 px icon candidates.
- [x] Write gap analysis against the Melon specification.
- [ ] Commit the auth work after live sign-in is confirmed.
- [ ] Restore a single, documented build command (`cargo build` without ad-hoc flags).

### Phase 1 — Auth and identity

- [x] Make Discord's hosted web login the primary sign-in control.
- [x] Fix the webview shrinking the host window to 124×154.
- [ ] Complete a live sign-in through the webview (MFA step).
- [ ] Add a clear fallback when Discord rejects a QR ticket with code 20042.
- [ ] Apply Melon identity: bundle id, app name, data dir, keychain service, single-instance id.
- [ ] Replace Serein branding with the Melon mark, icon and user-facing strings.
- [ ] Disable or repoint the upstream updater.

### Phase 2 — Interface, themes, accessibility

- [ ] Melon Dark, AMOLED, Midnight, Graphite, Classic Discord, Frosted Dark, Minimal Light presets.
- [ ] Theme editor: colors, radius, spacing, typography, background image/opacity, blur.
- [ ] Theme import/export with a versioned native format.
- [ ] Discord CSS-variable importer with an explicit unsupported-feature report.
- [ ] Animation presets (Disabled, Minimal, Balanced, Smooth) and reduced-motion support.
- [ ] Accessibility page.

### Phase 3 — Plugins

- [ ] Decide parity strategy: native ports vs Wasm-only subset. Recommendation: native for core
      behavior, Wasm for user-authored tools.
- [ ] Plugin manager search, categories, health, dependency/conflict checks and error logs.
- [ ] Implement the high-value native features from `PLUGIN_COMPATIBILITY.md`.
- [ ] Plugin developer tools: console, event inspector, reload, synthetic fixtures.

### Phase 4 — Integrations

- [ ] Spotify playback controls, pending a verified token scope; presence already exists.
- [ ] Translation with explicit consent and provider choice.
- [ ] Notification per-server/per-channel options and quiet mode.
- [ ] Menu-bar and dock polish.

### Phase 5 — Performance, recovery, packaging

- [ ] Performance dashboard and presets.
- [ ] Safe mode, config backups, corrupt-store quarantine, reset action.
- [ ] Melon updater channel with signature/integrity checks.
- [ ] `dist/Melon Discord.app` and `dist/Melon-Discord-macOS-ARM64.zip`.
- [ ] Full `cargo xtask check` and packaging verification.

## 5. Verification rules

- A feature is complete only when the real app was exercised and the result observed.
- Every phase leaves the app buildable.
- Each phase ends with a focused test run and a git checkpoint.
- Unsupported features get a specific technical reason in `KNOWN_ISSUES.md`, not a placeholder.

## 6. Evidence

- `PLUGIN_INVENTORY.json` — every discovered Vencord/Equicord plugin with status.
- `PLUGIN_COMPATIBILITY.md` — counts and native approaches.
- `docs/melon/MELON_BRANDING_AUDIT.md` — exact rename table and icon provenance.
- `docs/melon/MELON_GAP_ANALYSIS.md` — existing implementation vs specification.
- `TEST_REPORT.md` — what was actually run.
- `KNOWN_ISSUES.md` — open problems and workarounds.
