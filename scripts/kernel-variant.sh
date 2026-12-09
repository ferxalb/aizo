#!/usr/bin/env bash
# usage: kernel-variant.sh <profile> <name> <fragment-file>   -> artifacts/bzImage-<profile>-<name>  (single-variable experiment kernels)
. "$(dirname "$0")/common.sh"
AIZO_KERNEL_VARIANT="$2" AIZO_EXTRA_FRAGMENTS="$(readlink -f "$3")" "$ROOT/scripts/kernel.sh" "$1" build
