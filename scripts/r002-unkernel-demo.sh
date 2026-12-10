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
sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
if [ ! -f "$PKG/dist/unkernel.wasm" ]; then
  ( cd "$W" && npm pack "unkernel@$UNKERNEL_VERSION" >/dev/null ) || exit 2
  [ "$(sha "$W/unkernel-$UNKERNEL_VERSION.tgz")" = "$UNKERNEL_TGZ_SHA256" ] || { echo "tarball sha256 mismatch" >&2; exit 2; }
  rm -rf "$PKG"; mkdir -p "$PKG"; tar xzf "$W/unkernel-$UNKERNEL_VERSION.tgz" -C "$PKG" --strip-components=1
fi
[ "$(sha "$PKG/dist/unkernel.wasm")" = "$UNKERNEL_WASM_SHA256" ] || { echo "unkernel.wasm sha256 mismatch" >&2; exit 2; }
if [ ! -f "$CACHE/alpine.erofs" ]; then
  curl -fsSL -o "$CACHE/alpine.erofs" "$UNKERNEL_URL/alpine.erofs" || exit 2
fi
[ "$(sha "$CACHE/alpine.erofs")" = "$UNKERNEL_ALPINE_EROFS_SHA256" ] || { echo "alpine.erofs sha256 mismatch" >&2; exit 2; }
echo "pinned unkernel $UNKERNEL_VERSION verified (tgz, wasm, alpine.erofs sha256 match versions.env)"
# Hand the already-verified image to the CLI in its own cache layout (CLI re-checks it against the release distros.json).
mkdir -p "$CACHE/v$UNKERNEL_VERSION"; cp -n "$CACHE/alpine.erofs" "$CACHE/v$UNKERNEL_VERSION/alpine.erofs" 2>/dev/null || true
UK=(node "$PKG/dist/cli.mjs"); export UNKERNEL_CACHE_DIR="$CACHE"
fail=0; ok() { echo "PASS  $*"; }; bad() { echo "FAIL  $*"; fail=1; }
DATA="$W/data.img"; rm -f "$DATA"
cat > "$WORK/t1.sh" <<'S'
{ uname -m; echo "pid1=$(cat /proc/1/comm)"; echo "uid=$(id -u)"
  mkdir -p /tmp/t && cd /tmp/t && seq 1 1000 > a && cp a b && mv b c && cmp a c && ln -s a l && [ -L l ] && echo fs-ok
  i=0; while [ $i -lt 50 ]; do /bin/true; i=$((i+1)); done; echo spawn-ok
  echo "persist-$$" > ~/marker.txt; cp ~/marker.txt /work/marker.expect; sync; } > /work/t1.out 2>&1
S
"${UK[@]}" --data "$DATA" --mount "$WORK:/work" --timeout 90 --input '{2}sh /work/t1.sh\n{1}poweroff\n' >"$W/t1.log" 2>&1; rc=$?
[ $rc -eq 0 ] || bad "boot/exit code $rc (see $W/t1.log)"
grep -qx aarch64 "$WORK/t1.out" && ok "Linux boot (uname -m aarch64, real kernel $(grep -o 'Linux version [0-9.]*' "$W/t1.log" | head -1))" || bad "boot"
grep -q fs-ok "$WORK/t1.out" && ok "filesystem ops (cp/mv/cmp/symlink)" || bad "filesystem ops"
grep -q spawn-ok "$WORK/t1.out" && ok "process execution (50 fork+exec)" || bad "process exec"
cat > "$WORK/t2.sh" <<'S'
{ cat ~/marker.txt; } > /work/t2.out 2>&1
S
"${UK[@]}" --data "$DATA" --mount "$WORK:/work" --timeout 60 --input '{2}sh /work/t2.sh\n{1}poweroff\n' >"$W/t2.log" 2>&1
cmp -s "$WORK/marker.expect" "$WORK/t2.out" && ok "persistent storage survives a new process ($(cat "$WORK/t2.out"))" || bad "persistence"
cat > "$WORK/t3.sh" <<'S'
{ i=0; while [ $i -lt 40000 ]; do printf '\x00\xff\x00\xff'; i=$((i+1)); done; } > /dev/fb0 2>/dev/null
S
# Keep /dev/fb0 open while the frame is captured: a background writer holds it.
"${UK[@]}" --display=320x200 --timeout 60 --input "{2}(sleep 6 > /dev/fb0 &) ; sleep 1\n{3}{fb=$WORK/fb.ppm}{1}poweroff\n" >"$W/t3.log" 2>&1
[ -s "$WORK/fb.ppm" ] && ok "framebuffer frame captured ($(head -c 15 "$WORK/fb.ppm" | sed -n 2p | tr -d '\n'))" || bad "framebuffer frame (see $W/t3.log)"
if [ "${1:-}" = "--x11" ]; then
  echo "x11: installing xorg-server+fbdev+twm+xterm+xeyes from Alpine mirrors (network) ..."
  cp "$ROOT/benchmarks/browser/x11/"* "$WORK/" 2>/dev/null
  "${UK[@]}" --data "$DATA" --mount "$WORK:/work" --timeout 600 --input '{2}sh /work/x11-install.sh > /work/x11-install.out 2>&1\n{1}poweroff\n' >"$W/x1.log" 2>&1
  "${UK[@]}" --data "$DATA" --display=800x600 --mount "$WORK:/work" --timeout 120 --input "{2}sh /work/x11-run.sh > /work/x11-run.out 2>&1\n{22}{fb=$WORK/x11-a.ppm}{3}{rel=40,40}{2}{fb=$WORK/x11-b.ppm}{1}poweroff\n" >"$W/x2.log" 2>&1
  if [ -s "$WORK/x11-a.ppm" ] && ! cmp -s "$WORK/x11-a.ppm" "$WORK/x11-b.ppm" && grep -q 'X.Org version' "$WORK/x11-run.out"; then ok "independent X11 apps (Xorg, twm, xterm, xeyes) rendered and reacted to pointer input"; else bad "x11 (see $W/x2.log)"; fi
fi
[ $fail -eq 0 ] && echo "R002 demo: ALL CHECKS PASSED" || echo "R002 demo: FAILED"
exit $fail
