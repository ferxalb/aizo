#!/usr/bin/env bash
# R003: build User Mode Linux (mainline arch/um) from the pinned kernel.org tarball (versions.env: sha256 verified).
# Linux host only (UML needs ptrace/seccomp + Linux mmap semantics). Output: $R003_WORK/uml/linux (untracked).
# Exit: 0 built | 1 build failed | 2 fetch/hash failure | 3 not a Linux x86_64 host
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"; ROOT="$(cd "$HERE/../.." && pwd)"
. "$ROOT/versions.env"
W="${R003_WORK:-$ROOT/build/r003}"; mkdir -p "$W/dl" "$W/uml"
[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || { echo "UML builds only on Linux x86_64" >&2; exit 3; }
T="$W/dl/linux-$KERNEL_VERSION.tar.xz"
if [ ! -f "$T" ]; then curl -fsSL --retry 3 -o "$T.part" "$KERNEL_URL" && mv "$T.part" "$T" || { echo "download failed" >&2; exit 2; }; fi
echo "$KERNEL_SHA256  $T" | sha256sum -c --quiet - || { echo "kernel tarball sha256 mismatch" >&2; exit 2; }
S="$W/uml/linux-$KERNEL_VERSION"; [ -d "$S" ] || tar -C "$W/uml" -xf "$T"
O="$W/uml/out"; mkdir -p "$O"
make -C "$S" O="$O" ARCH=um tinyconfig >/dev/null
"$S/scripts/kconfig/merge_config.sh" -m -O "$O" "$O/.config" "$HERE/config/uml-aizo-min.config" >/dev/null
make -C "$S" O="$O" ARCH=um olddefconfig >/dev/null
for k in $(grep -o '^CONFIG_[A-Z0-9_]*=y' "$HERE/config/uml-aizo-min.config" | cut -d= -f1); do
  grep -q "^$k=y" "$O/.config" || { echo "config fragment option not honoured: $k" >&2; exit 1; }
done
make -C "$S" O="$O" ARCH=um -j"$(nproc)" linux >"$W/uml/build.log" 2>&1 || { tail -30 "$W/uml/build.log" >&2; exit 1; }
sha256sum "$O/linux" | tee "$W/uml/linux.sha256"
