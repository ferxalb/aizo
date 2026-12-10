#!/usr/bin/env bash
# usage: conformance.sh DBT_RUN GUEST_DIR [NATIVE_DIR] — the engine must reproduce native stdout and exit status
# exactly. The native baseline must run on the same machine (cpuid_vendor is host-specific). NATIVE_DIR defaults
# to GUEST_DIR.
set -u
dbt=$1; g=$2; nd=${3:-$2}; t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
"$nd/conformance.native" abc > "$t/native"; n=$?
"$dbt" "$g/conformance.elf" abc > "$t/dbt"; d=$?
echo "native status=$n dbt status=$d"
# Probes the native build marks "n/a" (Linux-syscall ABI probes in a Darwin-native build) are not comparable here.
na=$(awk '$2=="n/a"{print $1}' "$t/native")
[ -n "$na" ] && echo "not comparable on this host (checked on Linux): $na"
awk 'NR==FNR{if($2=="n/a")skip[$1]=1; next} !($1 in skip)' "$t/native" "$t/native" > "$t/n2"
awk 'NR==FNR{if($2=="n/a")skip[$1]=1; next} !($1 in skip)' "$t/native" "$t/dbt" > "$t/d2"
diff -u "$t/n2" "$t/d2" || { echo "conformance: stdout differs" >&2; exit 1; }
[ "$n" = "$d" ] || { echo "conformance: status differs" >&2; exit 1; }
[ "$n" = 7 ] || { echo "conformance: unexpected status $n (probe program returns 7)" >&2; exit 1; }
echo "conformance: identical ($(wc -l < "$t/native") lines)"
