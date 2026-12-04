# Test report

**Date:** 2026-12-04
**Build:** debug, `--features demo`, Apple M1 arm64

## Environment

| Item | Value |
|---|---|
| macOS | 26.6.2 (25G83) |
| CPU | Apple M1 |
| Memory | 8 GB |
| Rust | 1.100.1 (pinned) |
| Xcode tools | Command Line Tools only |

## Build

Command:

```sh
cargo rustc -p serein --locked --features demo -j 4 -- \
  -L native=/Library/Developer/CommandLineTools/usr/lib/swift/macosx
```

Result: **pass**, `target/debug/serein` produced.

First plain `cargo build` failed at link time:

```text
Undefined symbols for architecture arm64:
  "__swift_FORCE_LOAD_$_swiftCompatibility56"
  "__swift_FORCE_LOAD_$_swiftCompatibilityConcurrency"
```

Cause: `apple-metal` looks for Swift compatibility libraries under a full Xcode toolchain path.
The libraries exist under the Command Line Tools path, so the explicit `-L` fixes the link.
This workaround is not yet made permanent (`KNOWN_ISSUES.md` KI-004).

## Demo mode

Command: `./target/debug/serein --demo`

Observed:

- process stays running;
- stderr: `[Serein] GPU adapter: Apple M1 (Metal)`;
- window renders (user confirmed it "looks good");
- no startup crash.

## Hosted web login

Observed:

- clicking the primary button opens the WKWebView login;
- page-load log: `https://discord.com/login`;
- the host window stays 1120×760;
- Discord's page renders inside the window (user screenshot);
- Discord's MFA dialog appears;
- choosing the passkey/security-key path shows "An error occurred. Please try again.";
- no token handoff observed yet (`token received` not logged).

Not verified: authenticator-app MFA path, successful token handoff, session restore.

## QR sign-in

Live attempt with the user's phone:

| Step | Observed |
|---|---|
| gateway handshake | succeeded |
| phone scan/approval | succeeded |
| first ticket exchange | `400`, no numeric code (captcha challenge) |
| captcha solved | succeeded from the user's perspective |
| retry with captcha headers | `404`, code `20042` |

`20042` is Discord's "Invalid remote authentication ticket". A second client reported the same
behavior in November 2026 and treats it as a Discord-side ticket rejection requiring a new QR
code. QR is not the primary sign-in path.

## Automated tests

Not run yet. Planned before the auth commit:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --locked -p discord-api -p discord-gateway
node tests/login-handoff.cjs
```

The full `cargo xtask check` has not been run on this machine.

## Limitations

- No screen capture permission for the terminal, so screenshots are user-provided.
- No live account session yet; Discord functionality beyond the login screen is untested here.
- Voice, video, notifications and packaging are untested on this build.
