#!/usr/bin/env bash
# Usage: bundle-macos.sh <target-triple> <arch-label>
#   dist/panda-reader-<version>-macos27-<arch>.zip
#   dist/panda-reader-<version>-macos-<arch>.dmg
#
# Signs with Developer ID + notarizes when APPLE_* secrets are present;
# otherwise ad-hoc signs (fine for CI artifacts, Gatekeeper will warn).
set -euo pipefail

TARGET="$1"
ARCH="$2"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
VERSION="$(bash "$ROOT/.github/scripts/version.sh")"
NAME="panda-reader-${VERSION}-macos-${ARCH}"
UPDATE_ZIP="dist/panda-reader-${VERSION}-macos27-${ARCH}.zip"
APP="dist/RSSwift.app"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/Third-Party-Asset-Licenses/fonts"

cp "target/${TARGET}/release/readers" "$APP/Contents/MacOS/readers"
cp "target/${TARGET}/release/panda-reader-updater" "$APP/Contents/MacOS/panda-reader-updater"
chmod +x "$APP/Contents/MacOS/readers"
chmod +x "$APP/Contents/MacOS/panda-reader-updater"
cp LICENSE "$APP/Contents/Resources/LICENSE.txt"
cp README.md "$APP/Contents/Resources/README.md"
cp THIRD_PARTY_NOTICES.md "$APP/Contents/Resources/THIRD_PARTY_NOTICES.md"
cp THIRD_PARTY_LICENSES.txt "$APP/Contents/Resources/THIRD_PARTY_LICENSES.txt"
cp apps/panda-reader/assets/TTY7-LICENSE "$APP/Contents/Resources/Third-Party-Asset-Licenses/TTY7-LICENSE"
cp apps/panda-reader/assets/fonts/*LICENSE* "$APP/Contents/Resources/Third-Party-Asset-Licenses/fonts/"

cp apps/panda-reader/assets/app-icon.icns "$APP/Contents/Resources/PandaReader.icns"

printf 'APPL????' > "$APP/Contents/PkgInfo"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>RSSwift</string>
    <key>CFBundleDisplayName</key><string>RSSwift</string>
    <key>CFBundleIdentifier</key><string>li.baka.reader</string>
    <key>CFBundleVersion</key><string>${VERSION}</string>
    <key>CFBundleShortVersionString</key><string>${VERSION}</string>
    <key>CFBundleExecutable</key><string>readers</string>
    <key>CFBundleIconFile</key><string>PandaReader</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>LSMinimumSystemVersion</key><string>27.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST

SIGN_ID="${APPLE_SIGNING_IDENTITY:-}"
SIGNING_STATUS="unsigned"
if [[ -n "$SIGN_ID" && -n "${APPLE_CERTIFICATE:-}" ]]; then
  KEYCHAIN="panda-reader-signing.keychain-db"
  KEYCHAIN_PASSWORD="${KEYCHAIN_PASSWORD:-panda-reader-ci}"
  security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
  security set-keychain-settings -lut 21600 "$KEYCHAIN"
  security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
  echo "$APPLE_CERTIFICATE" | base64 --decode > /tmp/panda-reader-cert.p12
  security import /tmp/panda-reader-cert.p12 -k "$KEYCHAIN" \
    -P "${APPLE_CERTIFICATE_PASSWORD:-}" -T /usr/bin/codesign -T /usr/bin/security
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s \
    -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
  security list-keychains -d user -s "$KEYCHAIN" $(security list-keychains -d user | tr -d '"')
  codesign --force --deep --options runtime --sign "$SIGN_ID" "$APP"
  SIGNING_STATUS="Developer ID signed; not notarized"
  if [[ -n "${APPLE_ID:-}" && -n "${APPLE_PASSWORD:-}" && -n "${APPLE_TEAM_ID:-}" ]]; then
    ditto -c -k --keepParent "$APP" /tmp/panda-reader-notarize.zip
    xcrun notarytool submit /tmp/panda-reader-notarize.zip \
      --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
    xcrun stapler staple "$APP"
    SIGNING_STATUS="Developer ID signed and notarized"
  fi
else
  if codesign --force --deep --sign - "$APP"; then
    SIGNING_STATUS="ad-hoc signed; not notarized"
  fi
fi

printf 'macOS artifact signing status: %s\n' "$SIGNING_STATUS" > "dist/${NAME}-signing-status.txt"

# Older updaters look for Readers.app inside the update archive.
UPDATE_STAGE="$(mktemp -d)"
ditto "$APP" "$UPDATE_STAGE/Readers.app"
ditto -c -k --keepParent "$UPDATE_STAGE/Readers.app" "$UPDATE_ZIP"
rm -rf "$UPDATE_STAGE"
test -s "$UPDATE_ZIP"
ZIP_CHECK="$(mktemp -d)"
ditto -x -k "$UPDATE_ZIP" "$ZIP_CHECK"
test -x "$ZIP_CHECK/Readers.app/Contents/MacOS/readers"
test -x "$ZIP_CHECK/Readers.app/Contents/MacOS/panda-reader-updater"
rm -rf "$ZIP_CHECK"

DMG_STAGE="$(mktemp -d)"
cp -R "$APP" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"
hdiutil create -volname "RSSwift" -srcfolder "$DMG_STAGE" -ov -format UDZO "dist/${NAME}.dmg"
rm -rf "$DMG_STAGE"
test -s "dist/${NAME}.dmg"
hdiutil verify "dist/${NAME}.dmg"

echo "OK $UPDATE_ZIP"
echo "OK dist/${NAME}.dmg"
echo "OK dist/${NAME}-signing-status.txt ($SIGNING_STATUS)"
