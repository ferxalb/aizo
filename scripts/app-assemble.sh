#!/usr/bin/env bash
# Assemble build/macos/AiZO.app from: the Rust host (built here), the pinned QEMU stage (scripts/qemu-macos.sh) and the
# guest artifacts built on Linux (artifacts/bzImage-min + initramfs-gfx.cpio.zst, checked against artifacts/GUEST.sha256).
# Nothing generated is committed (AGENTS.md #8).
set -euo pipefail
[ "$(uname -s)" = Darwin ] || { echo "app-assemble.sh must run on macOS" >&2; exit 2; }
# shellcheck disable=SC1091
. "$(dirname "$0")/common.sh"
M="$BUILD/macos"; STAGE="$M/qemu-stage"; APP="$M/AiZO.app"; C="$APP/Contents"; PK="$ROOT/packaging/macos"
export MACOSX_DEPLOYMENT_TARGET="$MACOS_MIN_VERSION"

[ -x "$STAGE/bin/qemu-system-x86_64" ] || { echo "missing $STAGE: run 'make app-qemu' first" >&2; exit 2; }
[ -f "$ART/GUEST.sha256" ] || { echo "missing artifacts/GUEST.sha256: run 'make guest-manifest' (after building the guest on Linux)" >&2; exit 2; }
( cd "$ART" && shasum -a 256 -c GUEST.sha256 ) || { echo "guest artifacts do not match GUEST.sha256" >&2; exit 1; }

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/runtime/Cargo.toml" | head -1)"
BUILDNO="${AIZO_BUILD_NUMBER:-$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 1)}"
( cd "$ROOT/runtime" && cargo build --release -p aizo-host )

rm -rf "$APP"
mkdir -p "$C/MacOS" "$C/Resources/guest" "$C/Resources/qemu/share" "$C/Resources/legal" \
         "$C/Helpers/AiZO Display.app/Contents/MacOS" "$C/Helpers/AiZO Display.app/Contents/Resources"
install -m 0755 "$ROOT/runtime/target/release/aizo-app" "$C/MacOS/AiZO"
install -m 0755 "$STAGE/bin/qemu-system-x86_64" "$C/Helpers/AiZO Display.app/Contents/MacOS/qemu-system-x86_64"
cp -R "$STAGE/share/qemu" "$C/Resources/qemu/share/qemu"
install -m 0644 "$ART/bzImage-min" "$C/Resources/guest/bzImage"
install -m 0644 "$ART/initramfs-gfx.cpio.zst" "$C/Resources/guest/initramfs.cpio.zst"
cp "$ART/GUEST.sha256" "$C/Resources/guest/GUEST.sha256.txt"

sub() { sed -e "s|@VERSION@|$VERSION|g" -e "s|@BUILD@|$BUILDNO|g" -e "s|@MINOS@|$MACOS_MIN_VERSION|g" -e "s|@QEMU@|$QEMU_VERSION|g" "$1" > "$2"; }
sub "$PK/Info.plist.in" "$C/Info.plist"
sub "$PK/Display-Info.plist.in" "$C/Helpers/AiZO Display.app/Contents/Info.plist"
printf 'APPL????' > "$C/PkgInfo"
[ -f "$M/AiZO.icns" ] || python3 "$PK/make_icon.py" "$M/AiZO.icns"
cp "$M/AiZO.icns" "$C/Resources/AiZO.icns"
cp "$M/AiZO.icns" "$C/Helpers/AiZO Display.app/Contents/Resources/AiZO.icns"

# ---- legal: licenses and the source offer travel with every binary --------------------------------------------
L="$C/Resources/legal"
cp "$ROOT/LICENSE" "$L/AiZO-GPL-2.0.txt"
cp "$ROOT/docs/redistribution.md" "$L/REDISTRIBUTION.md"
cp "$ROOT/docs/licenses.md" "$L/THIRD-PARTY.md"
cp "$ROOT"/graphics/fonts/*-OFL.txt "$L/" 2>/dev/null || true
cp "$STAGE/SOURCES.txt" "$L/BUNDLED-SOURCES.txt"
SRC="$M/src"
cp "$SRC/qemu-$QEMU_VERSION/COPYING" "$L/QEMU-COPYING-GPL-2.0.txt"
cp "$SRC/qemu-$QEMU_VERSION/COPYING.LIB" "$L/QEMU-COPYING.LIB-LGPL.txt"
cp "$SRC/glib-$GLIB_VERSION/COPYING" "$L/glib-COPYING-LGPL-2.1.txt"
cp "$SRC/pixman-$PIXMAN_VERSION/COPYING" "$L/pixman-COPYING-MIT.txt"
cp "$SRC/pcre2-$PCRE2_VERSION/LICENCE.md" "$L/pcre2-LICENCE.md"
cp "$SRC/libffi-$LIBFFI_VERSION/LICENSE" "$L/libffi-LICENSE-MIT.txt"
cat > "$L/WRITTEN-OFFER.txt" <<OFFER
AiZO $VERSION ships GPL/LGPL software in binary form. The corresponding source is available as follows:

  Linux kernel $KERNEL_VERSION (Resources/guest/bzImage):
    $KERNEL_URL  (sha256 $KERNEL_SHA256)
    + kernel/configs/ and kernel/patches/ of the AiZO repository at the commit this release was built from.
  BusyBox, musl and the other initramfs packages: Buildroot $BUILDROOT_VERSION ($BUILDROOT_URL, sha256 $BUILDROOT_SHA256)
    with the BR2_EXTERNAL tree buildroot-external/ of the AiZO repository.
  QEMU $QEMU_VERSION, glib, pixman, pcre2, libffi (statically linked into Helpers/AiZO Display.app): see BUNDLED-SOURCES.txt
    (exact upstream URLs and sha256). Build recipe: scripts/qemu-macos.sh of the AiZO repository.
  AiZO itself: the AiZO repository (GPL-2.0-only).

For three years after your download you may request a copy of any of the above on physical media at cost via an issue at the
AiZO repository. All upstream sources are also freely downloadable from the URLs listed.
OFFER

# ---- sign inner code, seal the payload in the manifest, sign the bundle ----------------------------------------
"$ROOT/scripts/app-sign.sh" "$APP" inner
python3 "$PK/make_manifest.py" "$C" "$VERSION" "$QEMU_VERSION" "$KERNEL_VERSION"
"$ROOT/scripts/app-sign.sh" "$APP" outer
echo "assembled $APP (AiZO $VERSION build $BUILDNO)"
du -sh "$APP"
