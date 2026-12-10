#!/usr/bin/env bash
# Build the pinned QEMU (x86_64 system emulator, Cocoa + HVF + TCG) for AiZO.app from upstream source.
# Dependencies (libffi, pcre2, glib, pixman) are built statically from pinned tarballs, so the result is a single
# self-contained executable that links only against system libraries/frameworks (verified by scripts/app-verify.sh).
# Output: build/macos/qemu-stage/{bin/qemu-system-x86_64,share/qemu/<firmware>,SOURCES.txt}
set -euo pipefail
[ "$(uname -s)" = Darwin ] || { echo "qemu-macos.sh must run on macOS" >&2; exit 2; }
# shellcheck disable=SC1091
. "$(dirname "$0")/common.sh"

M="$BUILD/macos"; SRC="$M/src"; DEPS="$M/deps"; STAGE="$M/qemu-stage"; VENV="$M/venv"
export MACOSX_DEPLOYMENT_TARGET="$MACOS_MIN_VERSION"
mkdir -p "$SRC" "$M"
: > "$M/build.log"
trap 'rc=$?; [ $rc = 0 ] || { echo "FAILED (exit $rc); tail of $M/build.log:" >&2; tail -40 "$M/build.log" >&2; }' EXIT

fetch() { # name url sha256
    local f="$DL/$(basename "$2")"
    if [ ! -f "$f" ]; then curl -fL --retry 3 -o "$f.part" "$2" && mv "$f.part" "$f"; fi
    local got; got="$(shasum -a 256 "$f" | cut -d' ' -f1)"
    [ "$got" = "$3" ] || { echo "$1: sha256 mismatch (got $got, pinned $3)" >&2; rm -f "$f"; exit 1; }
    echo "ok   $1 $(basename "$f")"
}
unpack() { # tarball dir
    [ -d "$SRC/$2" ] || tar -C "$SRC" -xf "$DL/$1"
}

fetch qemu   "$QEMU_URL"   "$QEMU_SHA256"
fetch glib   "$GLIB_URL"   "$GLIB_SHA256"
fetch pixman "$PIXMAN_URL" "$PIXMAN_SHA256"
fetch pcre2  "$PCRE2_URL"  "$PCRE2_SHA256"
fetch libffi "$LIBFFI_URL" "$LIBFFI_SHA256"
# fetch() names files after the URL basename; this one is "0.5.tar.gz", so give it a distinct local name.
if [ ! -f "$DL/proxy-libintl-$PROXY_LIBINTL_VERSION.tar.gz" ]; then
    curl -fL --retry 3 -o "$DL/proxy-libintl-$PROXY_LIBINTL_VERSION.tar.gz" "$PROXY_LIBINTL_URL"
fi
[ "$(shasum -a 256 "$DL/proxy-libintl-$PROXY_LIBINTL_VERSION.tar.gz" | cut -d' ' -f1)" = "$PROXY_LIBINTL_SHA256" ] \
    || { echo "proxy-libintl sha256 mismatch" >&2; exit 1; }

# QEMU release signature (PGP). Hard requirement in CI (AIZO_REQUIRE_PGP=1); otherwise skipped with a warning
# when gpg is unavailable. A present-but-failing signature is always fatal.
if command -v gpg >>"$M/build.log" 2>&1 2>&1; then
    sig="$DL/qemu-${QEMU_VERSION}.tar.xz.sig"
    [ -f "$sig" ] || curl -fL --retry 3 -o "$sig" "${QEMU_URL}.sig"
    GNUPGHOME="$M/gnupg"; export GNUPGHOME; mkdir -p -m 700 "$GNUPGHOME"
    gpg --batch --quiet --keyserver hkps://keys.openpgp.org --recv-keys "$QEMU_PGP_FPR"
    gpg --batch --status-fd 1 --verify "$sig" "$DL/qemu-${QEMU_VERSION}.tar.xz" 2>>"$M/build.log" 2>&1 \
        | grep -q "^\[GNUPG:\] VALIDSIG $QEMU_PGP_FPR " \
        || { echo "QEMU PGP signature check FAILED" >&2; exit 1; }
    echo "ok   qemu PGP signature (key $QEMU_PGP_FPR)"
