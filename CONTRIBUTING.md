# Contributing to Melon Discord

Thanks for taking an interest. Melon Discord is a small fork of
[Serein](https://github.com/ViceVerse-cz/Serein), so changes should stay focused, explain their
reason, and leave the native client buildable and testable.

By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md). Report security
problems through [SECURITY.md](SECURITY.md), never in a public issue.

## Before you start

- Read [AGENTS.md](AGENTS.md) for the product, safety, and delivery rules.
- Search existing issues and pull requests before opening a new one.
- Keep unrelated formatting or refactors out of a focused change.
- Never paste a Discord token, email, password, MFA code, private message, or raw capture into
  an issue, test fixture, screenshot, commit, or CI log.

## Reporting bugs and requesting features

- [Bug report](.github/ISSUE_TEMPLATE/bug_report.yml) for a reproducible defect. Include the
  Melon Discord version, Windows build, and whether Liquid Glass was on.
- [Crash or performance issue](.github/ISSUE_TEMPLATE/crash_report.yml) for panics, freezes,
  memory growth, or frame drops.
- [Feature request](.github/ISSUE_TEMPLATE/feature_request.yml) for a new capability or a
  Vencord/Equicord plugin worth porting.
- [Security policy](SECURITY.md) for anything that could expose a token, a message, or the
  extension sandbox. Never file that publicly.

This fork publishes a Windows x64 build. macOS and Linux build from source and are supported on a
best-effort basis; say which platform you are on and what you actually tested.

## Set up

Requirements are the same as [Build from source](README.md#build-from-source): Rust 1.100.1
(pinned by `rust-toolchain.toml`), CMake, Git, a C/C++ toolchain, libclang, and NASM on Windows.
The committed `Cargo.lock` is authoritative; pass `--locked` to Cargo commands.

```sh
git clone https://github.com/melondevv/discord.git
cd discord
cargo run --locked --features demo -- --demo   # synthetic demo, no account
```

## Checks

Run the workspace check before opening a pull request:

```sh
cargo xtask check          # fmt + Clippy + tests + production check
cargo replay               # offline reducer benchmark
node tests/login-handoff.cjs   # auth handoff regression
```

Useful extra checks:

```sh
cargo xtask package        # stage a release payload under dist/
cargo xtask fuzz           # bounded decoder/state fuzz smoke (nightly toolchain)
cargo xtask licenses       # dependency license policy (needs cargo-deny 0.20.2)
```

Tests must be synthetic and offline by default. Do not add tests that need a live Discord
session, real credentials, the network, or a wall-clock performance assertion. Keep UI, model,
protocol, storage, and transport boundaries clear; bound item counts and bytes; propagate
explicit errors. Add or update documentation when behaviour or claims change.

## Pull requests

1. Branch from `main` and keep the branch scoped to one change.
2. Use a Conventional Commit subject, for example `fix(voice): keep mute state across restart`.
3. Fill in [the pull request template](.github/pull_request_template.md) and add the entry your
   change deserves to the `[Unreleased]` section of [CHANGELOG.md](CHANGELOG.md).
4. Include before/after screenshots for visible changes and measured numbers for runtime
   changes. State what you did not test.
5. Keep failing or pending checks visible. Do not claim a synthetic test proves live Discord
   interoperability.

Maintainers may squash, rebase, edit the title, or ask for a smaller diff.

## Code and UI conventions

- Rust 2024 edition, `rustfmt` defaults, and Clippy with warnings denied.
- User-facing text goes through Fluent keys in `crates/ui/locales`. Add every new key to every
  catalog in the same change, translated rather than copied from English.
- Prefer the existing design tokens and motion system over one-off colours, radii, or timings.
- Keep platform-specific code behind the existing `platform` crate boundaries.
- Do not add telemetry, analytics, background crash collection, credential extraction, or a
  Melon backend.

## Extensions and themes

Extension and theme changes have their own references:

- [Extension SDK overview](docs/extension-sdk-overview.md)
- [Extension SDK reference](docs/extension-sdk-reference.md)
- [Theme API](docs/theme-api.md)
- [Extension catalog](extensions/README.md)

Run `python3 extensions/test_catalog.py` and `python3 extensions/catalog.py --validate` after
changing catalog entries.

## Releases

Releases are cut from `main` by pushing a `v*` tag whose version matches
`[workspace.package] version` in `Cargo.toml`. The release workflow builds the Windows payload,
signs nothing (the binary is unsigned), and publishes `melon-discord-<version>-setup.exe` plus a
portable zip to GitHub Releases. The in-app updater reads only that release feed, so a release
asset must keep its exact name. Do not rename assets or move an existing tag.

## License

Original contributions are dual-licensed under MIT OR Apache-2.0, matching the repository.
By submitting a pull request you confirm you have the right to contribute the code under those
terms. Third-party code, artwork, fonts, and sounds must keep their original license and be
added to [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
