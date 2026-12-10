#!/usr/bin/env bash
# Static verification of an assembled AiZO.app: layout, architecture, minimum OS, dependency closure (no non-system
# dylibs, no Homebrew/MacPorts references), signatures/entitlements, and the payload manifest. Exit 1 on any finding.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck disable=SC1091
. "$ROOT/versions.env"
APP="${1:-$ROOT/build/macos/AiZO.app}"; C="$APP/Contents"; FAIL=0
bad() { echo "FAIL: $*" >&2; FAIL=1; }
ok()  { echo "ok:   $*"; }

for p in MacOS/AiZO "Helpers/AiZO Display.app/Contents/MacOS/qemu-system-x86_64" Info.plist Resources/manifest.json \
         Resources/guest/bzImage Resources/guest/initramfs.cpio.zst Resources/qemu/share/qemu/bios-256k.bin \
         Resources/legal/WRITTEN-OFFER.txt Resources/legal/QEMU-COPYING-GPL-2.0.txt; do
    [ -e "$C/$p" ] && ok "present $p" || bad "missing $p"
done

while IFS= read -r f; do
    file "$f" | grep -q 'Mach-O' || continue
    archs="$(lipo -archs "$f" 2>/dev/null)"
    [ "$archs" = x86_64 ] && ok "arch x86_64: ${f#$C/}" || bad "arch '$archs' (want x86_64): ${f#$C/}"
    minos="$(vtool -show-build "$f" 2>/dev/null | awk '/minos/ {print $2; exit}')"
    if [ -n "$minos" ] && [ "$(printf '%s\n%s\n' "$minos" "$MACOS_MIN_VERSION" | sort -V | tail -1)" != "$MACOS_MIN_VERSION" ]; then
        bad "minos $minos > $MACOS_MIN_VERSION: ${f#$C/}"
    fi
    while IFS= read -r dep; do
        case "$dep" in
            /usr/lib/*|/System/Library/*) ;;
            *) bad "non-system dependency '$dep' in ${f#$C/}" ;;
        esac
    done < <(otool -L "$f" | tail -n +2 | awk '{print $1}')
    if strings -a "$f" | grep -Eq '/(opt/homebrew|usr/local/(Cellar|opt)|opt/local/lib)'; then
        bad "Homebrew/MacPorts path embedded in ${f#$C/}"
    fi
done < <(find "$C" -type f)
[ "$FAIL" = 0 ] && ok "dependency closure: system libraries only"

codesign --verify --deep --strict "$APP" 2>&1 && ok "codesign --verify --deep --strict" || bad "code signature invalid"
codesign -d --entitlements - "$C/Helpers/AiZO Display.app" 2>/dev/null | grep -q 'com.apple.security.hypervisor' \
    && ok "display helper carries com.apple.security.hypervisor" || bad "hypervisor entitlement missing on display helper"
sig="$(codesign -dv "$APP" 2>&1 | awk -F= '/^Signature/ {print $2}')"
echo "info: signature = ${sig:-Developer ID / certificate}"
"$C/MacOS/AiZO" --verify && ok "payload manifest" || bad "payload manifest verification"
du -sh "$APP" | awk '{print "info: bundle size " $1}'
[ "$FAIL" = 0 ] && echo "app-verify: PASS" || { echo "app-verify: FAIL" >&2; exit 1; }
