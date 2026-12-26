#!/usr/bin/env bash
# Build Bharat Office (--release) on macOS and package a .app bundle + .dmg disk image.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${VERSION:-0.21.0}"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
APP="$OUT_DIR/Bharat Office.app"

echo "==> Building Bharat Office release binary for macOS..."
cargo build --release --manifest-path "$ROOT_DIR/wordcraft/Cargo.toml" -p bharat-office

BIN="$ROOT_DIR/wordcraft/target/release/bharat-office"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/bharat-office"
chmod +x "$APP/Contents/MacOS/bharat-office"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Bharat Office</string>
  <key>CFBundleDisplayName</key><string>Bharat Office</string>
  <key>CFBundleIdentifier</key><string>org.bharatoffice.editor</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleExecutable</key><string>bharat-office</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

if command -v hdiutil >/dev/null 2>&1; then
    DMG="$OUT_DIR/BharatOffice-${VERSION}-macOS.dmg"
    hdiutil create -volname "Bharat Office" -srcfolder "$APP" -ov -format UDZO "$DMG"
    echo "==> Created $DMG"
else
    echo "NOTE: hdiutil not found (run on macOS to emit .dmg); staged bundle at $APP"
fi
