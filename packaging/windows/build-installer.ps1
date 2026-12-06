<#
.SYNOPSIS
    Builds the branded Melon Discord Windows installer.

.DESCRIPTION
    Regenerates the installer artwork when needed, compiles installer.nsi with
    NSIS, and optionally runs the offline install/uninstall check.

    Examples:
        powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1
        powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 -Test
        powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 -Version 1.0.0 -ForceBranding
        powershell -ExecutionPolicy Bypass -File packaging/windows/build-installer.ps1 -Payload dist -Version 1.0.0 -Output release-assets/melon-discord-1.0.0-setup.exe

    The payload must already exist at dist-win (or -Payload/-DistDir). Build it
    with the release command in README.md first.

    The NSIS installer is then wrapped in the branded setup window (apps/setup),
    which runs it with /S and shows its own progress. Command-line switches such
    as /S go straight through to NSIS, so silent installs work as before.
    -NoWrapper ships the plain NSIS wizard instead and skips the Cargo build.
    -Payload and -Output are the names release.yml uses: a payload directory and
    a full installer file path. -DistDir and -OutputDir remain supported.
#>
[CmdletBinding()]
param(
    [string]$Version,
    # Payload directory (alias of -DistDir) and installer file path (alias of
    # -OutputDir plus the default file name). release.yml passes these.
    [string]$Payload,
    [string]$DistDir = 'dist-win',
    [string]$Output,
    [string]$OutputDir = 'dist-installer',
    [switch]$ForceBranding,
    [switch]$SkipBranding,
    [switch]$NoWrapper,
    [switch]$Test
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$windowsDirectory = $PSScriptRoot
$repositoryRoot = Split-Path -Parent (Split-Path -Parent $windowsDirectory)

function Resolve-FromRepository {
    param([string]$Path)
    if ([System.IO.Path]::IsPathRooted($Path)) { return [System.IO.Path]::GetFullPath($Path) }
    return [System.IO.Path]::GetFullPath((Join-Path $repositoryRoot $Path))
}

if (-not $Version) {
    $cargoToml = Join-Path $repositoryRoot 'Cargo.toml'
    $cargoText = Get-Content -LiteralPath $cargoToml -Raw
    if ($cargoText -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        throw "Could not read the workspace version from $cargoToml"
    }
}

if ($Payload) { $DistDir = $Payload }
$distPath = Resolve-FromRepository $DistDir
if ($Output) {
    $setupPath = Resolve-FromRepository $Output
    $outputPath = Split-Path -Parent $setupPath
    if (-not $outputPath) {
        $outputPath = (Get-Location).Path
        $setupPath = Join-Path $outputPath (Split-Path -Leaf $setupPath)
    }
} else {
    $outputPath = Resolve-FromRepository $OutputDir
    $setupPath = Join-Path $outputPath "melon-discord-$Version-setup.exe"
}
$executable = Join-Path $distPath 'Melon Discord.exe'
$license = Join-Path $distPath 'LICENSE-MIT'

if (-not (Test-Path -LiteralPath $executable)) {
    throw "Installer payload not found: $executable. Build the release app and create dist-win first (see README.md)."
}
if (-not (Test-Path -LiteralPath $license)) {
    throw "Installer payload is missing LICENSE-MIT: $license"
}

New-Item -ItemType Directory -Force -Path $outputPath | Out-Null

$brandingScript = Join-Path $windowsDirectory 'make-installer-assets.ps1'
$assets = @(
    (Join-Path $windowsDirectory 'Melon.ico'),
    (Join-Path $windowsDirectory 'branding\installer-header.bmp'),
    (Join-Path $windowsDirectory 'branding\installer-welcome.bmp'),
    (Join-Path $windowsDirectory 'branding\installer-welcome-uninstall.bmp')
)

if (-not $SkipBranding) {
    & $brandingScript -Force:$ForceBranding
}

foreach ($asset in $assets) {
    if (-not (Test-Path -LiteralPath $asset)) {
        throw "Missing installer artwork: $asset (run make-installer-assets.ps1 -Force)"
    }
}

$candidates = @()
$command = Get-Command makensis -ErrorAction SilentlyContinue
if ($command) { $candidates += $command.Source }
$candidates += @(
    'C:\Program Files (x86)\NSIS\makensis.exe',
    'C:\Program Files\NSIS\makensis.exe'
)
$makensis = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $makensis) {
    throw "makensis.exe was not found. Install NSIS 3 from https://nsis.sourceforge.io/."
}

$arguments = @(
    '/V2',
    '/NOCD',
    "-DVERSION=$Version",
    "-DDIST_DIR=$distPath",
    "-DOUTPUT_DIR=$outputPath",
    "-DSETUP_NAME=$(Split-Path -Leaf $setupPath)"
)
# VIProductVersion needs four numeric parts. A pre-release suffix is skipped.
if ($Version -match '^\d+\.\d+\.\d+\.\d+$') {
    $arguments += "-DVI_VERSION=$Version"
} elseif ($Version -match '^(\d+)\.(\d+)\.(\d+)$') {
    $arguments += "-DVI_VERSION=$($Matches[1]).$($Matches[2]).$($Matches[3]).0"
}
$arguments += (Join-Path $windowsDirectory 'installer.nsi')

Write-Host "Building $Version installer with $makensis"
& $makensis @arguments
if ($LASTEXITCODE -ne 0) {
    throw "NSIS compilation failed with exit code $LASTEXITCODE."
}

$setup = $setupPath
if (-not (Test-Path -LiteralPath $setup)) {
    throw "NSIS reported success but the installer is missing: $setup"
}

if (-not $NoWrapper) {
    # Keep the inner NSIS build out of the output folder: release.yml uploads all of it.
    $inner = Join-Path ([System.IO.Path]::GetTempPath()) "melon-discord-$Version-nsis.exe"
    Move-Item -LiteralPath $setup -Destination $inner -Force
    $installedBytes = (Get-ChildItem -LiteralPath $distPath -Recurse -File | Measure-Object -Property Length -Sum).Sum
    $env:MELON_SETUP_PAYLOAD = $inner
    $env:MELON_SETUP_INSTALLED_BYTES = "$installedBytes"
    try {
        Write-Host "Wrapping the installer in the Melon Discord setup window"
        Push-Location $repositoryRoot
        & cargo build -p melon-setup --release --locked
        if ($LASTEXITCODE -ne 0) { throw "Setup window build failed with exit code $LASTEXITCODE." }
    } finally {
        Pop-Location
        Remove-Item Env:MELON_SETUP_PAYLOAD, Env:MELON_SETUP_INSTALLED_BYTES -ErrorAction SilentlyContinue
    }
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repositoryRoot 'target' }
    Copy-Item -LiteralPath (Join-Path $targetDir 'release\melon-setup.exe') -Destination $setup -Force
    Remove-Item -LiteralPath $inner -Force
}

$size = (Get-Item -LiteralPath $setup).Length
Write-Host ("Installer ready: {0} ({1:N1} MiB)" -f $setup, ($size / 1MB))

if ($Test) {
    $python = Get-Command python -ErrorAction SilentlyContinue
    if (-not $python) { throw "Python is required for -Test but was not found on PATH." }
    & $python.Source (Join-Path $windowsDirectory 'test_installer.py')
    if ($LASTEXITCODE -ne 0) {
        throw "Installer behavior test failed with exit code $LASTEXITCODE."
    }
}
