#!/usr/bin/env bash
# Build Bharat Office (--release) and package a Linux .deb (and optional .AppImage).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${VERSION:-0.21.0}"
ARCH="${ARCH:-amd64}"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
PKG_ROOT="$OUT_DIR/bharat-office_${VERSION}_${ARCH}"

echo "==> Building Bharat Office release binary..."
cargo build --release --offline --manifest-path "$ROOT_DIR/wordcraft/Cargo.toml" -p bharat-office

BIN="$ROOT_DIR/wordcraft/target/release/bharat-office"
ICON="$ROOT_DIR/wordcraft/packaging/linux/bharat-office-icon.png"

rm -rf "$PKG_ROOT"
mkdir -p "$PKG_ROOT/DEBIAN" \
         "$PKG_ROOT/usr/bin" \
         "$PKG_ROOT/usr/share/applications" \
         "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps"

install -m 0755 "$BIN" "$PKG_ROOT/usr/bin/bharat-office"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$PKG_ROOT/usr/bin/bharat-office" || true
fi
install -m 0644 "$ICON" "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps/bharat-office.png"

cat > "$PKG_ROOT/usr/share/applications/org.bharatoffice.editor.desktop" <<EOF
[Desktop Entry]
Name=Bharat Office
Comment=India's custom Tricolour MS Office–style suite (Writer, Calc, Slides, Notes, Mail, Base)
Exec=/usr/bin/bharat-office %F
Icon=bharat-office
Terminal=false
Type=Application
Categories=Office;WordProcessor;Spreadsheet;Presentation;
StartupWMClass=org.bharatoffice.editor
MimeType=application/vnd.openxmlformats-officedocument.wordprocessingml.document;application/vnd.ms-word.document.macroEnabled.12;application/vnd.openxmlformats-officedocument.wordprocessingml.template;application/vnd.ms-word.template.macroEnabled.12;application/msword;application/msword-template;application/vnd.oasis.opendocument.text;application/vnd.oasis.opendocument.text-template;application/rtf;text/rtf;text/plain;text/markdown;text/x-tex;text/html;application/x-hwp;application/vnd.openxmlformats-officedocument.spreadsheetml.sheet;application/vnd.ms-excel.sheet.macroEnabled.12;application/vnd.openxmlformats-officedocument.spreadsheetml.template;application/vnd.ms-excel.template.macroEnabled.12;application/vnd.ms-excel;application/vnd.oasis.opendocument.spreadsheet;text/csv;text/tab-separated-values;application/vnd.openxmlformats-officedocument.presentationml.presentation;application/vnd.ms-powerpoint.presentation.macroEnabled.12;application/vnd.openxmlformats-officedocument.presentationml.slideshow;application/vnd.openxmlformats-officedocument.presentationml.template;application/vnd.ms-powerpoint;application/vnd.oasis.opendocument.presentation;application/pdf;application/vnd.ms-officetheme;
EOF

cat > "$PKG_ROOT/DEBIAN/control" <<EOF
Package: bharat-office
Version: $VERSION
Section: editors
Priority: optional
Architecture: $ARCH
Maintainer: Bharat Office Contributors
Recommends: libreoffice-calc
Description: Bharat Office — Sovereign Indian Office Suite
 Pure-Rust MS Office-style Writer and Excel-compatible Bharat Calc spreadsheet
 engine with native .xlsx styling/charts, INR formatting, and optional LibreOffice PDF export.
EOF

if command -v dpkg-deb >/dev/null 2>&1; then
    dpkg-deb --build --root-owner-group "$PKG_ROOT" "$OUT_DIR/bharat-office_${VERSION}_${ARCH}.deb"
    echo "==> Created $OUT_DIR/bharat-office_${VERSION}_${ARCH}.deb"
else
    echo "NOTE: dpkg-deb not found; staged package directory at $PKG_ROOT"
fi

if command -v appimagetool >/dev/null 2>&1; then
    APPDIR="$OUT_DIR/BharatOffice.AppDir"
    rm -rf "$APPDIR"
    mkdir -p "$APPDIR/usr/bin"
    cp "$BIN" "$APPDIR/usr/bin/bharat-office"
    cp "$ICON" "$APPDIR/bharat-office.png"
    cp "$PKG_ROOT/usr/share/applications/org.bharatoffice.editor.desktop" "$APPDIR/bharat-office.desktop"
    printf '#!/bin/sh\nexec "$APPDIR/usr/bin/bharat-office" "$@"\n' > "$APPDIR/AppRun"
    chmod +x "$APPDIR/AppRun"
    appimagetool "$APPDIR" "$OUT_DIR/BharatOffice-${VERSION}-x86_64.AppImage"
    echo "==> Created $OUT_DIR/BharatOffice-${VERSION}-x86_64.AppImage"
fi
