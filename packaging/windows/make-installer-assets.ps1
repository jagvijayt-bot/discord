<#
.SYNOPSIS
    Generates the Melon Discord installer artwork from the Melon brand master.

.DESCRIPTION
    Reads assets/brand/melon-icon-rounded-1024.png and writes:

    * packaging/windows/Melon.ico                  - installer and uninstaller icon
    * packaging/windows/branding/installer-header.bmp      - 150x57 MUI header image
    * packaging/windows/branding/installer-welcome.bmp     - 164x314 welcome/finish side art
    * packaging/windows/branding/installer-welcome-uninstall.bmp - uninstaller side art

    The palette is the melon_night() palette from crates/ui/src/design.rs. The script
    only needs Windows PowerShell 5.1 and System.Drawing, so every Windows build host
    can reproduce the same files. Output is deterministic for a given logo and font set.

    Run it directly after changing the logo, or let build-installer.ps1 call it when the
    generated files are missing (or with -Force).
#>
[CmdletBinding()]
param(
    [string]$SourceLogo,
    [string]$BrandingDirectory,
    [string]$IconPath,
    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing

$windowsDirectory = $PSScriptRoot
$repositoryRoot = Split-Path -Parent (Split-Path -Parent $windowsDirectory)

if (-not $SourceLogo) { $SourceLogo = Join-Path $repositoryRoot 'assets\brand\melon-icon-rounded-1024.png' }
if (-not $BrandingDirectory) { $BrandingDirectory = Join-Path $windowsDirectory 'branding' }
if (-not $IconPath) { $IconPath = Join-Path $windowsDirectory 'Melon.ico' }

if (-not (Test-Path -LiteralPath $SourceLogo)) {
    throw "Melon logo not found: $SourceLogo"
}

# melon_night() from crates/ui/src/design.rs.
$Palette = @{
    Background   = [System.Drawing.ColorTranslator]::FromHtml('#0C110C')
    Deep         = [System.Drawing.ColorTranslator]::FromHtml('#070A08')
    Panel        = [System.Drawing.ColorTranslator]::FromHtml('#111710')
    Raised       = [System.Drawing.ColorTranslator]::FromHtml('#141C13')
    Border       = [System.Drawing.ColorTranslator]::FromHtml('#22301E')
    Glow         = [System.Drawing.ColorTranslator]::FromHtml('#22401C')
    TextStrong   = [System.Drawing.ColorTranslator]::FromHtml('#ECE8DD')
    Text         = [System.Drawing.ColorTranslator]::FromHtml('#DCD8CD')
    Muted        = [System.Drawing.ColorTranslator]::FromHtml('#9AA694')
    Accent       = [System.Drawing.ColorTranslator]::FromHtml('#8FD14F')
}

function New-MelonFont {
    param([string]$Family, [float]$Size, [System.Drawing.FontStyle]$Style)
    try {
        return New-Object System.Drawing.Font -ArgumentList $Family, $Size, $Style, ([System.Drawing.GraphicsUnit]::Point)
    } catch {
        return New-Object System.Drawing.Font -ArgumentList 'Arial', $Size, $Style, ([System.Drawing.GraphicsUnit]::Point)
    }
}

function Set-HighQualityDrawing {
    param([System.Drawing.Graphics]$Graphics)
    $Graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $Graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $Graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $Graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $Graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
}

function New-ScaledBitmap {
    param([System.Drawing.Image]$Source, [int]$Width, [int]$Height)
    $bitmap = New-Object System.Drawing.Bitmap -ArgumentList $Width, $Height, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        Set-HighQualityDrawing $graphics
        $graphics.Clear([System.Drawing.Color]::Transparent)
        $graphics.DrawImage($Source, 0, 0, $Width, $Height)
    } finally {
        $graphics.Dispose()
    }
    return $bitmap
}

