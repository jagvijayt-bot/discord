# Releasing Melon Discord

Melon Discord publishes SHA-256-checksummed release artifacts through GitHub Releases on
`https://github.com/melondevv/discord` and updates installed Windows clients automatically from
those releases. Releases are currently **unsigned** (no Authenticode certificate and no minisign
key are configured); every update is still pinned to this repository and verified byte-for-byte
against its published `SHA256SUMS.txt` before anything is installed. See
[Release integrity](#5-release-integrity) for the exact trust model and how to add a minisign key
later without breaking unsigned releases.

## 1. Bump the version

The current release is **1.0.0** (tag `v1.0.0`). Update `[workspace.package] version` in
[`Cargo.toml`](../Cargo.toml) (for example, `1.0.0` to `1.1.0`, or `1.1.0-nightly.1` for a
prerelease) and update `Cargo.lock`:

```powershell
cargo check --workspace
```

The release workflow verifies that the Git tag (`v<version>`) matches `[workspace.package] version`
in `Cargo.toml` so the compiled binary reports the same version it was released as.

Commit the version bump on `main` (and push `main`).

## 2. Tag and push

Create an annotated semver tag prefixed with `v` and push it to GitHub:

```powershell
git tag -a v1.0.0 -m "Melon Discord v1.0.0"
git push origin v1.0.0
```

- **Stable releases** use `vMAJOR.MINOR.PATCH` (e.g. `v1.0.0`). The workflow publishes them as
  standard releases (`prerelease: false`).
- **Nightly / prereleases** include a semver prerelease suffix (e.g. `v1.1.0-nightly.1` or
  `v1.1.0-rc.1`). The workflow automatically passes `--prerelease`.
- You can also re-run the workflow manually from **Actions → Release → Run workflow** by supplying
  an existing `v*` tag; existing release assets are replaced with `--clobber`.

## 3. What the release workflow produces

[`.github/workflows/release.yml`](../.github/workflows/release.yml) runs on every `v*` tag push:

1. **`build-windows` (`windows-latest`, x64)**
   - Validates the tag format and checks it matches `Cargo.toml`.
   - Builds `cargo build --release --locked -p serein --no-default-features` with Rust `1.100.1`.
   - Assembles `dist/` with:
     - `Melon Discord.exe` (renamed from `target/release/serein.exe`)
     - `WebView2Loader.dll`, `libstdc++-6.dll`, `libgcc_s_seh-1.dll`, `libwinpthread-1.dll`
     - `README.md`, `LICENSE-MIT`, `LICENSE-APACHE`, `THIRD_PARTY_NOTICES.md`
     - `install-notifications.ps1`, `setup.ps1` (if present)
     - `licenses/` (bundled font, icon, sound, and dependency license texts)
   - Packages the updater archive as a ZIP32 archive with POSIX `/` entry paths:
     - `melon-discord-<tag>-Windows-X64.zip` (e.g. `melon-discord-v1.0.0-Windows-X64.zip`)
   - Builds the per-user NSIS installer:
     - Runs
       `packaging/windows/build-installer.ps1 -Payload dist -Version <version> -Output release-assets/melon-discord-<version>-setup.exe`;
       the script falls back to `makensis` on `packaging/windows/installer.nsi` with `VERSION`,
       `DIST_DIR` and `OUTPUT_DIR` defined only when the script is absent.
     - Produces `melon-discord-<version>-setup.exe` (e.g. `melon-discord-1.0.0-setup.exe`) and
       fails the job if the installer is missing. The NSIS package installs the same `dist/`
       payload (per-user, no elevation), so a silently installed update (`setup.exe /S`) lands
       exactly where the in-app updater expects `Melon Discord.exe` and its DLLs.
2. **`publish` (`ubuntu-latest`)**
   - Computes `SHA256SUMS.txt` over all release assets.
   - Creates (or updates) the GitHub Release for `<tag>` with auto-generated release notes and
     uploads:
     - `melon-discord-<tag>-Windows-X64.zip`
     - `melon-discord-<version>-setup.exe`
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
     and falls back cleanly to a full download whenever absent or invalid).
   - [`apps/desktop/src/updater_install.rs`](../apps/desktop/src/updater_install.rs) stages the
     update in `.melon-update-<pid>` inside the install directory, preflights the ZIP32 central
     directory, rejects path traversal/symlinks/unexpected files outside the Melon payload
     allowlist, and verifies `Melon Discord.exe` and `THIRD_PARTY_NOTICES.md` are present.
4. **Install & restart**:
   - When the user clicks **Restart to update**, Melon Discord starts a detached PowerShell helper,
     exits cleanly, swaps `Melon Discord.exe`, the runtime DLLs, and bundled notices/licenses
     (with retries for transient Windows file locks and automatic rollback on failure), updates
     `DisplayVersion` in `HKCU\...\Uninstall\Melon Discord`, and relaunches `Melon Discord.exe`.
   - The same flow updates both a portable ZIP install and an NSIS install, because both put the
     identical `dist/` payload (exe + DLLs + licenses/notices) in a writable per-user folder.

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
  package is discarded unless both the byte length and SHA-256 digest match.
- **Signed installers (optional, not required)**: no Authenticode certificate and no minisign key
  are configured for this fork yet, so release artifacts are unsigned and the updater must not
  require a signature. If a signing key is added later, publish the signature as an additional
  release asset (for example `SHA256SUMS.txt.minisig`) and make the client verify it **only when
  it is present**; an unsigned fork release with no key must keep installing, exactly as it does
  today. Do not make signed releases the only installable kind until a key is committed to the
  client.
- **What this does and does not prove**: the checksum proves the downloaded file matches the
  published manifest and protects against truncated or tampered downloads, but it is not an
  independent publisher signature — a compromised GitHub account could replace both. That tradeoff
  is accepted for this unsigned personal fork and is the reason the trusted-repository pinning
  above is enforced in addition to the checksum.

## 6. Verifying a release by hand

```powershell
# Download the published assets, then:
Get-FileHash 'melon-discord-v1.0.0-Windows-X64.zip' -Algorithm SHA256
Get-Content 'SHA256SUMS.txt'
# The digest must equal the entry for the ZIP.
```
