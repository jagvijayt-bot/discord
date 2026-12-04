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
   cargo rustc -p serein --locked --features demo -j 4 -- \
     -L native=/Library/Developer/CommandLineTools/usr/lib/swift/macosx
   ```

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

```sh
MELON_JOBS=2 scripts/build-melon.sh
MELON_SIGNING_IDENTITY="My Local Cert" scripts/build-melon.sh
```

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
refuses to run if `dist` is a symlink. It does not delete or modify anything in
`~/Library`, including saved logins, caches and permissions. Signing reads the
codesigning identity from your login keychain, as `codesign` normally does.
