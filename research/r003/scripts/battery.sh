#!/usr/bin/env bash
# R003 measurement battery (run on an otherwise idle host; nothing else compiling).
# Inputs (no defaults, so nothing silently points at a stale build):
#   W        work dir holding guests/, tgt-default/, tgt-min/, liblkl paths below
#   LKL_DEFAULT_LIB, LKL_MIN_LIB   liblkl.a of each profile (provenance)
#   UML_BIN, UML_INITRAMFS, TCG_KERNEL, TCG_INITRAMFS   for r002_bench.py
#   OUT      results dir (raw/ is created), RUNS (default 30)
# Exit status: non-zero if any harness reported a failed run.
set -uo pipefail
: "${W:?}" "${LKL_DEFAULT_LIB:?}" "${LKL_MIN_LIB:?}" "${UML_BIN:?}" "${UML_INITRAMFS:?}" "${TCG_KERNEL:?}" "${TCG_INITRAMFS:?}" "${OUT:?}"
RUNS=${RUNS:-30}
R=$(cd "$(dirname "$0")/../../.." && pwd)
mkdir -p "$OUT/raw"
rc=0
step() { echo "== $* ($(date -u +%FT%TZ))" >&2; "$@" || { echo "FAILED: $*" >&2; rc=1; }; }
step python3 "$R/research/r003/scripts/engine_bench.py" --guests "$W/guests" --dbt "$R/research/r003/engine/target/release/dbt-run" \
  --runs "$RUNS" --label r003-engine --out "$OUT/raw/engine.jsonl"
for p in default min; do
  lib=LKL_DEFAULT_LIB; [ $p = min ] && lib=LKL_MIN_LIB
  step python3 "$R/research/r003/scripts/lkl_bench.py" --profile $p --validate "$W/tgt-$p/release/lkl-validate" \
    --run "$W/tgt-$p/release/lkl-run" --app "$W/guests/lklapp.elf" --liblkl "${!lib}" --runs "$RUNS" --out "$OUT/raw/lkl-$p.jsonl"
done
step python3 "$R/benchmarks/scripts/r002_bench.py" --target uml --runs "$RUNS" --label r003-uml --out "$OUT/raw/uml.jsonl"
step python3 "$R/benchmarks/scripts/r002_bench.py" --target tcg --runs "$RUNS" --label r003-tcg --out "$OUT/raw/tcg.jsonl"
exit $rc
