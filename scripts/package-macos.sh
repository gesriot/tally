#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage:
  ./scripts/package-macos.sh [--skip-build]

Builds the macOS desktop app and DMG:
  1. turns assets/icon.png into a squircle icon.icns;
  2. builds target/release/tally-ui unless --skip-build is used;
  3. creates dist/Tally.app;
  4. creates dist/Tally.app.zip;
  5. creates dist/Tally.dmg and verifies it with hdiutil.

The window and tray icons are already compiled into the binary from
assets/icon-window.png and assets/icon-tray.png (scripts/make-icons.py).
Finder and the Dock read Contents/Resources/icon.icns instead. This script
makes that file from the same source picture.

assets/icon.png is an opaque square. The navy field is part of the picture:
the tray fades into it, so a flat light/dark flood fill (the one in GetData's
packaging script) either leaves blotches or eats the lower rim. Corners are
clipped to the same squircle as scripts/make-icons.py, and the field stays.

Environment overrides:
  APP_NAME=Tally
  BINARY_NAME=tally-ui
  BUNDLE_ID=com.tally.app
  ICON_PNG=assets/icon.png
  ICON_CORNER_RADIUS_RATIO=0.2237
  DIST_DIR=dist
USAGE
}

for arg in "$@"; do
  case "$arg" in
    --help|-h)
      usage
      exit 0
      ;;
    --skip-build)
      SKIP_BUILD=1
      ;;
    *)
      echo "error: unknown argument: $arg" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "error: this script must run on macOS" >&2
  exit 1
fi

APP_NAME="${APP_NAME:-Tally}"
BINARY_NAME="${BINARY_NAME:-tally-ui}"
BUNDLE_ID="${BUNDLE_ID:-com.tally.app}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BINARY_PATH="${BINARY_PATH:-$ROOT_DIR/target/release/$BINARY_NAME}"
PACKAGE_VERSION="$(awk -F '"' '/^version = / { print $2; exit }' "$ROOT_DIR/Cargo.toml")"
MACOS_DIR="$ROOT_DIR/macos"
ICON_PNG="${ICON_PNG:-$ROOT_DIR/assets/icon.png}"
ICON_ROUNDED_PNG="${ICON_ROUNDED_PNG:-$MACOS_DIR/icon-rounded.png}"
ICON_RUNTIME_PNG="${ICON_RUNTIME_PNG:-$MACOS_DIR/icon-runtime.png}"
ICON_ICNS="${ICON_ICNS:-$MACOS_DIR/icon.icns}"
# Same ratio as scripts/make-icons.py, so the Dock icon matches the window icon.
ICON_CORNER_RADIUS_RATIO="${ICON_CORNER_RADIUS_RATIO:-0.2237}"
DIST_DIR="${DIST_DIR:-$ROOT_DIR/dist}"
APP_DIR="$DIST_DIR/$APP_NAME.app"
ZIP_PATH="$DIST_DIR/$APP_NAME.app.zip"
DMG_PATH="$DIST_DIR/$APP_NAME.dmg"

if [[ ! -f "$ICON_PNG" ]]; then
  echo "error: source icon not found: $ICON_PNG" >&2
  exit 1
fi

if [[ -z "$PACKAGE_VERSION" ]]; then
  echo "error: package version not found in Cargo.toml" >&2
  exit 1
fi

mkdir -p "$DIST_DIR" "$MACOS_DIR"
rm -rf "$APP_DIR" "$ZIP_PATH" "$DMG_PATH"

python3 - "$ICON_PNG" "$ICON_ROUNDED_PNG" "$ICON_RUNTIME_PNG" "$ICON_ICNS" "$ICON_CORNER_RADIUS_RATIO" <<'PY'
import sys
from pathlib import Path

try:
    from PIL import Image, ImageChops, ImageDraw
except ModuleNotFoundError:
    print("error: python3 Pillow package is required to convert icon.png to icon.icns", file=sys.stderr)
    sys.exit(1)

