# Melon Discord — Windows build and installer

This folder builds the per-user Windows installer and the portable PowerShell setup for
**Melon Discord**, the Serein-based native client in this repository.

## Output

| Artifact | Path |
| --- | --- |
| Executable | `dist-win/Melon Discord.exe` |
| Portable setup | `packaging/windows/setup.ps1` |
| NSIS installer | `dist-installer/melon-discord-<version>-setup.exe` |

The installer is per-user. It installs to `%LOCALAPPDATA%\Programs\Melon Discord`, creates a
Start Menu shortcut with AppUserModelID `shop.melondev.melondiscord`, and registers the app in
Windows Installed Apps. It does not request elevation.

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

Build the installer with NSIS:

```powershell
makensis /NOCD `
  -DVERSION=0.1.0 `
  -DDIST_DIR="$PWD\dist-win" `
  -DOUTPUT_DIR="$PWD\dist-installer" `
  packaging/windows/installer.nsi
```

## Portable install without NSIS

From the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File packaging/windows/setup.ps1
```

`setup.ps1` uses `dist-win/Melon Discord.exe` when run from this folder, or `../..\dist-win` when run
from `packaging/windows`. It creates the same per-user install and Start Menu shortcut.

To remove a portable install:

```powershell
powershell -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\Programs\Melon Discord\setup.ps1" -Uninstall
```

## Requirements at runtime

- Windows 10 or 11 x64
- Microsoft Edge WebView2 Runtime for the temporary Discord login window (Windows 11 includes
  it; Windows 10 can install it from Microsoft)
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
