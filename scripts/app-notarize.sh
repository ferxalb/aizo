#!/usr/bin/env bash
# Notarize and staple a signed DMG with Apple's notary service. Fails (exit 3) when credentials are absent: there is no
# fake success and no bypass of Gatekeeper. Credentials, either:
#   AIZO_NOTARY_PROFILE=<keychain profile created with `xcrun notarytool store-credentials`>
#   or AIZO_APPLE_ID + AIZO_TEAM_ID + AIZO_APP_PASSWORD (app-specific password)
set -euo pipefail
DMG="${1:?usage: app-notarize.sh <file.dmg>}"
if [ -n "${AIZO_NOTARY_PROFILE:-}" ]; then
    AUTH=(--keychain-profile "$AIZO_NOTARY_PROFILE")
elif [ -n "${AIZO_APPLE_ID:-}" ] && [ -n "${AIZO_TEAM_ID:-}" ] && [ -n "${AIZO_APP_PASSWORD:-}" ]; then
    AUTH=(--apple-id "$AIZO_APPLE_ID" --team-id "$AIZO_TEAM_ID" --password "$AIZO_APP_PASSWORD")
else
    echo "app-notarize: no notarization credentials configured (see header of this script)" >&2; exit 3
fi
[ "${AIZO_SIGN_IDENTITY:--}" != "-" ] || { echo "app-notarize: refusing to notarize an ad-hoc signed build" >&2; exit 3; }
xcrun notarytool submit "$DMG" "${AUTH[@]}" --wait
xcrun stapler staple "$DMG"
xcrun stapler validate "$DMG"
spctl -a -t open --context context:primary-signature -vv "$DMG"
