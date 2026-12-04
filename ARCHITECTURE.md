# Architecture

Melon Discord keeps Serein's workspace. The authoritative crate-level description is
[`docs/architecture.md`](docs/architecture.md); this file records the decisions for the fork.

## Layers

| Concern | Crate / location |
|---|---|
| Application entry, window, CLI | `apps/desktop` |
| UI, widgets, themes | `crates/ui` |
| Client state and reconciliation | `crates/client-core`, `crates/session-cache` |
| Domain model and wire types | `crates/model`, `crates/discord-protocol` |
| REST, gateway, voice | `crates/discord-api`, `crates/discord-gateway`, `crates/discord-voice` |
| Persistence | `crates/local-store` |
| OS integration, keychain, webviews | `crates/platform` |
| Extensions and Wasm host | `crates/extensions` |
| Packaging and checks | `tools/xtask`, `packaging/` |

Rendering is egui on wgpu. No Electron, Chromium runtime or web renderer is used for the client
UI. The only web content is Discord's hosted login/verification page in an ephemeral WKWebView,
and hCaptcha challenges.

## Decisions

1. **Keep the upstream Rust architecture.** No component replacement without a measured reason.
2. **Hosted Discord login is the primary path.** Discord's own page handles password, QR, MFA,
   security keys and consent. The native form remains as a fallback and for users who prefer it.
3. **The native form keeps its own MFA/captcha flow.** It is not removed while the hosted MFA
   step is unreliable in WKWebView.
4. **Extensions stay sandboxed Wasm.** Third-party code gets no DOM, no arbitrary network and no
   credentials. Features that need those are implemented natively.
5. **One active account per process.** Account switching tears down the gateway and state.
   Concurrent accounts are out of scope until the state layer is refactored.
6. **Melon identity is separate from Serein.** New bundle id, data directory, keychain service,
   notification identity and single-instance id allow both apps to coexist.
7. **The upstream updater is disabled before the bundle id changes.** Melon never installs an
   upstream release over itself.

## Data flow

REST/gateway events are normalized in `discord-protocol` and reconciled by `client-core` into a
bounded `State`. `crates/ui` renders that state and emits commands; `apps/desktop` dispatches
them to the transports. Persistence is bounded SQLite through `local-store`. The extension host
receives bounded snapshots and returns validated effects that the user must approve.

## Login flow

1. User chooses Discord's hosted login or the native form.
2. Hosted: `platform::LoginView` opens `https://discord.com/login` in an ephemeral WKWebView,
   strictly limited to Discord and hCaptcha origins, with downloads and popups denied. A
   capability-scoped initialization script hands the session token back once.
3. Native: `discord-api::login` performs the same unauthenticated REST calls as Discord's page;
   `discord-gateway::remote_auth` implements the QR socket. Both use the shared desktop transport
   identity.
4. The token is validated against `GET /users/@me`, then stored in the macOS Keychain.
5. Session restore reads the Keychain and reconnects; logout removes the token and account cache.

## Security boundaries

- Tokens are redacted in memory and never logged.
- The hosted login webview is ephemeral, origin-restricted and denies downloads, popups, file
  pickers and non-Discord navigation.
- Extensions are Wasm with explicit capabilities, byte/item bounds and user-approved effects.
- No telemetry, analytics or background crash uploader.
- Local caches are bounded and account-isolated.

## Open architectural work

- Safe mode and corrupt-store quarantine.
- Performance dashboard.
- CSS-variable theme import (not arbitrary CSS).
- Spotify OAuth scope verification.
- Plugin parity strategy (native ports vs Wasm subset).
