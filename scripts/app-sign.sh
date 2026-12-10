#!/usr/bin/env bash
# Code-sign AiZO.app components. Usage: app-sign.sh <AiZO.app> inner|outer     |    app-sign.sh --file <path>
# AIZO_SIGN_IDENTITY: unset or "-" = ad-hoc (local/dev build, NOT distributable: Gatekeeper will refuse it on other Macs);
#                     otherwise a "Developer ID Application: ..." identity from the keychain (hardened runtime + timestamp).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PK="$ROOT/packaging/macos"
ID="${AIZO_SIGN_IDENTITY:--}"
if [ "$ID" = "-" ]; then
    FLAGS=(--force --sign -)
    echo "app-sign: AD-HOC signature (no Developer ID) -> development build only" >&2
else
    FLAGS=(--force --sign "$ID" --options runtime --timestamp)
fi
case "${1:-}" in
    --file) codesign "${FLAGS[@]}" "$2" ;;
    *)
        APP="${1:?usage: app-sign.sh <AiZO.app> inner|outer}"
        case "${2:-}" in
            inner) codesign "${FLAGS[@]}" --entitlements "$PK/Display.entitlements" "$APP/Contents/Helpers/AiZO Display.app" ;;
            outer) codesign "${FLAGS[@]}" --entitlements "$PK/AiZO.entitlements" "$APP" ;;
            *) echo "usage: app-sign.sh <AiZO.app> inner|outer" >&2; exit 2 ;;
        esac ;;
esac