# ICO entries are written as uncompressed 32bpp DIBs. Unlike PNG-compressed entries,
# 32bpp DIBs are read by every Windows version and by NSIS's own icon parser.
function Write-MelonIcon {
    param(
        [System.Drawing.Image]$Source,
        [string]$Path,
        [int[]]$Sizes = @(16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
    )

    $entries = New-Object System.Collections.Generic.List[object]
    foreach ($size in $Sizes) {
        $bitmap = New-ScaledBitmap -Source $Source -Width $size -Height $size
        try {
            $data = $bitmap.LockBits(
                (New-Object System.Drawing.Rectangle -ArgumentList 0, 0, $size, $size),
                [System.Drawing.Imaging.ImageLockMode]::ReadOnly,
                [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
            try {
                $stride = $data.Stride
                $buffer = New-Object byte[] ($stride * $size)
                [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $buffer, 0, $buffer.Length)
            } finally {
                $bitmap.UnlockBits($data)
            }

            $pixels = New-Object System.Collections.Generic.List[byte] ($size * $size * 4)
            # DIB rows are stored bottom-up and BGRA is already the memory layout.
            for ($row = $size - 1; $row -ge 0; $row--) {
                $offset = $row * $stride
                for ($column = 0; $column -lt $size * 4; $column++) {
                    $pixels.Add($buffer[$offset + $column])
                }
            }

            $maskStride = [int]([Math]::Ceiling($size / 32.0) * 4)
            $mask = New-Object byte[] ($maskStride * $size) # all zero: alpha channel decides

            $stream = New-Object System.IO.MemoryStream
            $writer = New-Object System.IO.BinaryWriter $stream
            try {
                # BITMAPINFOHEADER with doubled height to cover the colour and mask planes.
                $writer.Write([int]40)
                $writer.Write([int]$size)
                $writer.Write([int]($size * 2))
                $writer.Write([int16]1)
                $writer.Write([int16]32)
                $writer.Write([int]0) # BI_RGB
                $writer.Write([int]($size * $size * 4))
                $writer.Write([int]0)
                $writer.Write([int]0)
                $writer.Write([int]0)
                $writer.Write([int]0)
                $writer.Write($pixels.ToArray())
                $writer.Write($mask)
                $writer.Flush()
                $entries.Add([pscustomobject]@{ Size = $size; Bytes = $stream.ToArray() })
            } finally {
                $writer.Dispose()
                $stream.Dispose()
            }
        } finally {
            $bitmap.Dispose()
        }
    }

    $directory = Split-Path -Parent $Path
    if ($directory -and -not (Test-Path -LiteralPath $directory)) {
        New-Item -ItemType Directory -Force -Path $directory | Out-Null
    }

    $output = [System.IO.File]::Create($Path)
    try {
        $writer = New-Object System.IO.BinaryWriter $output
        try {
            $writer.Write([int16]0) # reserved
            $writer.Write([int16]1) # type: icon
            $writer.Write([int16]$entries.Count)
            $offset = 6 + (16 * $entries.Count)
            foreach ($entry in $entries) {
                $dimension = if ($entry.Size -ge 256) { 0 } else { $entry.Size }
                $writer.Write([byte]$dimension)
                $writer.Write([byte]$dimension)
                $writer.Write([byte]0) # palette entries
                $writer.Write([byte]0) # reserved
                $writer.Write([int16]1) # colour planes
                $writer.Write([int16]32) # bits per pixel
                $writer.Write([int]$entry.Bytes.Length)
                $writer.Write([int]$offset)
                $offset += $entry.Bytes.Length
            }
            foreach ($entry in $entries) {
                $writer.Write($entry.Bytes)
            }
        } finally {
            $writer.Dispose()
        }
    } finally {
        $output.Dispose()
    }
}

function Add-SoftGlow {
    param(
        [System.Drawing.Graphics]$Graphics,
        [int]$CenterX,
        [int]$CenterY,
        [int]$Radius,
        [System.Drawing.Color]$Color
    )
    for ($ring = 24; $ring -ge 1; $ring--) {
        $size = [int]($Radius * $ring / 12)
        $alpha = [int](3 + (26 * (1.0 - ($ring / 24.0))))
        $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb($alpha, $Color))
        try {
            $Graphics.FillEllipse($brush, $CenterX - $size, $CenterY - $size, $size * 2, $size * 2)
        } finally {
            $brush.Dispose()
        }
    }
}

function Write-HeaderBitmap {
    param([System.Drawing.Image]$Source, [string]$Path)

    $bitmap = New-Object System.Drawing.Bitmap -ArgumentList 150, 57, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        Set-HighQualityDrawing $graphics
        $bounds = New-Object System.Drawing.Rectangle -ArgumentList 0, 0, 150, 57
        $background = New-Object System.Drawing.Drawing2D.LinearGradientBrush -ArgumentList $bounds, $Palette.Background, $Palette.Raised, 0.0
        try {
            $graphics.FillRectangle($background, $bounds)
        } finally {
            $background.Dispose()
        }

        Add-SoftGlow -Graphics $graphics -CenterX 122 -CenterY 28 -Radius 46 -Color $Palette.Glow

        # Thin accent rule keeps the mark tied to the dark header bar.
        $rule = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(90, $Palette.Accent))
        try {
            $graphics.FillRectangle($rule, 92, 55, 52, 1)
        } finally {
            $rule.Dispose()
        }

        $graphics.DrawImage($Source, 106, 8, 41, 41)
    } finally {
        $graphics.Dispose()
        $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Bmp)
        $bitmap.Dispose()
    }
}

