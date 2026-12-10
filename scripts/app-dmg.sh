#!/usr/bin/env bash
# Produce build/macos/AiZO-<version>.dmg containing AiZO.app and an /Applications link. Signs the image when a Developer ID is set.
# (hdiutil output embeds timestamps: the DMG is not bit-reproducible; the payload inside is hash-pinned by the manifest.)
set -euo pipefail
[ "$(uname -s)" = Darwin ] || { echo "app-dmg.sh must run on macOS" >&2; exit 2; }
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="${1:-$ROOT/build/macos/AiZO.app}"
[ -d "$APP" ] || { echo "missing $APP: run 'make app' first" >&2; exit 2; }
VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
OUT="${2:-$ROOT/build/macos/AiZO-$VERSION.dmg}"
R="$ROOT/build/macos/dmg-root"
rm -rf "$R" "$OUT"; mkdir -p "$R"
ditto "$APP" "$R/AiZO.app"
ln -s /Applications "$R/Applications"
hdiutil create -volname "AiZO $VERSION" -srcfolder "$R" -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$OUT" >/dev/null
rm -rf "$R"
if [ "${AIZO_SIGN_IDENTITY:--}" != "-" ]; then
    "$ROOT/scripts/app-sign.sh" --file "$OUT"
else
    echo "app-dmg: image is UNSIGNED (no AIZO_SIGN_IDENTITY)" >&2
fi
hdiutil verify "$OUT" >/dev/null && echo "dmg: $OUT ($(du -h "$OUT" | cut -f1)) sha256 $(shasum -a 256 "$OUT" | cut -d' ' -f1)"
