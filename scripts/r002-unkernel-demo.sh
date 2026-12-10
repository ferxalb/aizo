#!/usr/bin/env bash
# R002: fetch the PINNED upstream Unkernel release (no rebuild, no fork), verify hashes, and run the functional validation:
# boot, process exec, filesystem ops, persistent storage across processes, framebuffer frame, independent X11 app (optional, needs network).
# Exit: 0 all checks passed | 1 a check failed | 2 setup/hash error | 3 prerequisite missing (node>=24)
# Everything lands in build/r002 (untracked). Usage: scripts/r002-unkernel-demo.sh [--x11]
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"
W="$BUILD/r002"; PKG="$W/pkg"; CACHE="$W/cache"; WORK="$W/work"; mkdir -p "$W" "$CACHE" "$WORK"
command -v node >/dev/null || { echo "node missing" >&2; exit 3; }
[ "$(node -p 'process.versions.node.split(".")[0]')" -ge "$UNKERNEL_NODE_MIN" ] || { echo "node >= $UNKERNEL_NODE_MIN required (JSPI)" >&2; exit 3; }
sha() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
if [ ! -f "$PKG/dist/unkernel.wasm" ]; then
  ( cd "$W" && npm pack "unkernel@$UNKERNEL_VERSION" >/dev/null ) || { echo "npm pack failed" >&2; exit 2; }
  [ "$(sha "$W/unkernel-$UNKERNEL_VERSION.tgz")" = "$UNKERNEL_TGZ_SHA256" ] || { echo "tarball sha256 mismatch" >&2; exit 2; }
  rm -rf "$PKG"; mkdir -p "$PKG"; tar xzf "$W/unkernel-$UNKERNEL_VERSION.tgz" -C "$PKG" --strip-components=1 || exit 2
fi
[ "$(sha "$PKG/dist/unkernel.wasm")" = "$UNKERNEL_WASM_SHA256" ] || { echo "unkernel.wasm sha256 mismatch" >&2; exit 2; }
if [ ! -f "$CACHE/alpine.erofs" ]; then
  curl -fsSL -o "$CACHE/alpine.erofs.part" "$UNKERNEL_URL/alpine.erofs" || { echo "alpine.erofs download failed" >&2; exit 2; }
  mv "$CACHE/alpine.erofs.part" "$CACHE/alpine.erofs"
fi
[ "$(sha "$CACHE/alpine.erofs")" = "$UNKERNEL_ALPINE_EROFS_SHA256" ] || { echo "alpine.erofs sha256 mismatch" >&2; exit 2; }
echo "pinned unkernel $UNKERNEL_VERSION verified (tgz, wasm, alpine.erofs sha256 match versions.env)"
# Hand the already-verified image to the CLI in its own cache layout (CLI re-checks it against the release distros.json).
mkdir -p "$CACHE/v$UNKERNEL_VERSION"
if [ ! -f "$CACHE/v$UNKERNEL_VERSION/alpine.erofs" ]; then
  cp "$CACHE/alpine.erofs" "$CACHE/v$UNKERNEL_VERSION/alpine.erofs" || { echo "could not stage alpine.erofs" >&2; exit 2; }
fi
UK=(node "$PKG/dist/cli.mjs"); export UNKERNEL_CACHE_DIR="$CACHE"
fail=0; ok() { echo "PASS  $*"; }; bad() { echo "FAIL  $*"; fail=1; }
# R003 audit: no host directory is mounted into the guest any more (AGENTS.md #6; R002 used --mount "$WORK:/work").
# Commands are typed on the console and results are read back as markers from the console log; only the guest's own
# --data image (a file created here, never a host disk) persists between runs.
uk() { local log=$1; shift; "${UK[@]}" "$@" >"$log" 2>&1; local rc=$?; [ $rc -eq 0 ] || bad "unkernel exit code $rc (see $log)"; return $rc; }
DATA="$W/data.img"; rm -f "$DATA"
T1='uname -m | sed s/^/M=/; echo P1=$(cat /proc/1/comm); mkdir -p /tmp/t \&\& cd /tmp/t \&\& seq 1 1000 > a \&\& cp a b \&\& mv b c \&\& cmp a c \&\& ln -s a l \&\& [ -L l ] \&\& echo FS=ok; i=0; while [ $i -lt 50 ]; do /bin/true; i=$((i+1)); done; echo SP=ok; echo persist-$$ > ~/marker.txt; sync; echo MK=$(cat ~/marker.txt)'
uk "$W/t1.log" --data "$DATA" --timeout 90 --input "{2}$T1\n{1}poweroff\n"
grep -q 'M=aarch64' "$W/t1.log" && ok "Linux boot (uname -m aarch64, $(grep -o 'Linux version [0-9.]*' "$W/t1.log" | head -1))" || bad "boot"
grep -q 'FS=ok' "$W/t1.log" && ok "filesystem ops (cp/mv/cmp/symlink)" || bad "filesystem ops"
grep -q 'SP=ok' "$W/t1.log" && ok "process execution (50 fork+exec)" || bad "process exec"
want=$(grep -ao 'MK=persist-[0-9]*' "$W/t1.log" | tail -1 | cut -d= -f2)
uk "$W/t2.log" --data "$DATA" --timeout 60 --input '{2}echo RD=$(cat ~/marker.txt)\n{1}poweroff\n'
[ -n "$want" ] && grep -aq "RD=$want" "$W/t2.log" && ok "persistent storage survives a new process ($want)" || bad "persistence"
# Keep /dev/fb0 open while the frame is captured: a background writer holds it.
uk "$W/t3.log" --display=320x200 --timeout 60 --input "{2}(sleep 6 > /dev/fb0 &) ; sleep 1\n{3}{fb=$WORK/fb.ppm}{1}poweroff\n"
[ -s "$WORK/fb.ppm" ] && ok "framebuffer frame captured ($(head -c 15 "$WORK/fb.ppm" | sed -n 2p | tr -d '\n'))" || bad "framebuffer frame (see $W/t3.log)"
if [ "${1:-}" = "--x11" ]; then
  # R002's X11 check staged its scripts and Xorg config through a host-directory mount (--mount $WORK:/work), which
  # AGENTS.md #6 forbids. It stays disabled until the scripts are baked into the --data image; see docs/research/r003.
  echo "--x11 disabled: it required mounting a host directory into the guest (R003 audit)" >&2; exit 3
fi
[ $fail -eq 0 ] && echo "R002 demo: ALL CHECKS PASSED" || echo "R002 demo: FAILED"
exit $fail
