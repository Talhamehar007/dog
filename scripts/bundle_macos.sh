#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Dog"
VERSION="$(sed -nE 's/^version = "([^"]+)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n 1)"
ARCH="$(uname -m)"
DIST_DIR="$ROOT_DIR/dist"
RELEASE_DIR="$DIST_DIR/release"
APP_BUNDLE="$DIST_DIR/${APP_NAME}.app"
CONTENTS="$APP_BUNDLE/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RES_DIR="$CONTENTS/Resources"
LOGO_PNG="$ROOT_DIR/assets/logo.png"

echo "==> Building ${APP_NAME} v${VERSION} (${ARCH}) release binary..."
cd "$ROOT_DIR"
cargo build --release

BIN_PATH="$ROOT_DIR/target/release/dog"
if [[ ! -f "$BIN_PATH" ]]; then
    echo "Release binary missing at $BIN_PATH" >&2
    exit 1
fi

echo "==> Creating ${APP_NAME}.app bundle..."
rm -rf "$APP_BUNDLE" "$RELEASE_DIR"
mkdir -p "$MACOS_DIR" "$RES_DIR" "$RELEASE_DIR"
cp "$BIN_PATH" "$MACOS_DIR/dog"
chmod +x "$MACOS_DIR/dog"

# Generate multi-resolution Dog.icns from assets/logo.png
ICONSET_DIR="$DIST_DIR/Dog.iconset"
rm -rf "$ICONSET_DIR"
mkdir -p "$ICONSET_DIR"

if [[ -f "$LOGO_PNG" ]] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    sips -z 16 16     "$LOGO_PNG" --out "$ICONSET_DIR/icon_16x16.png"      >/dev/null
    sips -z 32 32     "$LOGO_PNG" --out "$ICONSET_DIR/icon_16x16@2x.png"   >/dev/null
    sips -z 32 32     "$LOGO_PNG" --out "$ICONSET_DIR/icon_32x32.png"      >/dev/null
    sips -z 64 64     "$LOGO_PNG" --out "$ICONSET_DIR/icon_32x32@2x.png"   >/dev/null
    sips -z 128 128   "$LOGO_PNG" --out "$ICONSET_DIR/icon_128x128.png"    >/dev/null
    sips -z 256 256   "$LOGO_PNG" --out "$ICONSET_DIR/icon_128x128@2x.png" >/dev/null
    sips -z 256 256   "$LOGO_PNG" --out "$ICONSET_DIR/icon_256x256.png"    >/dev/null
    sips -z 512 512   "$LOGO_PNG" --out "$ICONSET_DIR/icon_256x256@2x.png" >/dev/null
    sips -z 512 512   "$LOGO_PNG" --out "$ICONSET_DIR/icon_512x512.png"    >/dev/null
    sips -z 1024 1024 "$LOGO_PNG" --out "$ICONSET_DIR/icon_512x512@2x.png" >/dev/null
    iconutil -c icns "$ICONSET_DIR" -o "$RES_DIR/Dog.icns"
fi
rm -rf "$ICONSET_DIR"

cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>dog</string>
    <key>CFBundleIconFile</key>
    <string>Dog.icns</string>
    <key>CFBundleIdentifier</key>
    <string>com.talhamehar007.dog</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Dog</string>
    <key>CFBundleDisplayName</key>
    <string>Dog</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>
            <string>Source Code</string>
            <key>CFBundleTypeRole</key>
            <string>Editor</string>
            <key>LSHandlerRank</key>
            <string>Alternate</string>
            <key>LSItemContentTypes</key>
            <array>
                <string>public.source-code</string>
                <string>public.plain-text</string>
                <string>public.text</string>
                <string>public.script</string>
                <string>public.json</string>
                <string>public.yaml</string>
                <string>public.xml</string>
                <string>public.data</string>
            </array>
        </dict>
    </array>
</dict>
</plist>
PLIST

# Ad-hoc sign the app bundle so macOS Gatekeeper / local launch stays clean
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$APP_BUNDLE" >/dev/null 2>&1 || true
fi

echo "==> Packaging release artifacts for v${VERSION}..."

# 1. macOS .app.zip (preserving macOS resource forks & permissions)
APP_ZIP="$RELEASE_DIR/Dog-${VERSION}-macos-${ARCH}.app.zip"
ditto -c -k --sequesterRsrc --keepParent "$APP_BUNDLE" "$APP_ZIP"

# 2. macOS .dmg installer (Dog.app + /Applications symlink)
DMG_STAGE="$DIST_DIR/dmg-stage"
DMG_PATH="$RELEASE_DIR/Dog-${VERSION}-macos-${ARCH}.dmg"
rm -rf "$DMG_STAGE" "$DMG_PATH"
mkdir -p "$DMG_STAGE"
cp -R "$APP_BUNDLE" "$DMG_STAGE/Dog.app"
ln -s /Applications "$DMG_STAGE/Applications"
hdiutil create -volname "Dog ${VERSION}" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null
rm -rf "$DMG_STAGE"

# 3. Standalone CLI tarball
TARGET_TRIPLE="${ARCH}-apple-darwin"
[[ "$ARCH" == "arm64" ]] && TARGET_TRIPLE="aarch64-apple-darwin"
CLI_STAGE="$DIST_DIR/dog-${VERSION}-${TARGET_TRIPLE}"
CLI_TAR="$RELEASE_DIR/dog-${VERSION}-${TARGET_TRIPLE}.tar.gz"
rm -rf "$CLI_STAGE" "$CLI_TAR"
mkdir -p "$CLI_STAGE"
cp "$BIN_PATH" "$CLI_STAGE/dog"
cp "$ROOT_DIR/README.md" "$ROOT_DIR/LICENSE" "$CLI_STAGE/"
tar -czf "$CLI_TAR" -C "$DIST_DIR" "dog-${VERSION}-${TARGET_TRIPLE}"
rm -rf "$CLI_STAGE"

# 4. SHA-256 Checksums
(
    cd "$RELEASE_DIR"
    shasum -a 256 \
        "Dog-${VERSION}-macos-${ARCH}.dmg" \
        "Dog-${VERSION}-macos-${ARCH}.app.zip" \
        "dog-${VERSION}-${TARGET_TRIPLE}.tar.gz" \
        > SHA256SUMS.txt
)

# Refresh local CLI symlink
mkdir -p "$HOME/.local/bin"
ln -sf "$BIN_PATH" "$HOME/.local/bin/dog"

echo "==> Release packaging complete:"
ls -lh "$RELEASE_DIR"
cat "$RELEASE_DIR/SHA256SUMS.txt"