elif [ "${AIZO_REQUIRE_PGP:-0}" = 1 ]; then
    echo "AIZO_REQUIRE_PGP=1 but gpg is not installed" >&2; exit 1
else
    echo "warn qemu PGP signature NOT checked (gpg missing); sha256 pin still enforced"
fi

unpack "qemu-${QEMU_VERSION}.tar.xz"   "qemu-${QEMU_VERSION}"
unpack "glib-${GLIB_VERSION}.tar.xz"   "glib-${GLIB_VERSION}"
unpack "pixman-${PIXMAN_VERSION}.tar.gz" "pixman-${PIXMAN_VERSION}"
unpack "pcre2-${PCRE2_VERSION}.tar.bz2" "pcre2-${PCRE2_VERSION}"
unpack "libffi-${LIBFFI_VERSION}.tar.gz" "libffi-${LIBFFI_VERSION}"

# Build-only tools in a private venv (not shipped): ninja + pkgconf from PyPI (pinned); meson from the wheel that ships
# inside the QEMU tarball (offline, covered by the QEMU sha256 pin).
if [ ! -x "$VENV/bin/ninja" ]; then
    python3 -m venv "$VENV"
    "$VENV/bin/pip" install --quiet "ninja==$BUILDTOOL_NINJA" "pkgconf==$BUILDTOOL_PKGCONF" "tomli==$BUILDTOOL_TOMLI"
fi
"$VENV/bin/python3" -c "import tomllib" 2>/dev/null || "$VENV/bin/python3" -c "import tomli" 2>/dev/null \
    || "$VENV/bin/pip" install --quiet "tomli==$BUILDTOOL_TOMLI"
"$VENV/bin/python3" -c "import wheel, setuptools" 2>/dev/null \
    || "$VENV/bin/pip" install --quiet "setuptools==$BUILDTOOL_SETUPTOOLS" "wheel==$BUILDTOOL_WHEEL"
# The wheel's console script is a python shim that chatters on stdout; link the real binary instead.
PKGCONF_BIN="$(find "$VENV" -path '*pkgconf/.bin/pkgconf' -type f | head -1)"
[ -x "$PKGCONF_BIN" ] || { echo "pkgconf binary not found in $VENV" >&2; exit 1; }
[ -x "$VENV/bin/meson" ] || "$VENV/bin/pip" install --quiet --no-index --no-deps "$SRC"/qemu-"${QEMU_VERSION}"/python/wheels/meson-*.whl
ln -sf "$PKGCONF_BIN" "$VENV/bin/pkg-config"
# Isolate the build from anything installed under /usr/local, Homebrew or MacPorts.
export PATH="$VENV/bin:/usr/bin:/bin:/usr/sbin:/sbin:$(dirname "$(command -v cargo || echo /usr/bin/true)")"
export PKG_CONFIG_LIBDIR="$DEPS/lib/pkgconfig:$DEPS/share/pkgconfig"; unset PKG_CONFIG_PATH
export CPPFLAGS="-I$DEPS/include" LDFLAGS="-L$DEPS/lib"
MESON="$VENV/bin/meson"

mark() { [ -f "$DEPS/.built-$1" ]; }
done_() { mkdir -p "$DEPS"; touch "$DEPS/.built-$1"; }

if ! mark libffi; then
    ( cd "$SRC/libffi-$LIBFFI_VERSION" && ./configure --prefix="$DEPS" --disable-shared --enable-static \
        --disable-docs --disable-dependency-tracking >>"$M/build.log" 2>&1 && make -j"$JOBS" >>"$M/build.log" 2>&1 && make install >>"$M/build.log" 2>&1 )
    done_ libffi
fi
if ! mark pcre2; then
    ( cd "$SRC/pcre2-$PCRE2_VERSION" && ./configure --prefix="$DEPS" --disable-shared --enable-static \
        --disable-jit --disable-dependency-tracking >>"$M/build.log" 2>&1 && make -j"$JOBS" >>"$M/build.log" 2>&1 && make install >>"$M/build.log" 2>&1 )
    done_ pcre2
fi
if ! mark pixman; then
    rm -rf "$M/b-pixman"
    $MESON setup "$M/b-pixman" "$SRC/pixman-$PIXMAN_VERSION" --prefix="$DEPS" --libdir=lib --default-library=static \
        --buildtype=release -Dtests=disabled -Ddemos=disabled -Dopenmp=disabled -Dgtk=disabled -Dlibpng=disabled \
        --wrap-mode=nodownload >>"$M/build.log" 2>&1
    ninja -C "$M/b-pixman" install >>"$M/build.log" 2>&1
    done_ pixman
