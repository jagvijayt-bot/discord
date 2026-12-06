#requires -Version 5.1
<#
.SYNOPSIS
Builds, checks and tests Melon Discord (serein) on Windows x64 with the GNU toolchain.

.DESCRIPTION
Sets the exact environment that builds this workspace: the pinned
1.100.1-x86_64-pc-windows-gnu toolchain, CMake, NASM and the WinLibs MinGW compiler.
Run it from any directory; it uses the repository it lives in.

The workspace must be built from a path without spaces, because BoringSSL's NASM rules
do not quote them. The script uses the current path when it has no spaces, and otherwise
reuses an existing `subst` drive that maps to it (S: by default).

BoringSSL build-script recovery: the btls-sys build script removes and copies its
BoringSSL source tree on every run. When that copy fails, or when CMake cannot launch
benchmark's std::regex probe on a subst drive, the script repairs the state and retries
once instead of asking for a manual `cargo clean`.

.EXAMPLE
scripts/build-windows.ps1 -Check
scripts/build-windows.ps1
scripts/build-windows.ps1 -Release
scripts/build-windows.ps1 -Test
#>
[CmdletBinding()]
param(
    # Run `cargo check -p serein --no-default-features`.
    [switch] $Check,
    # Build the release profile instead of debug.
    [switch] $Release,
    # Run the workspace test suites used for this fork.
    [switch] $Test,
    # Keep the default debug staging copy in C:\mt\shared\debug.
    [switch] $NoStage,
    # Use the committed Cargo.lock exactly (fails when a manifest changed without it).
    [switch] $Locked,
    # Parallel rustc jobs. Keep the default low on older CPUs.
    [ValidateRange(1, 64)]
    [int] $Jobs = 4
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repoRoot = Split-Path -Parent $PSScriptRoot
$toolchain = '1.100.1-x86_64-pc-windows-gnu'
$minGwBinCandidates = @(
    "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT.LLVM_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin",
    'C:\winlibs\mingw64\bin',
    'C:\mingw64\bin'
)

function Write-Step([string] $Text) {
    Write-Host "==> $Text" -ForegroundColor Cyan
}

function Resolve-CommandPath([string] $Name, [string[]] $Candidates) {
    foreach ($candidate in $Candidates) {
        $exe = Join-Path $candidate ($Name + '.exe')
        if (Test-Path -LiteralPath $exe) { return $candidate }
    }
    $command = Get-Command $Name -ErrorAction SilentlyContinue
    if ($command) { return Split-Path -Parent $command.Source }
    throw "Could not find $Name. Install CMake, NASM and a MinGW-w64 GCC toolchain first."
}

# 1. Working directory without spaces (BoringSSL NASM rules).
$buildRoot = $repoRoot
if ($repoRoot -match '\s') {
    $mapped = Get-PSDrive -PSProvider FileSystem -ErrorAction SilentlyContinue |
        Where-Object { $_.DisplayRoot -and (Resolve-Path -LiteralPath $_.DisplayRoot -ErrorAction SilentlyContinue).ProviderPath -eq $repoRoot } |
        Select-Object -First 1
    if ($mapped) {
        $buildRoot = "$($mapped.Name):\"
    } else {
        throw "The repository path contains spaces: $repoRoot. Map it first, for example: subst S: `"$repoRoot`""
    }
}

# 2. Toolchain and native tools.
$toolchains = & rustup toolchain list
if (-not ($toolchains | Select-String -SimpleMatch $toolchain -Quiet)) {
    throw "Rust toolchain $toolchain is not installed. Run: rustup toolchain install $toolchain"
}
$env:RUSTUP_TOOLCHAIN = $toolchain

$minGwBin = Resolve-CommandPath 'gcc' $minGwBinCandidates
foreach ($tool in 'gcc.exe', 'g++.exe', 'nasm.exe', 'mingw32-make.exe', 'ar.exe') {
    if (-not (Test-Path -LiteralPath (Join-Path $minGwBin $tool))) {
        throw "$tool is missing from $minGwBin"
    }
}
$cmakeBin = Resolve-CommandPath 'cmake' @('C:\Program Files\CMake\bin')
$gitBin = Resolve-CommandPath 'git' @('C:\Program Files\Git\cmd')

# MinGW first so CMake selects gcc/g++, never an MSVC cl.exe that happens to be on PATH.
$env:PATH = (@($minGwBin, $cmakeBin, $gitBin) + ($env:PATH -split ';' | Where-Object { $_ })) -join ';'

# 3. Cargo environment. The default S:\target directory is warm and shared by the agents.
Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
$env:CARGO_BUILD_JOBS = "$Jobs"
$targetDir = Join-Path $buildRoot 'target'

$lockedArgs = @()
if ($Locked) { $lockedArgs += '--locked' }

function Invoke-Cargo([string[]] $Arguments) {
    $log = Join-Path $buildRoot ('win-build-' + ($Arguments[0] -replace '[^a-z]', '') + '.log')
    Write-Step "cargo $($Arguments -join ' ')"
    # Cargo writes progress and warnings to stderr. Windows PowerShell 5.1 turns any native
    # stderr line into a terminating error under ErrorActionPreference=Stop, so relax it here
    # and decide success from the exit code instead.
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $code = 1
    Push-Location $buildRoot
    try {
        & cargo @Arguments 2>&1 | ForEach-Object { "$_" } | Tee-Object -FilePath $log
        $code = $LASTEXITCODE
    } finally {
        Pop-Location
        $ErrorActionPreference = $previousPreference
    }
    return $code
}

# fs_extra copies the BoringSSL checkout, including the read-only pack files of its .git
# directory. Rust's `fs::remove_dir_all` (used by the btls-sys build script) cannot delete
# read-only files in this toolchain, so the next copy panics with "AlreadyExists". Clear the
# attribute before every build; the build script itself then removes and copies normally.
function Clear-BoringSslReadOnly {
    $sources = Get-ChildItem -Path (Join-Path $targetDir '*\build\btls-sys\*\out\boringssl') -Directory -ErrorAction SilentlyContinue
    foreach ($source in $sources) {
        Get-ChildItem -LiteralPath $source.FullName -Force -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
            if ($_.Attributes -band [IO.FileAttributes]::ReadOnly) {
                $_.Attributes = $_.Attributes -band (-bnot [IO.FileAttributes]::ReadOnly)
            }
        }
    }
}

function Repair-BoringSslSource {
    Clear-BoringSslReadOnly
    $sources = Get-ChildItem -Path (Join-Path $targetDir '*\build\btls-sys\*\out\boringssl') -Directory -ErrorAction SilentlyContinue
    foreach ($source in $sources) {
        Write-Step "Removing stale BoringSSL copy: $($source.FullName)"
        Remove-Item -LiteralPath $source.FullName -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# benchmark's cxx_feature_check runs a small std::regex program. CMake can build it but
# fail to launch it from a subst drive, which aborts configuration. The feature is present
# on every supported MinGW build, so seed the cached answer and configure again.
function Repair-BenchmarkRegexCheck {
    $caches = Get-ChildItem -Path (Join-Path $targetDir '*\build\btls-sys\*\out\build\CMakeCache.txt') -File -ErrorAction SilentlyContinue
    foreach ($cache in $caches) {
        $text = Get-Content -LiteralPath $cache.FullName
        if (-not ($text | Select-String -SimpleMatch 'HAVE_STD_REGEX:BOOL=TRUE' -Quiet)) {
            Write-Step "Seeding HAVE_STD_REGEX in $($cache.FullName)"
            $text -replace '^HAVE_STD_REGEX:BOOL=FALSE', 'HAVE_STD_REGEX:BOOL=TRUE' | Set-Content -LiteralPath $cache.FullName
        }
    }
}

function Invoke-CargoWithRepair([string[]] $Arguments) {
    Clear-BoringSslReadOnly
    $exit = Invoke-Cargo $Arguments
    if ($exit -eq 0) { return 0 }

    $log = Join-Path $buildRoot ('win-build-' + ($Arguments[0] -replace '[^a-z]', '') + '.log')
    $text = Get-Content -LiteralPath $log -Raw -ErrorAction SilentlyContinue
    if ($text -match 'copying failed') {
        Repair-BoringSslSource
        $exit = Invoke-Cargo $Arguments
        if ($exit -eq 0) { return 0 }
        $text = Get-Content -LiteralPath $log -Raw -ErrorAction SilentlyContinue
    }
    if ($text -match 'regular expression backend') {
        Repair-BenchmarkRegexCheck
        $exit = Invoke-Cargo $Arguments
    }
    return $exit
}

function Copy-Payload([string] $FromDirectory, [string] $ToDirectory) {
    $dlls = 'WebView2Loader.dll', 'libstdc++-6.dll', 'libgcc_s_seh-1.dll', 'libwinpthread-1.dll'
    New-Item -ItemType Directory -Force -Path $ToDirectory | Out-Null
    Copy-Item -LiteralPath (Join-Path $FromDirectory 'serein.exe') -Destination $ToDirectory -Force
    foreach ($dll in $dlls) {
        $source = Join-Path $repoRoot "packaging\windows\$dll"
        if (-not (Test-Path -LiteralPath $source)) { throw "Missing packaging file: $source" }
        Copy-Item -LiteralPath $source -Destination $ToDirectory -Force
    }
    Write-Step "Staged runnable build in $ToDirectory"
}

# 4. Requested work.
$exitCode = 0

if ($Check) {
    $arguments = @('check', '-p', 'serein', '--no-default-features') + $lockedArgs
    $exitCode = Invoke-CargoWithRepair $arguments
}

if ($Test) {
    foreach ($arguments in @(
            @('test', '-p', 'ui', '--lib'),
            @('test', '-p', 'serein', '--no-default-features', 'updater'))) {
        if ($exitCode -ne 0) { break }
        $exitCode = Invoke-CargoWithRepair ($arguments + $lockedArgs)
    }
}

if (-not $Check -and -not $Test) {
    $arguments = @('build', '-p', 'serein', '--no-default-features')
    if ($Release) { $arguments += '--release' }
    $arguments += $lockedArgs
    $exitCode = Invoke-CargoWithRepair $arguments
    if ($exitCode -eq 0) {
        $outDir = Join-Path $targetDir $(if ($Release) { 'release' } else { 'debug' })
        Copy-Payload $outDir $outDir
        if (-not $Release -and -not $NoStage) {
            Copy-Payload $outDir 'C:\mt\shared\debug'
        }
    }
}

if ($exitCode -ne 0) {
    throw "Build command failed with exit code $exitCode. See the win-build-*.log file in $buildRoot."
}
Write-Step "OK ($toolchain, jobs $Jobs)"
