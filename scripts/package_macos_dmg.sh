#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# Banana Browser — Native macOS .app Bundle & Compressed UDZO .dmg Packager
# Usage: bash scripts/package_macos_dmg.sh <binary_path> <output_dmg_path> [version]
# ==============================================================================

BIN_PATH="${1:?Missing Mach-O binary path}"
OUT_DMG="${2:?Missing output .dmg path}"
VERSION="${3:-$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')}"

APP_NAME="Banana Browser"
BUNDLE_ID="vn.deta.duongbirken.bananabrowser"
EXEC_NAME="banana-browser"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
ICNS_PATH="${ROOT_DIR}/assets/BananaBrowser.icns"

STAGE_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/banana_dmg_stage.XXXXXX")"
DMG_SRC="${STAGE_ROOT}/dmg_root"
APP_DIR="${DMG_SRC}/${APP_NAME}.app"
CONTENTS_DIR="${APP_DIR}/Contents"
MACOS_DIR="${CONTENTS_DIR}/MacOS"
RESOURCES_DIR="${CONTENTS_DIR}/Resources"

cleanup() {
  rm -rf "${STAGE_ROOT}"
}
trap cleanup EXIT

mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}"

cp "${BIN_PATH}" "${MACOS_DIR}/${EXEC_NAME}"
chmod 755 "${MACOS_DIR}/${EXEC_NAME}"

if [[ -f "${ICNS_PATH}" ]]; then
  cp "${ICNS_PATH}" "${RESOURCES_DIR}/BananaBrowser.icns"
fi

cat > "${CONTENTS_DIR}/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleExecutable</key>
  <string>${EXEC_NAME}</string>
  <key>CFBundleIconFile</key>
  <string>BananaBrowser.icns</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.productivity</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key>
  <true/>
  <key>NSHumanReadableCopyright</key>
  <string>Copyright © 2026 Duong Birken (MIT License)</string>
  <key>NSAppTransportSecurity</key>
  <dict>
    <key>NSAllowsArbitraryLoads</key>
    <true/>
    <key>NSAllowsArbitraryLoadsInWebContent</key>
    <true/>
    <key>NSAllowsLocalNetworking</key>
    <true/>
  </dict>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key>
      <string>Web site URL</string>
      <key>CFBundleURLSchemes</key>
      <array>
        <string>http</string>
        <string>https</string>
      </array>
    </dict>
  </array>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key>
      <string>HTML Document</string>
      <key>CFBundleTypeRole</key>
      <string>Viewer</string>
      <key>LSItemContentTypes</key>
      <array>
        <string>public.html</string>
        <string>public.xhtml</string>
        <string>com.adobe.pdf</string>
      </array>
    </dict>
  </array>
</dict>
</plist>
EOF

# Mandatory on Apple Silicon (arm64): apply deep ad-hoc signature so AMFI executes cleanly
codesign --force --deep --sign - "${APP_DIR}"
codesign --verify --deep --strict "${APP_DIR}"

# Add standard /Applications drag-and-drop symlink inside the DMG window
ln -s /Applications "${DMG_SRC}/Applications"

mkdir -p "$(dirname "${OUT_DMG}")"
rm -f "${OUT_DMG}"

hdiutil create \
  -volname "${APP_NAME}" \
  -srcfolder "${DMG_SRC}" \
  -ov \
  -format UDZO \
  "${OUT_DMG}"

# Also emit a notarization-friendly .app.zip if requested via BANANA_ZIP_OUT
if [[ -n "${BANANA_ZIP_OUT:-}" ]]; then
  rm -f "${BANANA_ZIP_OUT}"
  ditto -c -k --sequesterRsrc --keepParent "${APP_DIR}" "${BANANA_ZIP_OUT}"
fi

echo "✅ Packaged ${OUT_DMG} ($(du -h "${OUT_DMG}" | cut -f1))"