fi
if ! mark glib; then
    rm -rf "$M/b-glib"
    mkdir -p "$SRC/glib-$GLIB_VERSION/subprojects/packagecache"
    cp "$DL/proxy-libintl-$PROXY_LIBINTL_VERSION.tar.gz" "$SRC/glib-$GLIB_VERSION/subprojects/packagecache/proxy-libintl-0.5.tar.gz"
    $MESON setup "$M/b-glib" "$SRC/glib-$GLIB_VERSION" --prefix="$DEPS" --libdir=lib --default-library=static \
        --buildtype=release --wrap-mode=nodownload -Dtests=false -Dnls=disabled -Dlibmount=disabled \
        -Dselinux=disabled -Dxattr=false -Dman-pages=disabled -Dintrospection=disabled -Dglib_debug=disabled \
        -Dsysprof=disabled -Dlibelf=disabled -Ddtrace=disabled -Dsystemtap=false -Dbsymbolic_functions=false >>"$M/build.log" 2>&1
    ninja -C "$M/b-glib" install >>"$M/build.log" 2>&1
    done_ glib
fi

# ---- QEMU ----------------------------------------------------------------------------------------------
# --without-default-features: only what the AiZO desktop guest needs. Cocoa for the native window, HVF for hardware
# acceleration (explicitly required: configure fails rather than silently building without it), TCG as the labelled
# compatibility mode. Networking (slirp) is not built: AiZO guests have no NIC by default.
QB="$M/b-qemu"; rm -rf "$QB"; mkdir -p "$QB"
( cd "$QB" && "$SRC/qemu-${QEMU_VERSION}/configure" --prefix="$STAGE" --target-list=x86_64-softmmu \
    --without-default-features --enable-cocoa --enable-hvf --enable-tcg --disable-werror --disable-docs \
    --disable-download --disable-debug-info \
    --extra-cflags="-I$DEPS/include" \
    --extra-ldflags="-L$DEPS/lib -lpcre2-8 -lffi -liconv -framework Foundation -framework CoreFoundation -framework AppKit" )
make -C "$QB" -j"$JOBS"
rm -rf "$STAGE"; make -C "$QB" install DESTDIR= >>"$M/build.log" 2>&1

# Keep only the firmware the pc machine + virtio devices need; everything else is dead weight in the bundle.
KEEP="bios-256k.bin linuxboot_dma.bin kvmvapic.bin"
mkdir -p "$STAGE/fw"
for f in $KEEP; do cp "$STAGE/share/qemu/$f" "$STAGE/fw/$f"; done
rm -rf "$STAGE/share/qemu" "$STAGE/share/icons" "$STAGE/share/applications"
mkdir -p "$STAGE/share/qemu" && mv "$STAGE/fw/"* "$STAGE/share/qemu/" && rmdir "$STAGE/fw"
find "$STAGE/bin" -type f ! -name qemu-system-x86_64 -delete
strip -x "$STAGE/bin/qemu-system-x86_64"

{
    echo "QEMU ${QEMU_VERSION} sha256 ${QEMU_SHA256} ${QEMU_URL}"
    echo "glib ${GLIB_VERSION} sha256 ${GLIB_SHA256} ${GLIB_URL}"
    echo "pixman ${PIXMAN_VERSION} sha256 ${PIXMAN_SHA256} ${PIXMAN_URL}"
    echo "pcre2 ${PCRE2_VERSION} sha256 ${PCRE2_SHA256} ${PCRE2_URL}"
    echo "libffi ${LIBFFI_VERSION} sha256 ${LIBFFI_SHA256} ${LIBFFI_URL}"
    echo "macos-deployment-target ${MACOS_MIN_VERSION}"
    echo "configure: --target-list=x86_64-softmmu --without-default-features --enable-cocoa --enable-hvf --enable-tcg"
} > "$STAGE/SOURCES.txt"
"$STAGE/bin/qemu-system-x86_64" --version | head -1
"$STAGE/bin/qemu-system-x86_64" -accel help
