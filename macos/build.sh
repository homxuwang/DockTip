#!/bin/zsh
# Builds DockTip.app for macOS (Apple Silicon + Intel universal binary, macOS 14+).
set -euo pipefail
cd "$(dirname "$0")"

APP="build/DockTip.app"
rm -rf build
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

for arch in arm64 x86_64; do
  swiftc -O -wmo -target ${arch}-apple-macos14.0 -o build/DockTip-${arch} Sources/*.swift
done
lipo -create build/DockTip-arm64 build/DockTip-x86_64 -output "$APP/Contents/MacOS/DockTip"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>DockTip</string>
    <key>CFBundleDisplayName</key><string>DockTip</string>
    <key>CFBundleIdentifier</key><string>local.docktip</string>
    <key>CFBundleExecutable</key><string>DockTip</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

echo "Built: $APP"
