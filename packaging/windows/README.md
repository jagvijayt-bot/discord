# Melon Discord — Windows build and installer

This folder builds the per-user Windows installer and the portable PowerShell setup for
**Melon Discord**, the Serein-based native client in this repository.

## Output

| Artifact | Path |
| --- | --- |
| Executable | `dist-win/Melon Discord.exe` |
| Portable setup | `packaging/windows/setup.ps1` |
| NSIS installer | `dist-installer/melon-discord-<version>-setup.exe` |
| Installer artwork | `packaging/windows/Melon.ico`, `packaging/windows/branding/*.bmp` |

The installer is per-user. It installs to `%LOCALAPPDATA%\Programs\Melon Discord` by default,
creates a Start Menu shortcut with AppUserModelID `shop.melondev.melondiscord`, and registers the
app in Windows Installed Apps. It requests no elevation (`RequestExecutionLevel user`), so there
is no UAC prompt and in-app updates can replace the program files without a second prompt.

## Installer features

- **Melon Night branding.** `Melon.ico` is used for the installer and uninstaller. A 150×57
  header bitmap and 164×314 welcome/finish side art use the `melon_night()` palette from
  `crates/ui/src/design.rs`.
- **Custom options page.** Desktop shortcut, Start Menu shortcut, launch at Windows sign-in, and
  launch after installation are chosen in one page. Fresh installs default to a Start Menu
  shortcut and launch after installation; the other boxes are off.
- **HKCU registration.** `DisplayName`, `DisplayVersion`, `Publisher` (`melondevv`), `DisplayIcon`,
  `InstallLocation`, `EstimatedSize`, `UninstallString`, `QuietUninstallString`, and
  `URLInfoAbout` (`https://github.com/melondevv/discord`) are written under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Melon Discord`.
- **Running-client guard.** Setup detects `Melon Discord.exe` before writing files. Interactive
  Setup offers to close it and retry. Silent Setup closes it automatically, first gracefully and
  then forcefully, so the updater and deployment scripts never hit a locked file.
- **WebView2 check.** Setup looks for the Evergreen WebView2 Runtime in the per-user and
  machine-wide EdgeUpdate keys. If it is missing, the options page offers to install it. Silent
  Setup tries the download automatically. A failed or offline download is logged and the Melon
  install still succeeds; the app can install the runtime on first Discord login.
- **Clean uninstall.** The uninstaller closes a running client, removes both shortcuts, the Run
  entry, the Installed Apps key, and the install folder. It asks before deleting user data in
  `%APPDATA%\Melon Discord`, `%LOCALAPPDATA%\Melon Discord`, and the current
  `%LOCALAPPDATA%\melon-discord` data directory. Silent uninstall keeps user data.

## Build

Build the release executable from the repository root:

```powershell
cargo build --release --locked --no-default-features
```

The build needs Rust 1.100.1, CMake, NASM, Git, and either MSVC C++ Build Tools or WinLibs
MinGW-w64. With the GNU toolchain, use a source path with no spaces; BoringSSL's NASM rules do
not quote paths containing spaces.

Create the Windows payload:

```powershell
New-Item -ItemType Directory -Force dist-win | Out-Null
Copy-Item target/release/serein.exe "dist-win/Melon Discord.exe"
Copy-Item README.md, LICENSE-MIT, LICENSE-APACHE, THIRD_PARTY_NOTICES.md dist-win/
Copy-Item packaging/windows/install-notifications.ps1 dist-win/
Copy-Item packaging/windows/WebView2Loader.dll, `
          packaging/windows/libstdc++-6.dll, `
          packaging/windows/libgcc_s_seh-1.dll, `
          packaging/windows/libwinpthread-1.dll dist-win/
```

The four DLLs matter for the GNU build. `WebView2Loader.dll` loads the WebView2 runtime, and
the other three are the MinGW C++ runtime. Keep them beside `Melon Discord.exe`.

Build the installer with NSIS 3.13 or newer:

```powershell
powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1
```

The script reads the workspace version from `Cargo.toml`, regenerates missing artwork, validates
the payload, and writes `dist-installer/melon-discord-<version>-setup.exe`. By default it wraps
the NSIS wizard in the branded Melon Discord setup window (`apps/setup`), which builds that small
Cargo package. Pass `-NoWrapper` to ship the plain NSIS wizard and skip Cargo.

Useful options:

```powershell
# Regenerate the icon and bitmaps even when they already exist.
powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 -ForceBranding

# Build a release candidate payload from another folder.
powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 `
  -Version 1.0.0 -DistDir dist-win -OutputDir dist-installer

# The names release.yml uses: payload directory plus an exact installer path.
powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 `
  -Payload dist -Version 1.0.0 -Output release-assets/melon-discord-1.0.0-setup.exe

# Plain NSIS wizard without the setup-window wrapper (no Cargo build).
powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 -NoWrapper

# Build, then run the offline install/uninstall check.
powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 -Test
```

The direct NSIS command still works when `build-installer.ps1` is not suitable:

