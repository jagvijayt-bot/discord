# Local Melon build

One command builds the debug binary, assembles `dist/Melon Discord.app`, signs it and
verifies the signature.

```sh
scripts/build-melon.sh          # build, bundle, sign, verify
scripts/build-melon.sh --open   # the same, then launch it
```

The app bundle is assembled at `dist/Melon Discord.app`. Git ignores `dist/`. The
executable inside stays named `serein`, as `packaging/macos/Info.plist` expects.

## What the script does

1. Runs the exact debug build:

   ```sh
   cargo rustc -p serein --locked --features demo,local-file-login -j 4 -- \
     -L native=/Library/Developer/CommandLineTools/usr/lib/swift/macosx
   ```

   `MELON_LOGIN_STORE=keychain` drops `local-file-login`; another signing identity
   defaults to that too. See [Login storage](#login-storage).

2. Deletes and reassembles the bundle from `target/debug/serein`,
   `packaging/macos/Info.plist` and `packaging/macos/MelonDiscord.icns`.
3. Signs with the `ddkfi` identity and `packaging/macos/voice.entitlements`.
   If the identity is absent, it prints a warning and signs ad-hoc instead.
4. Verifies with `codesign --verify --deep --strict` and prints the bundle path.

## Prerequisites

- macOS with Xcode Command Line Tools. Check with `xcode-select -p`; install with
  `xcode-select --install`.
- Rust 1.100.1. `rust-toolchain.toml` pins it, so `rustup` installs and uses it on
  the first `cargo` call.
- A valid local codesigning identity named `ddkfi` in your login keychain. Check:

  ```sh
  security find-identity -v -p codesigning | grep ddkfi
  ```

  Without it the build still succeeds, but macOS may ask again for microphone and
  camera access after each rebuild.

Run it from the repository root as shown, or by absolute path from anywhere; it
resolves the repository root from its own path.

## Environment

| Variable | Default | Meaning |
| --- | --- | --- |
| `MELON_JOBS` | `4` | Passed to `cargo -j`. Keep it low; the crate graph is large. |
| `MELON_SIGNING_IDENTITY` | `ddkfi` | Passed to `codesign --sign`. |
| `MELON_LOGIN_STORE` | `file` for `ddkfi`; `keychain` for another identity | `file` saves the login in a private 0600 file; `keychain` uses the macOS Keychain. |

```sh
MELON_JOBS=2 scripts/build-melon.sh
MELON_SIGNING_IDENTITY="My Local Cert" scripts/build-melon.sh
MELON_LOGIN_STORE=keychain scripts/build-melon.sh
```

## Login storage

The local bundle is signed with the self-signed `ddkfi` certificate, which has no Apple
Team ID. macOS then ties a Keychain item's partition list to the exact `cdhash` of the
build. A stable designated requirement fixes only the app-trust gate: after each rebuild
the new `cdhash` no longer matches the partition list, so macOS asks for the login
password again. Only an Apple-issued Team ID (Apple Development or Developer ID) makes
that partition entry stable.

To keep the rebuild loop usable, the script builds with the explicit
`local-file-login` feature when the signing identity is the default `ddkfi`. That mode
uses the existing bounded private-file store (`<data dir>/plaintext-login`, `0700`
directory, `0600` files, at most 2,048 bytes per token) and never reads the OS Keychain.
It is a build-time choice, not a fallback after a Keychain failure. The login screen
reports that the login is in a private file. Another signing identity defaults to
`keychain`; set `MELON_LOGIN_STORE` to override either default.

- **Tradeoff:** the token is unencrypted at rest. Same-user software, administrators
  and backups can read it. Use `MELON_LOGIN_STORE=keychain` when that matters more than
  the per-rebuild password prompt.
- **First launch after switching:** file mode does not import the old Keychain token.
  Sign in once (and once for each remembered account you switch to); after that the
  private file restores on every restart and rebuild.
- **Old Keychain item:** file mode does not read, update or delete an item created by an
  earlier Keychain build. It leaves the entry's empty stale marker, so a later Keychain
  build will not restore that item. Remove it in Keychain Access, or run
  `security delete-generic-password -s shop.melondev.melondiscord -a discord-session.development`,
  if the old token should not remain.
- **Production:** `cargo xtask package` does not enable `local-file-login`; packaged
  builds keep using the OS Keychain.

## Known workaround: Swift libraries

The build ends with:

```sh
-L native=/Library/Developer/CommandLineTools/usr/lib/swift/macosx
```

Without that linker search path, linking the debug binary can fail because the
Swift runtime libraries are not on the default search path. The script always
passes it. If the Command Line Tools are installed at a different location, update
that path in the script.

## Safety

Inside the repository, the script writes only `target/` (through cargo) and
`dist/Melon Discord.app`. When rebuilding, it removes only that one bundle. It
refuses to run if `dist` is a symlink. The script itself does not modify anything in
`~/Library`; the running app writes its own data under
`~/Library/Application Support/melon-discord-development`, including the opted-in
private login file. Signing reads the codesigning identity from your login keychain,
as `codesign` normally does.
