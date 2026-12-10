#!/usr/bin/env bash
# R003: fetch upstream LKL at the pinned commit (pins.env) and build liblkl.a for this host, profile default|min.
# Linux/FreeBSD hosts only: upstream LKL's build links an ELF kernel object. Darwin uses the xlinuxfs profile
# build instead (scripts/build-lkl-darwin.sh). Output: $R003_WORK/lkl-<profile>/tools/lkl/liblkl.a (untracked).
# Exit: 0 built | 1 build/config failure | 2 fetch/pin mismatch | 3 unsupported host
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"; ROOT="$(cd "$HERE/../.." && pwd)"
. "$HERE/pins.env"
P="${1:-min}"; W="${R003_WORK:-$ROOT/build/r003}"; mkdir -p "$W"
case "$(uname -s)" in Linux|FreeBSD) ;; *) echo "upstream LKL build needs an ELF host; on macOS use build-lkl-darwin.sh" >&2; exit 3 ;; esac
S="$W/lkl-src"
if [ ! -d "$S/.git" ]; then
  git init -q "$S" && git -C "$S" remote add origin "$LKL_REPO"
  git -C "$S" fetch -q --depth 1 origin "$LKL_COMMIT" || exit 2
fi
[ "$(git -C "$S" rev-parse FETCH_HEAD 2>/dev/null || git -C "$S" rev-parse HEAD)" = "$LKL_COMMIT" ] || { echo "LKL commit mismatch" >&2; exit 2; }
T="$W/lkl-$P"
[ -d "$T" ] || git -C "$S" worktree add -q --detach "$T" "$LKL_COMMIT"
[ -z "$(git -C "$T" status --porcelain --untracked-files=no)" ] || { echo "$T has local modifications" >&2; exit 1; }
K=defconfig
if [ "$P" = min ]; then
  K=aizo_r003_min_defconfig
  cat "$T/arch/lkl/configs/defconfig" "$HERE/config/lkl-aizo-min.fragment" > "$T/arch/lkl/configs/$K"
fi
make -C "$T/tools/lkl" -j"$(nproc)" KCONFIG="$K" "$T/tools/lkl/liblkl.a" >"$W/lkl-$P.build.log" 2>&1 || { tail -30 "$W/lkl-$P.build.log" >&2; exit 1; }
if [ "$P" = min ]; then
  for o in NET XFS_FS BTRFS_FS VFAT_FS PCI; do ! grep -q "^CONFIG_$o=y" "$T/.config" || { echo "fragment not honoured: $o" >&2; exit 1; }; done
fi
grep -q '^CONFIG_EXT4_FS=y' "$T/.config" || { echo "ext4 missing from $P profile" >&2; exit 1; }
size "$T/tools/lkl/lib/lkl.o" | tail -1 | awk -v p="$P" '{print "lkl.o " p ": text=" $1 " data=" $2 " bss=" $3}'
sha256sum "$T/tools/lkl/liblkl.a"
