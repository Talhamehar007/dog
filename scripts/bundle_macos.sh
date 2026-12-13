#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Dog"
APP_BUNDLE="$ROOT_DIR/dist/${APP_NAME}.app"
CONTENTS="$APP_BUNDLE/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RES_DIR="$CONTENTS/Resources"

echo "==> Building release binary..."
cd "$ROOT_DIR"
cargo build --release

BIN_PATH="$ROOT_DIR/target/release/dog"
if [[ ! -f "$BIN_PATH" ]]; then
    echo "Release binary missing at $BIN_PATH" >&2
    exit 1
fi

echo "==> Creating ${APP_NAME}.app bundle..."
rm -rf "$APP_BUNDLE"
mkdir -p "$MACOS_DIR" "$RES_DIR"
cp "$BIN_PATH" "$MACOS_DIR/dog"
chmod +x "$MACOS_DIR/dog"

# Generate minimalist crisp app icon (.icns) via Python + iconutil (no external deps)
ICONSET_DIR="$ROOT_DIR/dist/Dog.iconset"
rm -rf "$ICONSET_DIR"
mkdir -p "$ICONSET_DIR"

python3 - "$ICONSET_DIR" <<'PY'
import math, os, struct, sys, zlib

out_dir = sys.argv[1]

def write_png(path, w, h, pixels):
    def chunk(tag, data):
        return struct.pack("!I", len(data)) + tag + data + struct.pack("!I", zlib.crc32(tag + data) & 0xffffffff)
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        raw.extend(pixels[y * w * 4 : (y + 1) * w * 4])
    ihdr = struct.pack("!IIBBBBB", w, h, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)

def sd_rounded_rect(x, y, bx, by, r):
    qx = abs(x) - bx + r
    qy = abs(y) - by + r
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r

def sd_segment(px, py, ax, ay, bx, by):
    pax, pay = px - ax, py - ay
    bax, bay = bx - ax, by - ay
    h = max(0.0, min(1.0, (pax * bax + pay * bay) / (bax * bax + bay * bay + 1e-12)))
    return math.hypot(pax - bax * h, pay - bay * h)

def render_icon(size):
    buf = bytearray(size * size * 4)
    for py in range(size):
        ny = (py + 0.5) / size * 2.0 - 1.0
        for px in range(size):
            nx = (px + 0.5) / size * 2.0 - 1.0
            d_box = sd_rounded_rect(nx, ny, 0.86, 0.86, 0.36)
            aa = 2.0 / size
            alpha = max(0.0, min(1.0, 0.5 - d_box / aa))
            if alpha <= 0.0:
                continue

            # Subtle vertical warm-obsidian gradient
            t = (ny + 1.0) * 0.5
            r = 0x1a * (1.0 - t) + 0x10 * t
            g = 0x1e * (1.0 - t) + 0x12 * t
            b = 0x26 * (1.0 - t) + 0x17 * t

            # Subtle inner border ring
            ring = max(0.0, min(1.0, 1.0 - abs(d_box + 0.03) / (0.015 + aa)))
            r = r * (1.0 - 0.18 * ring) + 0xdc * (0.18 * ring)
            g = g * (1.0 - 0.18 * ring) + 0xa2 * (0.18 * ring)
            b = b * (1.0 - 0.18 * ring) + 0x5c * (0.18 * ring)

            # Geometric minimalist Dog ear + prompt mark (`>_` + playful canine ears silhouette)
            stroke = 0.075
            d1 = sd_segment(nx, ny, -0.44, -0.26, -0.10, 0.04)
            d2 = sd_segment(nx, ny, -0.10, 0.04, -0.44, 0.34)
            d3 = sd_segment(nx, ny, 0.06, 0.34, 0.48, 0.34)
            # Small ear-accent chevron top-right
            d4 = sd_segment(nx, ny, 0.12, -0.14, 0.28, -0.36)
            d5 = sd_segment(nx, ny, 0.28, -0.36, 0.44, -0.14)
            d_glyph = min(d1, d2, d3, d4, d5) - stroke
            g_cov = max(0.0, min(1.0, 0.5 - d_glyph / aa))

            if g_cov > 0.0:
                # Warm amber foreground
                r = r * (1.0 - g_cov) + 0xe5 * g_cov
                g = g * (1.0 - g_cov) + 0xa8 * g_cov
                b = b * (1.0 - g_cov) + 0x5c * g_cov

            idx = (py * size + px) * 4
            buf[idx] = int(max(0, min(255, r)))
            buf[idx + 1] = int(max(0, min(255, g)))
            buf[idx + 2] = int(max(0, min(255, b)))
            buf[idx + 3] = int(max(0, min(255, alpha * 255.0)))
    return buf

sizes = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
]
for name, sz in sizes:
    write_png(os.path.join(out_dir, name), sz, sz, render_icon(sz))
PY

if command -v iconutil >/dev/null 2>&1; then
    iconutil -c icns "$ICONSET_DIR" -o "$RES_DIR/Dog.icns"
fi
rm -rf "$ICONSET_DIR"

cat > "$CONTENTS/Info.plist" <<'PLIST'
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
    <string>com.abu.dog</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Dog</string>
    <key>CFBundleDisplayName</key>
    <string>Dog</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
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

mkdir -p "$HOME/.local/bin"
ln -sf "$BIN_PATH" "$HOME/.local/bin/dog"

echo "==> Done!"
echo "    Binary:  $BIN_PATH"
echo "    App:     $APP_BUNDLE"
echo "    CLI:     $HOME/.local/bin/dog"
