#!/bin/sh
# Copy the Melon Discord icon into the app bundle. The upstream .icon appearance
# variants are not generated yet; the ICNS works on every supported macOS version.
set -eu
resources="$1"
mkdir -p "$resources"
cp packaging/macos/MelonDiscord.icns "$resources/MelonDiscord.icns"
