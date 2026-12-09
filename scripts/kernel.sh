#!/usr/bin/env bash
# Usage: kernel.sh <profile> [configure|build]   profiles: min | debug | baseline
# Builds out-of-tree into build/kernel-<profile>; copies bzImage + .config into artifacts/.
. "$(dirname "$0")/common.sh"
P="${1:-min}"; ACTION="${2:-build}"
# Optional single-variable experiment: AIZO_KERNEL_COMPRESSION=gzip|xz|zstd (default zstd) -> own out dir + artifact name.
KC="${AIZO_KERNEL_COMPRESSION:-}"; VAR=""; [ -n "$KC" ] && VAR="-$KC"
# Optional single-variable experiment: AIZO_KERNEL_VARIANT=<name> AIZO_EXTRA_FRAGMENTS="f1 f2" (absolute paths) -> own out dir + artifact name.
EXTRA=(); if [ -n "${AIZO_KERNEL_VARIANT:-}" ]; then VAR="$VAR-$AIZO_KERNEL_VARIANT"; read -r -a EXTRA <<<"${AIZO_EXTRA_FRAGMENTS:-}"; fi
SRC="$BUILD/src/linux-$KERNEL_VERSION"; OUT="$BUILD/kernel-$P$VAR"; CF="$ROOT/kernel/configs"
[ -d "$SRC" ] || { echo "run 'make fetch' first" >&2; exit 1; }
# Reproducibility: fixed build identity (kernel.org release timestamp of the pinned version).
export KBUILD_BUILD_TIMESTAMP="Sun Dec  6 04:30:16 UTC 2026" KBUILD_BUILD_USER=aizo KBUILD_BUILD_HOST=aizo-build
export KBUILD_BUILD_VERSION=1 SOURCE_DATE_EPOCH=1796531416
M=(make -C "$SRC" O="$OUT" ARCH=x86_64 -j"$JOBS")
mkdir -p "$OUT"
# Apply the (currently empty) downstream patch set to a pristine tree exactly once.
if [ ! -f "$SRC/.aizo-patched" ]; then
  for p in "$ROOT"/kernel/patches/*.patch; do [ -e "$p" ] && patch -d "$SRC" -p1 <"$p"; done
  touch "$SRC/.aizo-patched"
fi
case "$P" in
  baseline) frags=("$CF/baseline.fragment"); "${M[@]}" x86_64_defconfig kvm_guest.config >/dev/null ;;
  min)   frags=("$CF"/0*.fragment "$CF"/[1-5]*.fragment); "${M[@]}" tinyconfig >/dev/null ;;
  debug) frags=("$CF"/0*.fragment "$CF"/[1-5]*.fragment "$CF"/90-debug.fragment); "${M[@]}" tinyconfig >/dev/null ;;
  *) echo "unknown profile $P" >&2; exit 2 ;;
esac
frags+=("${EXTRA[@]}")
# merge_config.sh honors later fragments; -m merges into existing .config, olddefconfig resolves deps.
( cd "$OUT" && "$SRC/scripts/kconfig/merge_config.sh" -m -O "$OUT" "$OUT/.config" "${frags[@]}" >/dev/null 2>"$OUT/merge.log" )
if [ -n "$KC" ]; then
  KU="$(echo "$KC" | tr a-z A-Z)"; printf 'CONFIG_KERNEL_ZSTD=n\nCONFIG_KERNEL_GZIP=n\nCONFIG_KERNEL_XZ=n\nCONFIG_KERNEL_%s=y\n' "$KU" > "$OUT/comp.fragment"
  "$SRC/scripts/kconfig/merge_config.sh" -m -O "$OUT" "$OUT/.config" "$OUT/comp.fragment" >/dev/null 2>&1
fi
"${M[@]}" olddefconfig >/dev/null
python3 -I "$ROOT/tools/checkconfig.py" "$OUT/.config" "${frags[@]}" | tee "$OUT/config-check.txt"
[ -z "$VAR" ] && cp "$OUT/.config" "$ROOT/kernel/configs/generated-$P.config"
[ "$ACTION" = configure ] && exit 0
"${M[@]}" bzImage 2>&1 | tail -n 5
install -D "$OUT/arch/x86/boot/bzImage" "$ART/bzImage-$P$VAR"
echo "built $(make -s -C "$SRC" O="$OUT" kernelrelease) -> artifacts/bzImage-$P$VAR ($(stat -c %s "$ART/bzImage-$P$VAR") bytes)"
