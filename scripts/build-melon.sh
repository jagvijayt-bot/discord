#!/bin/sh
# Build a local Melon Discord debug app: binary, bundle and signature in one command.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
APP="$ROOT/dist/Melon Discord.app"
BINARY="$ROOT/target/debug/serein"
JOBS=${MELON_JOBS:-4}
IDENTITY=${MELON_SIGNING_IDENTITY:-ddkfi}
if [ -z "${MELON_LOGIN_STORE:-}" ]; then
  case $IDENTITY in
    ddkfi) LOGIN_STORE=file ;;
    *) LOGIN_STORE=keychain ;;
  esac
else
  LOGIN_STORE=$MELON_LOGIN_STORE
fi
ENTITLEMENTS="$ROOT/packaging/macos/voice.entitlements"
OPEN_AFTER=0

usage() {
  cat <<EOF
Usage: scripts/build-melon.sh [--open]

Builds target/debug/serein with the demo feature, assembles
dist/Melon Discord.app, signs it, and verifies the signature.

  --open   launch the bundle after signing

Environment:
  MELON_JOBS               cargo parallelism (default: 4)
  MELON_SIGNING_IDENTITY   codesign identity (default: ddkfi)
  MELON_LOGIN_STORE        file (default for ddkfi) or keychain; see scripts/README.md
EOF
}

fail() {
  echo "build-melon: $*" >&2
  exit 1
}

for arg in "$@"; do
  case $arg in
    --open) OPEN_AFTER=1 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; fail "unknown argument: $arg" ;;
  esac
done

case $JOBS in
  ''|*[!0-9]*) fail "MELON_JOBS must be a positive integer, got '$JOBS'" ;;
esac
[ "$JOBS" -gt 0 ] || fail "MELON_JOBS must be a positive integer, got '$JOBS'"

case $LOGIN_STORE in
  file) FEATURES=demo,local-file-login ;;
  keychain) FEATURES=demo ;;
  *) fail "MELON_LOGIN_STORE must be 'file' or 'keychain', got '$LOGIN_STORE'" ;;
esac

[ -f "$ENTITLEMENTS" ] || fail "missing $ENTITLEMENTS"
[ -f "$ROOT/packaging/macos/Info.plist" ] || fail "missing packaging/macos/Info.plist"
[ -f "$ROOT/packaging/macos/MelonDiscord.icns" ] || fail "missing packaging/macos/MelonDiscord.icns"

# Refuse a symlinked dist so a rebuild cannot escape the repository.
[ ! -L "$ROOT/dist" ] || fail "dist is a symlink; refusing to rebuild through it"
command -v cargo >/dev/null 2>&1 || fail "cargo not found; install Rust 1.100.1 (see scripts/README.md)"

cd "$ROOT"
if [ "$LOGIN_STORE" = file ]; then
  echo "Saved logins: private 0600 file, not encrypted. Set MELON_LOGIN_STORE=keychain for the OS keychain."
fi
echo "Building serein (debug, demo feature, -j $JOBS)..."
cargo rustc -p serein --locked --features "$FEATURES" -j "$JOBS" -- \
  -L native=/Library/Developer/CommandLineTools/usr/lib/swift/macosx

[ -x "$BINARY" ] || fail "cargo did not produce $BINARY"

echo "Assembling $APP..."
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp -f "$BINARY" "$APP/Contents/MacOS/serein"
cp -f "$ROOT/packaging/macos/Info.plist" "$APP/Contents/Info.plist"
cp -f "$ROOT/packaging/macos/MelonDiscord.icns" "$APP/Contents/Resources/MelonDiscord.icns"

if security find-identity -v -p codesigning 2>/dev/null | grep -qF "\"$IDENTITY\""; then
  echo "Signing with '$IDENTITY'..."
  codesign --force --sign "$IDENTITY" --entitlements "$ENTITLEMENTS" "$APP"
else
  echo "build-melon: warning: signing identity '$IDENTITY' was not found." >&2
  echo "build-melon: warning: falling back to an ad-hoc signature; microphone and" >&2
  echo "build-melon: warning: camera permissions will not survive the next rebuild." >&2
  codesign --force --sign - --entitlements "$ENTITLEMENTS" "$APP"
fi

codesign --verify --deep --strict --verbose=2 "$APP"
echo "Bundle: $APP"

if [ "$OPEN_AFTER" -eq 1 ]; then
  open "$APP"
fi
