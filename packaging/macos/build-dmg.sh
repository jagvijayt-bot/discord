#!/bin/bash
# Build the branded Melon Discord .dmg from a packaged .app bundle.
#
# Two calling conventions are supported:
#   packaging/macos/build-dmg.sh "<app_path>" "<output_dmg_path>" [version]   # xtask package, release.yml
#   packaging/macos/build-dmg.sh --app PATH --out DIR --name FILE.dmg [--version VER]
#
# Uses only built-in macOS tools: ditto, hdiutil, SetFile, tiffutil, plutil,
# PlistBuddy, osascript, codesign, shasum. The Finder layout step is best-effort
# and time-boxed, so headless CI can never hang.

set -euo pipefail

# xtask invokes this through `sh`; re-exec under bash so the parsing below behaves.
if [ -z "${BASH_VERSION:-}" ]; then
	exec /bin/bash "$0" "$@"
fi

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)

APP_PATH=""
OUT_DIR=""
DMG_NAME=""
OUTPUT_DMG=""
VERSION=""
ARCH_INPUT=""
LAYOUT_REQUEST=""
POS_APP=""
POS_OUT=""
POS_VERSION=""

TMP_DIR=""
RW_IMAGE=""
RW_MOUNT=""
RW_DEVICE=""
RO_MOUNT=""
RO_DEVICE=""
VOL_NAME=""

say() { printf 'build-dmg: %s\n' "$*"; }
warn() { printf 'build-dmg: warning: %s\n' "$*" >&2; }
die() {
	printf 'build-dmg: error: %s\n' "$*" >&2
	exit 1
}

usage() {
	cat <<'EOF'
Usage:
  build-dmg.sh "<app_path>" "<output_dmg_path>" [version]   positional (xtask, release.yml)
  build-dmg.sh [options]                                    flag based

Options:
  --app PATH             Packaged .app bundle to ship
  --out DIR              Output directory (used with --name, or a generated name)
  --name FILE.dmg        Output file name, placed in --out (or the current directory)
  --output FULL.dmg      Exact output path (wins over --out/--name)
  --version VER          Version embedded in the volume name (default: app Info.plist)
  --arch TAG             ARM64 | X64 | Universal (default: host architecture)
  --layout               Force Finder icon layout even when unattended
  --no-layout            Skip Finder layout (headless CI)
  -h, --help             Show this help

Environment:
  MELON_DMG_LAYOUT=auto|always|never   Finder layout policy (default: auto)
  MELON_DMG_LAYOUT_TIMEOUT=25          Seconds before the AppleScript is abandoned
  MELON_DMG_SIGN_IDENTITY=NAME         Also codesign the finished .dmg

The image contains "Melon Discord.app", an "Applications" symlink, the branded
Retina background and the volume icon from packaging/macos/MelonDiscord.icns.
EOF
}

need_value() {
	if [ "$#" -lt 2 ] || [ -z "${2:-}" ]; then
		die "option $1 requires a value"
	fi
}

while [ "$#" -gt 0 ]; do
	case "$1" in
	--app)
		need_value "$@"
		APP_PATH=$2
		shift 2
		;;
	--out)
		need_value "$@"
		OUT_DIR=$2
		shift 2
		;;
	--name)
		need_value "$@"
		DMG_NAME=$2
		shift 2
		;;
	--output)
		need_value "$@"
		OUTPUT_DMG=$2
		shift 2
		;;
	--version)
		need_value "$@"
		VERSION=$2
		shift 2
		;;
	--arch)
		need_value "$@"
		ARCH_INPUT=$2
		shift 2
		;;
	--layout)
		LAYOUT_REQUEST=always
		shift
		;;
	--no-layout)
		LAYOUT_REQUEST=never
		shift
		;;
	-h | --help)
		usage
		exit 0
		;;
	--)
		shift
		while [ "$#" -gt 0 ]; do
			if [ -z "$POS_APP" ]; then
				POS_APP=$1
			elif [ -z "$POS_OUT" ]; then
				POS_OUT=$1
			elif [ -z "$POS_VERSION" ]; then
				POS_VERSION=$1
			else
				die "unexpected argument: $1"
			fi
			shift
		done
		;;
	-*)
		die "unknown option: $1 (try --help)"
		;;
	*)
		if [ -z "$POS_APP" ]; then
			POS_APP=$1
		elif [ -z "$POS_OUT" ]; then
			POS_OUT=$1
		elif [ -z "$POS_VERSION" ]; then
			POS_VERSION=$1
		else
			die "unexpected argument: $1"
		fi
		shift
		;;
	esac