```powershell
makensis /NOCD `
  -DVERSION=1.0.0 `
  -DDIST_DIR="$PWD\dist-win" `
  -DOUTPUT_DIR="$PWD\dist-installer" `
  packaging/windows/installer.nsi
```

### Branding assets

`make-installer-assets.ps1` reads `assets/brand/melon-icon-rounded-1024.png` and writes:

- `Melon.ico` — 16, 20, 24, 32, 40, 48, 64, 96, 128, and 256 px entries as 32-bit DIBs.
- `branding/installer-header.bmp` — 150×57 MUI header.
- `branding/installer-welcome.bmp` — 164×314 welcome/finish side art.
- `branding/installer-welcome-uninstall.bmp` — matching uninstaller side art.

```powershell
powershell -ExecutionPolicy Bypass -File packaging/windows/make-installer-assets.ps1 -Force
```

The script only needs Windows PowerShell 5.1 and `System.Drawing`. Palettes and layout are
deterministic, so the same logo produces byte-identical artwork.

## Silent install and uninstall

Silent mode is supported for deployment scripts and update helpers:

```powershell
# Fresh per-user install; no UAC prompt, no launch, Start Menu shortcut only.
melon-discord-1.0.0-setup.exe /S

# Choose the directory. /D= must be last and unquoted.
melon-discord-1.0.0-setup.exe /S /D=C:\Apps\Melon Discord
```

| Switch | Effect |
| --- | --- |
| `/S` | Silent mode. Skips all pages and prompts. |
| `/D=<dir>` | Install directory. Must be the last argument. |
| `/DESKTOP` | Create the desktop shortcut. |
| `/NODESKTOP` | Remove or skip the desktop shortcut. |
| `/NOSTARTMENU` | Skip the Start Menu shortcut. |
| `/STARTUP` | Add `Melon Discord` to `HKCU\...\Run`. |
| `/NOSTARTUP` | Remove or skip the Run entry. |
| `/LAUNCH` | Start the app when Setup finishes. |
| `/NOLAUNCH` | Do not start the app. |
| `/SKIPWEBVIEW2` | Do not download WebView2 even when it is missing. |

A silent upgrade preserves an existing desktop shortcut and Run entry unless a switch changes
them. A fresh silent install does not create a desktop shortcut, does not add startup, and does
not launch the app. Silent Setup closes a running `Melon Discord.exe` automatically.

```powershell
# Silent uninstall keeps user data.
"%LOCALAPPDATA%\Programs\Melon Discord\uninstall.exe" /S

# Silent uninstall also deletes user data.
"%LOCALAPPDATA%\Programs\Melon Discord\uninstall.exe" /S /DELETEUSERDATA
```

Interactive uninstall asks whether to delete user data; the default is No.

## Test the installer

`test_installer.py` builds a synthetic sleeper fixture and a throwaway installer, then checks:

- silent install into a Unicode path containing spaces;
- automatic close of a running client during silent install and uninstall;
- payload files, excluded portable helper scripts, and folder cleanup;
- Start Menu and desktop shortcut targets, working directories, and AppUserModelID;
- startup Run key and all Installed Apps values;
- upgrade preservation and the negative silent switches;
- silent uninstall, user-data retention, and `/DELETEUSERDATA`.

```powershell
python packaging/windows/test_installer.py
```

The test compiles a unique product identity (`Melon Discord Installer Test`) and unique data
folder names, so it does not touch a real Melon Discord installation, shortcuts, or user data.
It refuses to run if a previous test install is still registered. It never launches the real app.

The check requires Windows, the in-box .NET Framework C# compiler (`csc.exe`), and NSIS. It does
not need network access; the fixture keeps the payload tiny so the installer builds in a few
seconds.

## Portable install without NSIS

From the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File packaging/windows/setup.ps1
```

`setup.ps1` uses `dist-win/Melon Discord.exe` when run from this folder, or `../../dist-win` when
run from `packaging/windows`. It creates the same per-user install and Start Menu shortcut.

To remove a portable install:

```powershell
powershell -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\Programs\Melon Discord\setup.ps1" -Uninstall
```

## Requirements at runtime

- Windows 10 or 11 x64
- Microsoft Edge WebView2 Runtime for the temporary Discord login window (Windows 11 includes
  it; Windows 10 can install it from Microsoft, and Setup offers the Evergreen bootstrapper)
- A Discord account

User data is stored in `%LOCALAPPDATA%\melon-discord`. Source builds use
`%LOCALAPPDATA%\melon-discord-development` so they do not share the installed app's data.

## Notes

- The bundled EXE is unsigned. Windows may show a SmartScreen prompt on first launch.
- Smart App Control can block unsigned build scripts and unsigned executables; turn it off if
  you are building this repository locally.
- The upstream Serein auto-updater is disabled in this fork. Updates are rebuilt and installed
  from this repository.
- `install-notifications.ps1` is for portable installs. The NSIS installer performs shortcut
  registration itself and deliberately excludes the script.
