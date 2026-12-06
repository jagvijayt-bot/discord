# Security policy

Melon Discord is an unofficial, personal fork of Serein. It is not audited, not code-signed, and
not a supported Discord product. Treat it as experimental software.

## Reporting a vulnerability

**Do not open a public issue for a security problem.**

Use GitHub's private vulnerability reporting:

1. Open <https://github.com/melondevv/discord/security/advisories/new>.
2. Describe the issue, the affected version or commit, and the impact.
3. Include a minimal reproduction against synthetic data if you can.

If the advisory form is unavailable, open an issue that contains no vulnerability details and ask
the maintainer to enable a private channel. Never put tokens, passwords, QR images, MFA codes,
private message content, signed CDN URLs, or raw captures in a public issue, pull request, test
fixture, commit, or CI log.

There is no dedicated security email address. Please do not send reports to a personal address.

## What to expect

This is a volunteer project with no service-level agreement. Reports are read as time allows.
Confirmed issues are fixed on `main` and noted in [CHANGELOG.md](CHANGELOG.md). There is no bug
bounty and no guaranteed embargo window beyond what GitHub private advisories provide.

## Supported versions

| Version | Supported |
| --- | --- |
| Latest release | Fixes land here first |
| `main` | Development branch, may be broken |
| Older releases | Not supported; update to the latest release |

## Scope

In scope:

- Token, credential, and session handling, including the local fallback store
- The extension and plugin sandbox: permission checks, package validation, path escape
- Anything that makes the client send data to a server other than Discord
- Memory-safety and denial-of-service bugs reachable from Discord-supplied data
- Update-path integrity: download verification and the install handoff

Out of scope:

- Discord account bans, rate limits, or API changes caused by using an unofficial client
- Features that require Discord Nitro entitlements
- Vulnerabilities in Discord itself, upstream Serein, egui, wgpu, or other dependencies that
  have no Melon-specific impact (report those upstream)
- Missing code signing, SmartScreen warnings, or the lack of a paid security audit
- Reports that need a real account, real credentials, or live Discord traffic to demonstrate

## Product boundaries

These are design rules, not features that are merely unimplemented:

- No credential extraction from other applications
- No captcha, challenge, or invite-verification bypass
- No telemetry, analytics, crash phone-home, or hidden messaging backend
- No bot substitute and no server-side component operated by this project

Read [the threat model](docs/threat-model.md) and [the storage policy](docs/storage-policy.md) for
the intended boundary. Dependency audit and the platform release gates must pass before a release
is published.