done

# Positional arguments fill anything the flags left unset.
[ -n "$APP_PATH" ] || APP_PATH=$POS_APP
[ -n "$VERSION" ] || VERSION=$POS_VERSION
if [ -z "$OUTPUT_DMG" ] && [ -z "$DMG_NAME" ] && [ -n "$POS_OUT" ]; then
	case "$POS_OUT" in
	*.dmg) OUTPUT_DMG=$POS_OUT ;;
	*) OUT_DIR=$POS_OUT ;;
	esac
fi

[ -n "$APP_PATH" ] || die "missing application path (see --help)"
[ -d "$APP_PATH" ] || die "app bundle not found: $APP_PATH"
case "$APP_PATH" in
*.app) ;;
*) warn "path does not end in .app: $APP_PATH" ;;
esac
[ -d "$APP_PATH/Contents/MacOS" ] || die "not a macOS app bundle (no Contents/MacOS): $APP_PATH"
[ -f "$APP_PATH/Contents/Info.plist" ] || die "missing $APP_PATH/Contents/Info.plist"
if command -v plutil >/dev/null 2>&1; then
	plutil -lint "$APP_PATH/Contents/Info.plist" >/dev/null || die "invalid Info.plist in $APP_PATH"
fi

case "$APP_PATH" in
/*) ;;
*) APP_PATH="$PWD/$APP_PATH" ;;
esac
APP_PATH=${APP_PATH%/}
APP_BASENAME=$(basename "$APP_PATH")

# Version: explicit, positional, Info.plist, then a safe fallback.
if [ -z "$VERSION" ] && [ -f "$APP_PATH/Contents/Info.plist" ]; then
	VERSION=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' \
		"$APP_PATH/Contents/Info.plist" 2>/dev/null || true)
fi
VERSION=${VERSION#v}
VERSION=$(printf '%s' "$VERSION" | tr -cd 'A-Za-z0-9._-')
VERSION=${VERSION:-1.0.0}
VOL_NAME="Melon Discord $VERSION"

if [ -z "$ARCH_INPUT" ]; then
	case "$(uname -m)" in
	arm64) ARCH_INPUT=ARM64 ;;
	x86_64) ARCH_INPUT=X64 ;;
	*) ARCH_INPUT=Universal ;;
	esac
fi
case "$(printf '%s' "$ARCH_INPUT" | tr '[:upper:]' '[:lower:]')" in
arm64 | aarch64) ARCH_TAG=ARM64 ;;
x64 | x86_64 | amd64) ARCH_TAG=X64 ;;
universal) ARCH_TAG=Universal ;;
*) die "unknown architecture: $ARCH_INPUT (use ARM64, X64 or Universal)" ;;
esac

if [ -z "$OUTPUT_DMG" ]; then
	[ -n "$DMG_NAME" ] || DMG_NAME="melon-discord-$VERSION-macOS-$ARCH_TAG.dmg"
	case "$DMG_NAME" in
	*.dmg) ;;
	*) DMG_NAME="$DMG_NAME.dmg" ;;
	esac
	if [ -n "$OUT_DIR" ]; then
		OUTPUT_DMG="$OUT_DIR/$DMG_NAME"
	else
		OUTPUT_DMG="$DMG_NAME"
	fi
fi
case "$OUTPUT_DMG" in
/*) ;;
*) OUTPUT_DMG="$PWD/$OUTPUT_DMG" ;;
esac

# Layout policy: flags beat the environment variable.
LAYOUT_MODE=${MELON_DMG_LAYOUT:-auto}
LAYOUT_TIMEOUT=${MELON_DMG_LAYOUT_TIMEOUT:-25}
SIGN_IDENTITY=${MELON_DMG_SIGN_IDENTITY:-}

if [ -n "$LAYOUT_REQUEST" ]; then
	LAYOUT_MODE=$LAYOUT_REQUEST
else
	case "$LAYOUT_MODE" in
	always | never | auto) ;;
	*)
		warn "unknown MELON_DMG_LAYOUT='$LAYOUT_MODE', using auto"
		LAYOUT_MODE=auto
		;;
	esac
fi

case "$LAYOUT_TIMEOUT" in
'' | *[!0-9]*)
	warn "invalid MELON_DMG_LAYOUT_TIMEOUT, using 25"
	LAYOUT_TIMEOUT=25
	;;
esac
[ "$LAYOUT_TIMEOUT" -gt 0 ] || LAYOUT_TIMEOUT=25

RUN_LAYOUT=0
case "$LAYOUT_MODE" in
always) RUN_LAYOUT=1 ;;
never) RUN_LAYOUT=0 ;;
auto)
	if [ "$(launchctl managername 2>/dev/null || true)" = "Aqua" ]; then
		RUN_LAYOUT=1
	fi
	;;
esac

for tool in hdiutil ditto; do
	command -v "$tool" >/dev/null 2>&1 || die "$tool is required"
done

mkdir -p "$(dirname -- "$OUTPUT_DMG")"

TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/melon-dmg.XXXXXX") || die "could not create a temporary directory"
# Resolve symlinked temp roots (/var -> /private/var) so hdiutil paths match.
TMP_DIR=$(cd "$TMP_DIR" && pwd -P)
RW_IMAGE="$TMP_DIR/melon-discord-rw.dmg"

# --- Helpers ---

# Attaches an image, recording the mounted device (and mount point, for RW).
ATTACH_DEVICE=""
ATTACH_MOUNT=""
attach_image() {
	local output
	output=$(hdiutil attach "$@") || return 1
	# hdiutil pads the columns with spaces inside each tab field.
	ATTACH_DEVICE=$(printf '%s\n' "$output" | awk -F'\t' '
		$1 ~ /^\/dev\/disk/ { device = $1 }
		END { gsub(/[[:space:]]+$/, "", device); print device }')
	ATTACH_MOUNT=$(printf '%s\n' "$output" | awk -F'\t' '
		NF >= 3 && $3 ~ /^\// { mount = $3 }
		END { gsub(/[[:space:]]+$/, "", mount); print mount }')
	[ -n "$ATTACH_DEVICE" ] && [ -n "$ATTACH_MOUNT" ] || return 1
	return 0
}

is_mounted() {
	local target=$1 mounts
	mounts=$(mount)
	case "$mounts" in
	*" on $target ("*) return 0 ;;
	esac
	return 1
}

detach_device() {
	local mountpoint=$1 device=${2:-}
	local attempt
	for attempt in 1 2 3 4 5 6 7 8; do
		is_mounted "$mountpoint" || return 0
		if [ -n "$device" ]; then
			hdiutil detach "$device" -quiet >/dev/null 2>&1 ||
				hdiutil detach "$mountpoint" -quiet >/dev/null 2>&1 || true
		else
			hdiutil detach "$mountpoint" -quiet >/dev/null 2>&1 || true
		fi
		sleep 1
	done
	warn "volume at $mountpoint is busy; forcing detach"
	if [ -n "$device" ]; then
		hdiutil detach "$device" -force >/dev/null 2>&1 ||
			hdiutil detach "$mountpoint" -force >/dev/null 2>&1 || true
	else
		hdiutil detach "$mountpoint" -force >/dev/null 2>&1 || true
	fi
	sleep 1
	if is_mounted "$mountpoint"; then
		return 1
	fi
	return 0
}

run_with_timeout() {
	local limit=$1
	shift
	local steps=$((limit * 10))
	local waited=0
	local pid
	"$@" &
	pid=$!
	while kill -0 "$pid" 2>/dev/null; do
		if [ "$waited" -ge "$steps" ]; then
			kill -TERM "$pid" 2>/dev/null || true
			sleep 1
			kill -KILL "$pid" 2>/dev/null || true
			wait "$pid" 2>/dev/null || true
			return 124
		fi
		sleep 0.1
		waited=$((waited + 1))
	done
	wait "$pid"
}

cleanup() {
	local status=$? mounts
	trap - EXIT INT TERM HUP
	set +e
	if [ -n "$RO_MOUNT" ]; then
		detach_device "$RO_MOUNT" "$RO_DEVICE" >/dev/null 2>&1
	fi
	if [ -n "$RW_MOUNT" ]; then
		detach_device "$RW_MOUNT" "$RW_DEVICE" >/dev/null 2>&1
	fi
	if [ -n "$VOL_NAME" ] && is_mounted "/Volumes/$VOL_NAME"; then
		detach_device "/Volumes/$VOL_NAME" >/dev/null 2>&1
	fi
	# Never delete a temp tree that still backs a mounted image.
	mounts=$(mount 2>/dev/null || true)
	if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
		case "$mounts" in
		*"$TMP_DIR"*) ;;
		*) rm -rf "$TMP_DIR" ;;
		esac
	fi
	exit "$status"
}
trap cleanup EXIT INT TERM HUP

# --- Stale mounts ---

if [ -d "/Volumes/$VOL_NAME" ]; then
	warn "detaching stale volume /Volumes/$VOL_NAME"
	detach_device "/Volumes/$VOL_NAME" || die "could not detach /Volumes/$VOL_NAME"
fi

# --- Stage the payload ---

STAGE="$TMP_DIR/stage"
mkdir -p "$STAGE/.background"

say "staging $APP_BASENAME for $VOL_NAME"
ditto "$APP_PATH" "$STAGE/$APP_BASENAME"

ICON_SOURCE="$SCRIPT_DIR/MelonDiscord.icns"
if [ -f "$ICON_SOURCE" ]; then
	cp "$ICON_SOURCE" "$STAGE/.VolumeIcon.icns"
else
	warn "missing $ICON_SOURCE; the volume will use the default icon"
fi

PNG_1X="$SCRIPT_DIR/dmg-background.png"
PNG_2X="$SCRIPT_DIR/dmg-background@2x.png"
if [ ! -f "$PNG_1X" ] && command -v swift >/dev/null 2>&1; then
	say "background art missing; rendering it now"
	swift "$SCRIPT_DIR/make-dmg-background.swift" || warn "background generation failed"
fi

BACKGROUND_REF=""
if [ -f "$PNG_1X" ]; then
	if [ -f "$PNG_2X" ] && command -v tiffutil >/dev/null 2>&1 &&
		tiffutil -cathidpicheck "$PNG_1X" "$PNG_2X" -out "$STAGE/.background/background.tiff" >/dev/null 2>&1; then
		BACKGROUND_REF=".background:background.tiff"
	else
		warn "tiffutil could not combine 1x+2x art; falling back to the 1x PNG"
		if cp "$PNG_1X" "$STAGE/.background/background.png"; then
			BACKGROUND_REF=".background:background.png"
		else
			warn "could not copy the background art"
		fi
	fi
else
	warn "no background art found; keeping the Finder default"
fi

# --- Writable UDRW image ---

say "creating writable disk image"
hdiutil create -srcfolder "$STAGE" -fs HFS+ -format UDRW -volname "$VOL_NAME" \
	-ov "$RW_IMAGE" >/dev/null || die "hdiutil create failed"

attach_image -readwrite -noverify -noautoopen "$RW_IMAGE" || die "could not mount the writable image"
RW_DEVICE=$ATTACH_DEVICE
RW_MOUNT=$ATTACH_MOUNT
[ -d "$RW_MOUNT" ] || die "could not locate the mounted writable image at $RW_MOUNT"

ln -s /Applications "$RW_MOUNT/Applications"

if [ -f "$RW_MOUNT/.VolumeIcon.icns" ] && command -v SetFile >/dev/null 2>&1; then
	SetFile -a C "$RW_MOUNT" 2>/dev/null || warn "could not set the volume's custom-icon bit"
	SetFile -a V "$RW_MOUNT/.VolumeIcon.icns" 2>/dev/null || true
elif ! command -v SetFile >/dev/null 2>&1; then
	warn "SetFile is unavailable; the volume icon bit was not set"
fi

# --- Finder layout (best effort, never fatal) ---

if [ "$RUN_LAYOUT" -eq 1 ]; then
	cat >"$TMP_DIR/layout.applescript" <<'APPLESCRIPT'
on run argv
	set volumeName to item 1 of argv
	set appName to item 2 of argv
	set backgroundRef to item 3 of argv
	tell application "Finder"
		tell disk volumeName
			open
			set current view of container window to icon view
			set toolbar visible of container window to false
			set statusbar visible of container window to false
			set the bounds of container window to {200, 140, 860, 560}
			set viewOptions to the icon view options of container window
			set arrangement of viewOptions to not arranged
			set icon size of viewOptions to 128
			set text size of viewOptions to 13
			if backgroundRef is not "" then
				try
					set background picture of viewOptions to file backgroundRef
				end try
			end if
			try
				set position of item appName of container window to {180, 210}
			end try
			try
				set position of item "Applications" of container window to {480, 210}
			end try
			close container window
			open
			update without registering applications
			delay 1
			close container window
		end tell
	end tell
end run
APPLESCRIPT

	say "applying Finder layout (${LAYOUT_TIMEOUT}s limit)"
	layout_status=0
	run_with_timeout "$LAYOUT_TIMEOUT" osascript "$TMP_DIR/layout.applescript" \
		"$VOL_NAME" "$APP_BASENAME" "$BACKGROUND_REF" >/dev/null 2>&1 || layout_status=$?
	case "$layout_status" in
	0)
		# Finder writes .DS_Store asynchronously after the window closes.
		poll=0
		while [ ! -f "$RW_MOUNT/.DS_Store" ] && [ "$poll" -lt 50 ]; do
			sleep 0.1
			poll=$((poll + 1))
		done
		if [ -f "$RW_MOUNT/.DS_Store" ]; then
			say "Finder layout saved"
		else
			warn "Finder did not save a .DS_Store; the image keeps the default layout"
		fi
		;;
	124) warn "Finder layout timed out after ${LAYOUT_TIMEOUT}s; continuing without it" ;;
	*) warn "Finder layout failed (exit $layout_status); continuing without it" ;;
	esac
else
	say "skipping Finder layout (MELON_DMG_LAYOUT=$LAYOUT_MODE)"
fi

sync

# --- Detach, compress, verify ---

say "detaching writable image"
detach_device "$RW_MOUNT" "$RW_DEVICE" || die "could not detach $RW_MOUNT"
RW_DEVICE=""
RW_MOUNT=""
# Disk arbitration can hold the image for a moment after a forced detach.
sleep 1

say "compressing image (UDZO, zlib-level=9)"
rm -f "$OUTPUT_DMG"
CONVERT_LOG="$TMP_DIR/convert.log"
converted=0
for attempt in 1 2 3 4 5; do
	if hdiutil convert "$RW_IMAGE" -format UDZO -imagekey zlib-level=9 -ov \
		-o "$OUTPUT_DMG" >/dev/null 2>"$CONVERT_LOG"; then
		converted=1
		break
	fi
	warn "hdiutil convert attempt $attempt failed; retrying"
	sleep 2
done
if [ "$converted" -ne 1 ]; then
	cat "$CONVERT_LOG" >&2 || true
	die "hdiutil convert failed for $RW_IMAGE"
fi

say "verifying image data"
hdiutil verify "$OUTPUT_DMG" >/dev/null || die "hdiutil verify failed for $OUTPUT_DMG"

# --- Read-only content assertions ---

RO_MOUNT="$TMP_DIR/verify-mount"
mkdir -p "$RO_MOUNT"
attach_image -readonly -noverify -noautoopen -nobrowse -mountpoint "$RO_MOUNT" \
	"$OUTPUT_DMG" || die "could not remount $OUTPUT_DMG for verification"
RO_DEVICE=$ATTACH_DEVICE

APP_IN_IMAGE="$RO_MOUNT/$APP_BASENAME"
[ -d "$APP_IN_IMAGE" ] || die "image is missing $APP_BASENAME"

BINARY="$APP_IN_IMAGE/Contents/MacOS/serein"
[ -x "$BINARY" ] || die "image is missing the serein executable (expected $APP_BASENAME/Contents/MacOS/serein)"
[ -f "$APP_IN_IMAGE/Contents/Info.plist" ] || die "image app bundle is missing Contents/Info.plist"

LINK_TARGET=$(readlink "$RO_MOUNT/Applications" 2>/dev/null || true)
[ "$LINK_TARGET" = "/Applications" ] || die "image Applications link points to '${LINK_TARGET:-nothing}', expected /Applications"

if codesign --verify --strict "$APP_IN_IMAGE" >/dev/null 2>&1; then
	say "code signature verified"
else
	signature_info=$(codesign -vv -d "$APP_IN_IMAGE" 2>&1 || true)
	case "$signature_info" in
	*"not signed at all"* | *"code object is not signed"*)
		warn "app bundle is unsigned (development build); skipping the signature assertion"
		;;
	*)
		die "code signature verification failed: $signature_info"
		;;
	esac
fi

say "detaching verification mount"
detach_device "$RO_MOUNT" "$RO_DEVICE" || die "could not detach the verification mount"
RO_DEVICE=""
RO_MOUNT=""

# --- Optional DMG signing ---

if [ -n "$SIGN_IDENTITY" ]; then
	say "signing $OUTPUT_DMG as '$SIGN_IDENTITY'"
	codesign --force --timestamp --sign "$SIGN_IDENTITY" "$OUTPUT_DMG"
	codesign --verify --strict "$OUTPUT_DMG" || die "codesign --verify failed for the dmg"
fi

# --- Report ---

BYTES=$(stat -f%z "$OUTPUT_DMG")
HUMAN=$(du -h "$OUTPUT_DMG" | awk '{print $1}')
CHECKSUM=$(shasum -a 256 "$OUTPUT_DMG" | awk '{print $1}')

printf 'DMG: %s\n' "$OUTPUT_DMG"
printf 'Size: %s (%s bytes)\n' "$HUMAN" "$BYTES"
printf 'SHA-256: %s\n' "$CHECKSUM"