function Write-WelcomeBitmap {
    param([System.Drawing.Image]$Source, [string]$Path, [string]$Caption)

    $bitmap = New-Object System.Drawing.Bitmap -ArgumentList 164, 314, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        Set-HighQualityDrawing $graphics
        $bounds = New-Object System.Drawing.Rectangle -ArgumentList 0, 0, 164, 314
        $background = New-Object System.Drawing.Drawing2D.LinearGradientBrush -ArgumentList $bounds, $Palette.Panel, $Palette.Deep, 90.0
        try {
            $graphics.FillRectangle($background, $bounds)
        } finally {
            $background.Dispose()
        }

        Add-SoftGlow -Graphics $graphics -CenterX 82 -CenterY 118 -Radius 104 -Color $Palette.Glow

        # A faint melon-rind vignette at the bottom, subtle enough to sit under text.
        $bottom = New-Object System.Drawing.Rectangle -ArgumentList 0, 232, 164, 82
        $bottomBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush -ArgumentList $bottom,
            ([System.Drawing.Color]::FromArgb(0, $Palette.Glow)), ([System.Drawing.Color]::FromArgb(64, $Palette.Glow)), 90.0
        try {
            $graphics.FillRectangle($bottomBrush, $bottom)
        } finally {
            $bottomBrush.Dispose()
        }

        $graphics.DrawImage($Source, 34, 44, 96, 96)

        $accent = New-Object System.Drawing.SolidBrush $Palette.Accent
        try {
            $graphics.FillRectangle($accent, 68, 158, 28, 3)
        } finally {
            $accent.Dispose()
        }

        $center = New-Object System.Drawing.StringFormat
        try {
            $center.Alignment = [System.Drawing.StringAlignment]::Center
            $center.LineAlignment = [System.Drawing.StringAlignment]::Near

            $strong = New-Object System.Drawing.SolidBrush $Palette.TextStrong
            try {
                $font = New-MelonFont -Family 'Segoe UI Semibold' -Size 13 -Style ([System.Drawing.FontStyle]::Regular)
                try {
                    $layout = New-Object System.Drawing.RectangleF -ArgumentList 0, 172, 164, 26
                    $graphics.DrawString('Melon Discord', $font, $strong, $layout, $center)
                } finally {
                    $font.Dispose()
                }
            } finally {
                $strong.Dispose()
            }

            $muted = New-Object System.Drawing.SolidBrush $Palette.Muted
            try {
                $font = New-MelonFont -Family 'Segoe UI' -Size 7.5 -Style ([System.Drawing.FontStyle]::Regular)
                try {
                    $layout = New-Object System.Drawing.RectangleF -ArgumentList 8, 198, 148, 40
                    $graphics.DrawString($Caption, $font, $muted, $layout, $center)
                    $layout = New-Object System.Drawing.RectangleF -ArgumentList 0, 286, 164, 18
                    $graphics.DrawString('github.com/melondevv/discord', $font, $muted, $layout, $center)
                } finally {
                    $font.Dispose()
                }
            } finally {
                $muted.Dispose()
            }
        } finally {
            $center.Dispose()
        }
    } finally {
        $graphics.Dispose()
        $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Bmp)
        $bitmap.Dispose()
    }
}

New-Item -ItemType Directory -Force -Path $BrandingDirectory | Out-Null

$logo = [System.Drawing.Image]::FromFile((Resolve-Path -LiteralPath $SourceLogo).Path)
try {
    $targets = @(
        $IconPath,
        (Join-Path $BrandingDirectory 'installer-header.bmp'),
        (Join-Path $BrandingDirectory 'installer-welcome.bmp'),
        (Join-Path $BrandingDirectory 'installer-welcome-uninstall.bmp')
    )
    if (-not $Force) {
        $missing = $targets | Where-Object { -not (Test-Path -LiteralPath $_) }
        if (-not $missing) {
            Write-Host "Installer artwork is up to date. Use -Force to regenerate."
            return
        }
    }

    Write-MelonIcon -Source $logo -Path $IconPath
    Write-HeaderBitmap -Source $logo -Path (Join-Path $BrandingDirectory 'installer-header.bmp')
    Write-WelcomeBitmap -Source $logo -Path (Join-Path $BrandingDirectory 'installer-welcome.bmp') `
        -Caption "A native Discord client for Windows.`nNo browser underneath."
    Write-WelcomeBitmap -Source $logo -Path (Join-Path $BrandingDirectory 'installer-welcome-uninstall.bmp') `
        -Caption "Your chats stay on this PC.`nNothing is uploaded."
} finally {
    $logo.Dispose()
}

foreach ($path in @(
        $IconPath,
        (Join-Path $BrandingDirectory 'installer-header.bmp'),
        (Join-Path $BrandingDirectory 'installer-welcome.bmp'),
        (Join-Path $BrandingDirectory 'installer-welcome-uninstall.bmp'))) {
    $file = Get-Item -LiteralPath $path
    Write-Host ("Wrote {0} ({1:N0} bytes)" -f $file.FullName, $file.Length)
}
