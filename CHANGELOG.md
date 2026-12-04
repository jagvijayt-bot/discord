# Changelog

All notable changes to the Melon Discord fork. Dates are local (2026).

## [Unreleased]

### Added

- Project documentation: `MELON_PLAN.md`, `MELON_PROGRESS.md`, `KNOWN_ISSUES.md`,
  `TEST_REPORT.md`, `PERFORMANCE_REPORT.md`, `ARCHITECTURE.md`.
- Complete Vencord/Equicord inventory (`PLUGIN_INVENTORY.json`,
  `PLUGIN_COMPATIBILITY.md`): 377 deduplicated entries from 546 source directories.
- Melon branding audit and 1024 px icon candidates from the owner's
  `melon-mark.svg` (`docs/melon/`).

### Changed

- Discord's hosted web login is now the primary sign-in control, with the native
  email/password form and QR below it.
- The QR ticket exchange now sends the QR session fingerprint rather than the login-page
  fingerprint.

### Fixed

- Opening the hosted login no longer collapses the host window to roughly 124×154.

### Known issues

- Discord rejects QR tickets with code `20042` after captcha; hosted login is the workaround.
- Discord's passkey MFA path fails inside the embedded WKWebView; authenticator-app TOTP is
  under test.
- Branding, Melon identity and packaging are not applied yet.

## [0.1.0-melon.0] — 2026-12-04

### Added

- Imported Serein upstream (`42d7fc7`) as the project baseline.
- Git baseline commit `d7e2ce9`.
- Local debug build and demo launch on Apple M1.
