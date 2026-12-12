#!/usr/bin/env bash
set -euo pipefail

TAG="${1:-v1.6.1}"
VERSION="${TAG#v}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="${ROOT}/dist-macos"
APP="${DIST}/Rustamic.app"
DMG_STAGE="${DIST}/dmg-stage"
OUT_DMG="${ROOT}/Rustamic-${TAG}-macos-universal.dmg"

rm -rf "${DIST}"
mkdir -p "${APP}/Contents/MacOS" "${APP}/Contents/Resources" "${DMG_STAGE}"

# 1. Build Universal Binary (Apple Silicon arm64 + Intel x86_64)
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
lipo -create \
  "${ROOT}/target/aarch64-apple-darwin/release/dynamic-rust" \
  "${ROOT}/target/x86_64-apple-darwin/release/dynamic-rust" \
  -output "${APP}/Contents/MacOS/Rustamic"
chmod +x "${APP}/Contents/MacOS/Rustamic"

# 2. Generate AppIcon.icns from icons/icon.png
ICONSET="${DIST}/AppIcon.iconset"
mkdir -p "${ICONSET}"
SRC_ICON="${ROOT}/icons/icon.png"
for sz in 16 32 128 256 512; do
  sips -z "${sz}" "${sz}" "${SRC_ICON}" --out "${ICONSET}/icon_${sz}x${sz}.png" >/dev/null
  sz2=$((sz * 2))
  sips -z "${sz2}" "${sz2}" "${SRC_ICON}" --out "${ICONSET}/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "${ICONSET}" -o "${APP}/Contents/Resources/AppIcon.icns"

# 3. Write Info.plist (LSUIElement = true keeps Rustamic out of Dock)
cat > "${APP}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>Rustamic</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>com.vietthai104.rustamic</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Rustamic</string>
  <key>CFBundleDisplayName</key>
  <string>Rustamic</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>LSUIElement</key>
  <true/>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSAppleEventsUsageDescription</key>
  <string>Rustamic uses Apple Events to read Now Playing track metadata and control Spotify, Apple Music, and browser music tabs.</string>
</dict>
</plist>
EOF

# 4. Ad-hoc sign (free distribution outside the Mac App Store)
codesign --force --deep --sign - "${APP}"

# 5. Package Universal .dmg with Applications drag-install link
cp -R "${APP}" "${DMG_STAGE}/"
ln -s /Applications "${DMG_STAGE}/Applications"
rm -f "${OUT_DMG}"
hdiutil create -volname "Rustamic ${TAG}" -srcfolder "${DMG_STAGE}" -ov -format UDZO "${OUT_DMG}"

echo "Built macOS Universal DMG: ${OUT_DMG}"
