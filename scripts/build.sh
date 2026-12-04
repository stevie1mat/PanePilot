#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
CARGO_BIN="${CARGO_BIN:-$HOME/.cargo/bin/cargo}"
# The app itself runs on macOS 14; the Swift helper below is built for the
# host SDK because Apple's Foundation Models need macOS 26 at runtime.
MACOSX_DEPLOYMENT_TARGET=14.0 "$CARGO_BIN" build --release --offline
APP="dist/PanePilot.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" dist/releases
cp target/release/panepilot "$APP/Contents/MacOS/PanePilot"
mkdir -p target/swift-cache
xcrun swiftc -parse-as-library -O -module-cache-path target/swift-cache bridge/AppleAI.swift -o "$APP/Contents/MacOS/AppleAI"
codesign --force --sign - "$APP/Contents/MacOS/AppleAI"
cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>PanePilot</string>
<key>CFBundleDisplayName</key><string>PanePilot</string>
<key>CFBundleIdentifier</key><string>local.windowcraft.desktop</string>
<key>CFBundleExecutable</key><string>PanePilot</string>
<key>CFBundleIconFile</key><string>PanePilot</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0.0</string>
<key>CFBundleVersion</key><string>100</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
if [ ! -f target/Brand.pdf ] || [ ! -f target/PanePilot.icns ] || [ scripts/Icon.swift -nt target/PanePilot.icns ]; then
  xcrun swiftc -module-cache-path target/swift-cache scripts/Icon.swift -o target/icon-generator
  target/icon-generator target/icon.png target/Brand.pdf
  mkdir -p target/PanePilot.iconset
  for size in 16 32 128 256 512; do
    sips -z "$size" "$size" target/icon.png --out "target/PanePilot.iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" target/icon.png --out "target/PanePilot.iconset/icon_${size}x${size}@2x.png" >/dev/null
  done
  iconutil -c icns target/PanePilot.iconset -o target/PanePilot.icns
fi
cp target/PanePilot.icns "$APP/Contents/Resources/PanePilot.icns"
cp target/Brand.pdf "$APP/Contents/Resources/Brand.pdf"
codesign --force --sign - --identifier local.windowcraft.desktop --requirements '=designated => identifier "local.windowcraft.desktop"' "$APP"
printf 'Built %s/%s\n' "$PWD" "$APP"
