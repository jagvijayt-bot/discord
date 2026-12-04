# Melon Discord — progress

**Updated:** 2026-12-04
Status values are deliberately strict: `Verified` means the real app was exercised.

| Area | Status | Evidence |
|---|---|---|
| Upstream import | Verified | git baseline `d7e2ce9`; source builds |
| Debug build | Verified | `target/debug/serein` links and launches |
| Demo mode | Verified | `--demo` window rendered; GPU adapter Apple M1 (Metal) |
| Web login page | Verified | WKWebView loaded `https://discord.com/login`; user screenshot shows Discord's page and MFA dialog |
| Web login host window | Verified | window stays 1120×760 instead of collapsing to 124×154 |
| Web login handoff | Not verified | waiting for a completed Discord MFA step |
| MFA in webview | Blocked (Discord UI) | passkey/security-key path returns "An error occurred"; authenticator path not yet confirmed |
| Native email/password | Existing, unverified live | native form present; MFA and captcha code paths exist |
| QR sign-in | Blocked (Discord) | ticket exchange returns `400` captcha, then `404` code `20042`; external clients report the same |
| Multiple accounts | Existing (serial) | account roster and switching exist; one active gateway at a time |
| Theme engine | Existing | 18-token palette, presets, theme packages, style metrics |
| Theme editor / CSS import | Missing | gap analysis §3 |
| Extension runtime | Existing | sandboxed Wasm, capabilities, catalog, permissions |
| Plugin manager | Partial | catalog/install/consent exist; search/categories/health/dependency checks missing |
| Vencord/Equicord parity | Inventory complete | 375 plugins inventoried; 20 existing equivalents |
| Voice/video | Existing, unverified on this build | code paths and docs present |
| Spotify | Presence only | playback controls need a verified token scope |
| Notifications | Existing, unverified | native notification path and settings exist |
| Performance dashboard | Missing | gap analysis §9 |
| Safe mode / recovery | Missing | gap analysis §10 |
| Melon branding | Not applied | audit and icon candidates ready |
| Packaging | Not started | upstream `cargo xtask package` unchanged |
| Full test suite | Not run | only focused builds and live UI observations so far |

## Working tree

Login work is uncommitted until a live sign-in is confirmed:

- `apps/desktop/src/main.rs`
- `apps/desktop/src/native_login.rs`
- `apps/desktop/src/sign_in.rs`
- `crates/discord-api/src/login.rs`
- `crates/discord-gateway/src/remote_auth.rs`
- `crates/platform/src/lib.rs`

New documentation and inventories are untracked. The temporary webview diagnostics and the
`SEREIN_WEB_LOGIN_TEST` auto-open hook must be removed before the auth commit.
