# Plugin API

Melon Discord uses Serein's extension SDK. Third-party code is compiled to WebAssembly and runs
in a sandboxed, stateless host. There is no DOM, no arbitrary network access and no credential
access. Authoritative references:

- [`docs/extension-sdk-overview.md`](docs/extension-sdk-overview.md)
- [`docs/extension-sdk-reference.md`](docs/extension-sdk-reference.md)
- [`docs/extension-sdk-actions.md`](docs/extension-sdk-actions.md)
- [`docs/extension-sdk-troubleshooting.md`](docs/extension-sdk-troubleshooting.md)
- [`docs/extensions.md`](docs/extensions.md)
- Starter and examples: `examples/extensions/`, `extensions/sdk/`

## Runtime contract

| Item | Contract |
|---|---|
| ABI | `api_version: 1` (Wasm buffer + JSON) |
| Lifecycle | manifest validation → capability grant → fresh instance per invocation → one JSON result → instance discarded |
| Persistence | one bounded value through the separately granted `storage` capability |
| Network | no network API |
| Filesystem | no filesystem API |
| Credentials | no credential access |
| UI | native panels and controls; no arbitrary drawing |
| Effects | validated proposals; the user must press **Apply** for app-changing actions |
| Events | bounded app/message event snapshots, not live objects |

## Capability groups

Read capabilities include `app_context`, `timeline`, `message_content`, `message_details`,
`channel_metadata`, `member_details`, `deleted_messages`, `app_events`, and `storage`.

Action capabilities include `composer`, `navigation`, `external_navigation`, `local_settings`,
`notification_settings`, `appearance`, `rich_presence`, `local_notices`, and the write/control
families (`channel_control`, `server_control`, `role_control`, `moderation_control`,
`account_control`, `relationship_control`, `audio_settings`, `voice_connect`, `camera_control`,
`media_control`). The exact list and consent rules are in `docs/extensions.md`.

## What plugins cannot do

- Patch or inject into Discord's web client: Serein is not the web client.
- Read credentials, raw gateway payloads or another account's data.
- Make arbitrary HTTP requests or open arbitrary URLs without an approved capability and a
  reviewed destination.
- Run native code, install binaries, or persist a background process.
- Change paid entitlements, bypass Discord permissions, rate limits or safety controls.

## Authoring

1. Write a Rust handler against `extensions/sdk`.
2. Build to `wasm32-unknown-unknown`.
3. Package the manifest and Wasm bytes as a `.serein-extension` JSON file.
4. Test through **Settings → Extensions → Import** with a synthetic `--demo` account.
5. Keep the source and license public; catalog entries are reviewed and hash-pinned.

Package IDs are normalized to ASCII lowercase. Updates are manual and require fresh capability
consent. Installed plugin grants and data belong to the signed-in account and are cleared on
logout.

## Versioning

The host rejects unknown manifest fields and unsupported ABI versions. New capabilities are
additive and marked **Preview** until released. A plugin must not assume a capability is granted
because the host supports it.
