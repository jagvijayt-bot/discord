# Test report

## Windows x64 — 2026-12-06

| Item | Value |
|---|---|
| Windows | 11 x64 |
| Rust | 1.100.1 `x86_64-pc-windows-gnu` |
| Toolchain | WinLibs MinGW-w64 UCRT, CMake 4.4.4, NASM 3.01 |
| Build | `cargo build -p serein --release --locked --no-default-features` |
| Result | pass, release EXE produced |

Runtime smoke check:

- `serein.exe` stays running and creates a `Melon Discord` window.
- WebView2Loader and the MinGW runtime DLLs (`libstdc++-6`, `libgcc_s_seh-1`,
  `libwinpthread-1`) must sit beside the executable; without them the process exits silently.
- The temporary Discord login window opens. A complete live account sign-in was not performed
  in this session.

Tests:

```text
cargo test -p ui --lib
test result: ok. 643 passed; 0 failed; 4 ignored
```

Focused FakeNitro tests:

```text
cargo test -p ui fake_nitro --lib
test result: ok. 2 passed; 0 failed
```

Build note: BoringSSL's CMake/NASM rules do not quote paths with spaces. Building from a
substituted drive or a no-space checkout avoids that build failure.

---

**Earlier macOS report:** 2026-12-04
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

Passed on 2026-12-04:

| Command | Result |
|---|---|
| `cargo test -p discord-api -p discord-gateway` | 70 passed |
| `node tests/login-handoff.cjs` | passed (incl. localStorage handoff) |
| `cargo test -p ui --lib` | 629 passed, 4 ignored |
| `cargo test -p ui --lib profiles` | 24 passed |
| `cargo test -p platform opted_in_private_file_login_never_touches_the_keychain` | 1 passed |
| `RUSTFLAGS="-L native=…/swift/macosx" cargo test -p serein --bin serein a_collapsed_saved_size` | 1 passed |
| `scripts/build-melon.sh --open` | build, bundle, `ddkfi` sign and strict verify passed |

Not run: full `cargo xtask check`, release packaging, a live login in the final
`local-file-login` build, and a restart after that login.

## Melon restyle verification

- `cargo test --locked -p ui --lib -j 4` passed 638 tests with 4 ignored.
- Inspected the performance overlay in the offscreen synthetic workspace render.
- Rebuilt the local bundle with `scripts/build-melon.sh`. Signature verification passed.
- Live restart, safe-mode relaunch, member counts and edit revisions remain unverified.

## Limitations

- No screen capture permission for the terminal, so screenshots are user-provided.
- No live account session yet; Discord functionality beyond the login screen is untested here.
- Voice, video, notifications and packaging are untested on this build.
