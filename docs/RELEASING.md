# Releasing Melon Discord

Melon Discord publishes SHA-256-checksummed release artifacts through GitHub Releases on
`https://github.com/melondevv/discord` for **Windows x64** and **macOS ARM64**, and both installed
clients update in place from those releases. Windows releases are currently **unsigned** (no
Authenticode certificate) and macOS releases are **ad-hoc signed** unless a Developer ID certificate
and notarization credentials are configured; every update is still pinned to this repository and
verified byte-for-byte against its published `SHA256SUMS.txt` before anything is installed. See
[Release integrity](#5-release-integrity) for the exact trust model and how to add a minisign key or
a Developer ID certificate later without breaking unsigned releases.

## 1. Bump the version

The current release is **1.1.0** (tag `v1.1.0`). Update `[workspace.package] version` in
[`Cargo.toml`](../Cargo.toml) (for example, `1.1.0` to `1.2.0`, or `1.2.0-nightly.1` for a
prerelease), update `CFBundleShortVersionString` in
[`packaging/macos/Info.plist`](../packaging/macos/Info.plist) to the same base version (no
prerelease suffix), and update `Cargo.lock`:

```powershell
cargo check --workspace
```

The release workflow verifies that the Git tag (`v<version>`) matches both
`[workspace.package] version` in `Cargo.toml` and `CFBundleShortVersionString` in the macOS bundle
manifest, so the compiled binary and the `.app` bundle report the same version they were released as.

Commit the version bump on `main` (and push `main`).

## 2. Tag and push

Create an annotated semver tag prefixed with `v` and push it to GitHub:

```powershell
git tag -a v1.1.0 -m "Melon Discord v1.1.0"
git push origin v1.1.0
```

- **Stable releases** use `vMAJOR.MINOR.PATCH` (e.g. `v1.1.0`). The workflow publishes them as
  standard releases (`prerelease: false`).
- **Nightly / prereleases** include a semver prerelease suffix (e.g. `v1.2.0-nightly.1` or
  `v1.2.0-rc.1`). The workflow automatically passes `--prerelease`.
- You can also re-run the workflow manually from **Actions → Release → Run workflow** by supplying
  an existing `v*` tag; existing release assets are replaced with `--clobber`.

## 3. What the release workflow produces

[`.github/workflows/release.yml`](../.github/workflows/release.yml) runs on every `v*` tag push:

1. **`meta` (`ubuntu-latest`)**
   - Resolves the release tag (from `github.ref_name`, or the `workflow_dispatch` input) and
     validates it against `^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$`; anything else fails the run.
   - Derives `version` (the tag without its leading `v`) and `prerelease` (`true` when the version
     carries a prerelease suffix), which every later job consumes as job outputs.
   - Checks out `ref: <tag>` and verifies **both**:
     - `[workspace.package] version` in `Cargo.toml` equals `version`.
     - `CFBundleShortVersionString` in `packaging/macos/Info.plist` equals the base version
       (`${version%%-*}`), so a prerelease tag still matches a stable bundle version.
2. **`build-windows` (`windows-latest`, x64)**
   - Builds `cargo build --release --locked -p serein --no-default-features` with Rust `1.100.1`.
   - Assembles `dist/` with:
     - `Melon Discord.exe` (renamed from `target/release/serein.exe`)
     - `WebView2Loader.dll`, `libstdc++-6.dll`, `libgcc_s_seh-1.dll`, `libwinpthread-1.dll`
     - `README.md`, `LICENSE-MIT`, `LICENSE-APACHE`, `THIRD_PARTY_NOTICES.md`
     - `install-notifications.ps1`, `setup.ps1` (if present)
     - `licenses/` (bundled font, icon, sound, and dependency license texts)
   - Packages the updater archive as a ZIP32 archive with POSIX `/` entry paths:
     - `melon-discord-<tag>-Windows-X64.zip` (e.g. `melon-discord-v1.1.0-Windows-X64.zip`)
   - Builds the per-user NSIS installer:
     - Runs
       `packaging/windows/build-installer.ps1 -Payload dist -Version <version> -Output release-assets/melon-discord-<version>-setup.exe`;
       the script falls back to `makensis` on `packaging/windows/installer.nsi` with `VERSION`,
       `DIST_DIR` and `OUTPUT_DIR` defined only when the script is absent.
     - Produces `melon-discord-<version>-setup.exe` (e.g. `melon-discord-1.1.0-setup.exe`) and
       fails the job if the installer is missing. The NSIS package installs the same `dist/`
       payload (per-user, no elevation), so a silently installed update (`setup.exe /S`) lands
       exactly where the in-app updater expects `Melon Discord.exe` and its DLLs.
3. **`build-macos-arm64` (`macos-latest`, ARM64)**
   - Installs Rust `1.100.1` (`--profile minimal`) with the same cached `target/` as CI.
   - Runs `MELON_SKIP_DMG=1 cargo xtask package`, which builds
     `cargo build --release --locked -p serein --no-default-features` and assembles
     `dist/Melon Discord.app` with:
     - `Contents/MacOS/serein` (the release binary, moved into place rather than overwritten so
       macOS never reuses a stale code-signature cache entry)
     - `Contents/Info.plist` from `packaging/macos/Info.plist`, stamped with the release version
     - `Contents/Resources/` with the compiled `.icns` app icon
     - `licenses/` (the same font, icon, sound, and dependency license texts as Windows) plus
       `README.md`, `LICENSE-MIT`, `LICENSE-APACHE` and `THIRD_PARTY_NOTICES.md`
     - An **ad-hoc** signature over the finished bundle (`codesign --sign -`); no Developer ID or
       notarization claim is made at this step.
   - Runs `packaging/macos/test_ventura_camera_imports.sh` over the built executable and fails if the
     binary strongly imports macOS 14 camera device types (that would make the app unloadable on
     macOS 13 Ventura).
   - **Optional Developer ID signing and notarization.** The job reads the signing secrets through
     `env:` and branches in bash, because `secrets.*` is not reliably available in step-level `if:`
     expressions:
     - When `MACOS_CERTIFICATE_BASE64` is non-empty, `packaging/macos/sign-release.sh` imports the
       certificate into a throwaway keychain, re-signs with the Developer ID identity plus
       `packaging/macos/voice.entitlements` (hardened runtime, timestamped), submits to
       `notarytool`, and staples the ticket.
     - Otherwise the ad-hoc signature from `cargo xtask package` is re-applied with
       `codesign --force --sign - --entitlements packaging/macos/voice.entitlements` and verified
       with `codesign --verify --deep --strict`, so a fork release without secrets still ships.
   - Packages the updater archive as a ZIP32 archive with POSIX `/` entry paths, skipping
     `.DS_Store` and AppleDouble `._*` entries (`COPYFILE_DISABLE=1`), and asserts the archive holds
     at most 8192 files and at most 1 GiB:
     - `melon-discord-<tag>-macOS-ARM64.zip` (e.g. `melon-discord-v1.1.0-macOS-ARM64.zip`)
   - Builds the drag-to-Applications disk image:
     - `sh packaging/macos/build-dmg.sh "dist/Melon Discord.app" <output.dmg> <version>`
     - Produces `melon-discord-<version>-macOS-ARM64.dmg` (e.g.
       `melon-discord-1.1.0-macOS-ARM64.dmg`) and fails the job if it is missing or empty.
4. **`publish` (`ubuntu-latest`)**
   - Downloads both `melon-discord-windows-x64` and `melon-discord-macos-arm64` artifacts into
     `release-assets/`.
   - Computes `SHA256SUMS.txt` over all release assets.
   - Creates (or updates) the GitHub Release for `<tag>` with auto-generated release notes and
     uploads:
     - `melon-discord-<tag>-Windows-X64.zip`
     - `melon-discord-<version>-setup.exe`
     - `melon-discord-<tag>-macOS-ARM64.zip`
     - `melon-discord-<version>-macOS-ARM64.dmg`
     - `SHA256SUMS.txt`

## 4. How the in-app updater finds and installs updates

In release builds (`!cfg!(debug_assertions)`), [`apps/desktop/src/updater.rs`](../apps/desktop/src/updater.rs)
checks for updates automatically on startup and once per hour, and on demand via
**Settings → Updates → Check for updates**:

1. **Discovery**: Queries `https://api.github.com/repos/melondevv/discord/releases` (using
   `/latest` on the Production channel and `?per_page=100` on the Nightly channel). Both API and
   download URL checks derive from the single `GITHUB_REPO` constant (`melondevv/discord`).
   - **Production channel**: selects only non-draft, non-prerelease semver tags (`vX.Y.Z`).
   - **Nightly channel**: selects the highest semver non-draft release (stable or prerelease).
   - Switching channels never downgrades an already-installed newer version.
   - **Graceful empty states**: a repository with no published releases (GitHub answers `404` for
     `/releases/latest`) shows *"No Melon Discord releases have been published yet. Check back
     soon."*; when releases exist but none is newer than the running build, the page shows
     *"Melon Discord is up to date on this channel."* Neither is treated as an error, and neither
     changes the installed build.
2. **Asset matching & validation**: Looks up the platform asset and `SHA256SUMS.txt`:
   - Windows x64: `melon-discord-<tag>-Windows-X64.zip`
   - Windows ARM64: `melon-discord-<tag>-Windows-ARM64.zip`
   - macOS ARM64 / x64: `melon-discord-<tag>-macOS-ARM64.zip` / `melon-discord-<tag>-macOS-X64.zip`
   - Linux x64 AppImage: `melon-discord-<tag>-Linux-X64.AppImage`
   - Enforces HTTPS-only requests, trusted GitHub hosts only, exact expected download URL
     `https://github.com/melondevv/discord/releases/download/<tag>/<asset>`, bounded metadata
     and archive sizes, and exact SHA-256 verification against `SHA256SUMS.txt`.
3. **Download & staging**:
   - Windows and macOS always download the full verified ZIP (AppImage delta `.zsync` is optional
     and falls back cleanly to a full download whenever absent or invalid). The `.dmg` is a
     first-install convenience only; the updater never consumes it.
   - [`apps/desktop/src/updater_install.rs`](../apps/desktop/src/updater_install.rs) stages the
     update in `.melon-update-<pid>` next to the install, guarded by a `.melon-update.lock` and an
     `owner` marker, preflights the ZIP32 central directory, rejects path traversal/symlinks and
     unexpected files outside the Melon payload allowlist, and writes an `installed` marker once the
     staged payload is complete.
   - Windows then verifies `Melon Discord.exe` and `THIRD_PARTY_NOTICES.md` are present. macOS
     verifies `Melon Discord.app/Contents/MacOS/serein` exists, is a Mach-O binary, passes
     `codesign --verify --deep --strict`, reports `CFBundleIdentifier=shop.melondev.melondiscord`
     in both the installed and staged bundle, and matches the installed signing origin:
     - **Installed app is Developer ID signed**: the staged app must carry the same Developer ID
       team identifier, and `/usr/sbin/spctl --assess --type execute` (Gatekeeper) must accept it.
       An ad-hoc staged build is refused, so a signed install can never be downgraded to an
       unsigned one.
     - **Installed app is ad-hoc signed** (the default for fork releases): the intact signature seal
       and bundle identifier pin above are the whole check, so an ad-hoc release can update itself
       and can also move to a Developer ID signed build later.
   - macOS strips `com.apple.quarantine` from the staged bundle and again from the installed bundle
     after the swap, so the relaunched app does not hit a Gatekeeper prompt.
4. **Install & restart**:
   - **Windows**: when the user clicks **Restart to update**, Melon Discord starts a detached
     PowerShell helper, exits cleanly, swaps `Melon Discord.exe`, the runtime DLLs, and bundled
     notices/licenses (with retries for transient Windows file locks and automatic rollback on
     failure, driven by the `installed` marker), updates `DisplayVersion` in
     `HKCU\...\Uninstall\Melon Discord`, and relaunches `Melon Discord.exe`. The same flow updates
     both a portable ZIP install and an NSIS install, because both put the identical `dist/`
     payload (exe + DLLs + licenses/notices) in a writable per-user folder.
   - **macOS**: on **Restart to update**, Melon Discord writes a `commit` marker, exits, and a
     detached `/bin/sh` helper performs an atomic same-volume swap with `/bin/mv`:
     `Melon Discord.app` → `<stage>/previous.app`, the staged bundle → `Melon Discord.app`, then it
     re-creates the `installed` marker and relaunches with `/usr/bin/open`. Every failure path
     (move in, launch) moves `previous.app` back, removes the `installed` marker and reopens the old
     app, so a failed update always leaves a working install. The stage directory is deleted only
     after the new app launches. The app must live in `Applications` (or another writable folder,
     not `/Volumes` or an App Translocation path) for this to work.

## 5. Release integrity

The updater treats GitHub Releases as the only artifact source and checks every byte it installs:

- **Repository pinning (mandatory)**: the API endpoint and every asset URL are derived from the
  single `GITHUB_REPO` constant (`melondevv/discord`). An asset is rejected unless its
  `browser_download_url` is
  `https://github.com/melondevv/discord/releases/download/<tag>/<name>`, with the owner and
  repository compared without case (GitHub returns `Melondevv`) and the rest exact; downloads may only
  follow redirects to trusted GitHub hosts over HTTPS with port 443.
- **SHA-256 (mandatory, enforced)**: `SHA256SUMS.txt` must exist and contain exactly one matching
  entry for the archive. Downloading stops the moment the declared size is exceeded, and the
  package is discarded unless both the byte length and SHA-256 digest match. The published
  `SHA256SUMS.txt` covers all four assets (Windows ZIP, Windows `setup.exe`, macOS ARM64 ZIP and
  macOS ARM64 DMG).
- **macOS bundle identity (mandatory)**: a macOS update is only installed when the staged bundle
  carries an intact `codesign --verify --deep --strict` seal and
  `CFBundleIdentifier=shop.melondev.melondiscord` in both the installed and staged app. That binds
  the payload to this fork's bundle rather than to any signed app.
- **Gatekeeper when signed (enforced conditionally)**: if the installed app is Developer ID signed,
  the update must carry the same team identifier and pass `spctl --assess`; an ad-hoc build cannot
  replace a signed install. Ad-hoc installed builds accept ad-hoc or Developer ID updates.
- **Signed installers (optional, not required)**: no Authenticode certificate and no minisign key
  are configured for this fork yet, so release artifacts are unsigned on Windows and ad-hoc signed
  on macOS, and the updater must not require a publisher signature. If a signing key is added later,
  publish the signature as an additional release asset (for example `SHA256SUMS.txt.minisig`) and
  make the client verify it **only when it is present**; an unsigned fork release with no key must
  keep installing, exactly as it does today. Do not make signed releases the only installable kind
  until a key is committed to the client. Setting the macOS `MACOS_CERTIFICATE_BASE64`,
  `MACOS_CERTIFICATE_PASSWORD`, `MACOS_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID` and
  `APPLE_APP_SPECIFIC_PASSWORD` repository secrets switches the release job to Developer ID signing
  and notarization with no other change.
- **What this does and does not prove**: the checksum proves the downloaded file matches the
  published manifest and protects against truncated or tampered downloads, but it is not an
  independent publisher signature — a compromised GitHub account could replace both. That tradeoff
  is accepted for this unsigned personal fork and is the reason the trusted-repository pinning
  above is enforced in addition to the checksum.

## 6. Verifying a release by hand

```powershell
# Download the published assets, then:
Get-FileHash 'melon-discord-v1.1.0-Windows-X64.zip' -Algorithm SHA256
Get-FileHash 'melon-discord-v1.1.0-macOS-ARM64.zip' -Algorithm SHA256
Get-Content 'SHA256SUMS.txt'
# Each digest must equal the entry for that file.
```

On macOS you can also check the installed build itself:

```sh
codesign --verify --deep --strict --verbose=2 "/Applications/Melon Discord.app"
codesign -d --verbose=4 "/Applications/Melon Discord.app" 2>&1 | grep -E 'Identifier|TeamIdentifier|Signature'
```
