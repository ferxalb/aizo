#!/usr/bin/env bash
# usage: conformance.sh DBT_RUN GUEST_DIR — the engine must reproduce native stdout and exit status exactly.
set -u
dbt=$1; g=$2; t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
"$g/conformance.native" abc > "$t/native"; n=$?
"$dbt" "$g/conformance.elf" abc > "$t/dbt"; d=$?
echo "native status=$n dbt status=$d"
diff -u "$t/native" "$t/dbt" || { echo "conformance: stdout differs" >&2; exit 1; }
[ "$n" = "$d" ] || { echo "conformance: status differs" >&2; exit 1; }
[ "$n" = 7 ] || { echo "conformance: unexpected status $n (probe program returns 7)" >&2; exit 1; }
echo "conformance: identical ($(wc -l < "$t/native") lines)"