src = Path(sys.argv[1])
rounded_dst = Path(sys.argv[2])
runtime_dst = Path(sys.argv[3])
icns_dst = Path(sys.argv[4])
corner_radius_ratio = float(sys.argv[5])
if not 0 < corner_radius_ratio < 0.5:
    print("error: ICON_CORNER_RADIUS_RATIO must be between 0 and 0.5", file=sys.stderr)
    sys.exit(1)

def rounded_mask(size, ratio):
    # Draw 4x larger and downscale so the squircle edge is antialiased.
    scale = 4
    mask_size = size * scale
    mask = Image.new("L", (mask_size, mask_size), 0)
    radius = int(round(size * ratio * scale))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask_size - 1, mask_size - 1), radius=radius, fill=255)
    return mask.resize((size, size), Image.Resampling.LANCZOS)

image = Image.open(src).convert("RGBA")
side = max(image.size)
canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
canvas.alpha_composite(image, ((side - image.width) // 2, (side - image.height) // 2))
canvas.putalpha(ImageChops.multiply(canvas.getchannel("A"), rounded_mask(side, corner_radius_ratio)))
if canvas.getpixel((0, 0))[3] != 0 or canvas.getpixel((side - 1, side - 1))[3] != 0:
    print("error: icon corners are not transparent after rounding", file=sys.stderr)
    sys.exit(1)

rounded_dst.parent.mkdir(parents=True, exist_ok=True)
canvas.save(rounded_dst)
runtime_icon = canvas.resize((1024, 1024), Image.Resampling.LANCZOS)
runtime_icon.save(runtime_dst)
runtime_icon.save(
    icns_dst,
    format="ICNS",
    sizes=[(16, 16), (32, 32), (64, 64), (128, 128), (256, 256), (512, 512), (1024, 1024)],
)
PY

if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
  (cd "$ROOT_DIR" && cargo build --release -p tally-ui --bin tally-ui)
fi

if [[ ! -x "$BINARY_PATH" ]]; then
  echo "error: built binary not found or not executable: $BINARY_PATH" >&2
  echo "Build it first, for example: cargo build --release -p tally-ui --bin tally-ui" >&2
  exit 1
fi

mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BINARY_PATH" "$APP_DIR/Contents/MacOS/$APP_NAME"
chmod 755 "$APP_DIR/Contents/MacOS/$APP_NAME"
cp "$ICON_ICNS" "$APP_DIR/Contents/Resources/icon.icns"

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDisplayName</key>
	<string>$APP_NAME</string>
	<key>CFBundleExecutable</key>
	<string>$APP_NAME</string>
	<key>CFBundleIconFile</key>
	<string>icon.icns</string>
	<key>CFBundleIdentifier</key>
	<string>$BUNDLE_ID</string>
	<key>CFBundleName</key>
	<string>$APP_NAME</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$PACKAGE_VERSION</string>
	<key>CFBundleVersion</key>
	<string>$PACKAGE_VERSION</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
PLIST

plutil -lint "$APP_DIR/Contents/Info.plist" >/dev/null
xattr -cr "$APP_DIR" 2>/dev/null || true
# Ad-hoc signature so Finder can launch a locally built app.
codesign --force --sign - "$APP_DIR"

(
  cd "$DIST_DIR"
  COPYFILE_DISABLE=1 zip -qry -X "$APP_NAME.app.zip" "$APP_NAME.app"
)

DMG_STAGE="$(mktemp -d /tmp/tally-dmg.XXXXXX)"
cleanup() {
  rm -rf "$DMG_STAGE"
}
trap cleanup EXIT

cp -R "$APP_DIR" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"
COPYFILE_DISABLE=1 hdiutil create -volname "$APP_NAME" -srcfolder "$DMG_STAGE" -fs HFS+ -format UDZO -ov "$DMG_PATH" >/dev/null
hdiutil verify "$DMG_PATH" >/dev/null

echo "App: $APP_DIR"
echo "Zip: $ZIP_PATH"
echo "DMG: $DMG_PATH"
