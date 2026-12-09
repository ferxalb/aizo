# shellcheck shell=bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck disable=SC1091
. "$ROOT/versions.env"
BUILD="$ROOT/build"; DL="$BUILD/dl"; ART="$ROOT/artifacts"
JOBS="${JOBS:-$(nproc)}"
mkdir -p "$DL" "$ART"
