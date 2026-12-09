#!/usr/bin/env bash
# Download pinned upstream sources and verify them (sha256 pin + PGP where possible).
. "$(dirname "$0")/common.sh"
get() { # url sha256
  local f="$DL/$(basename "$1")"
  if [ ! -f "$f" ]; then curl -fsSL --retry 3 -o "$f.part" "$1" && mv "$f.part" "$f"; fi
  echo "$2  $f" | sha256sum -c --quiet - || { echo "CHECKSUM MISMATCH: $f" >&2; rm -f "$f"; exit 1; }
  echo "ok  $(basename "$f")"
}
get "$KERNEL_URL" "$KERNEL_SHA256"
get "$BUILDROOT_URL" "$BUILDROOT_SHA256"
# The kernel sha256 pin was cross-checked against kernel.org's PGP-signed sums file.
if command -v gpg >/dev/null; then
  gh="$(mktemp -d)"; export GNUPGHOME="$gh"; chmod 700 "$gh"
  gpg --quiet --import "$ROOT/security/keys/kernel-org-autosigner.asc" 2>/dev/null
  curl -fsSL -o "$DL/sha256sums.asc" "https://cdn.kernel.org/pub/linux/kernel/v6.x/sha256sums.asc"
  v="$(gpg --verify "$DL/sha256sums.asc" 2>&1 || true)"; d="$(gpg --decrypt "$DL/sha256sums.asc" 2>/dev/null || true)"
  if grep -q 'Good signature' <<<"$v" && grep -q "^$KERNEL_SHA256  linux-$KERNEL_VERSION.tar.xz$" <<<"$d"; then
    echo "ok  kernel PGP-signed sums list matches pin"
  else echo "WARN kernel sums signature check failed or version rotated out of list" >&2; fi
  rm -rf "$gh"
fi
for t in linux-$KERNEL_VERSION buildroot-$BUILDROOT_VERSION; do
  [ -d "$BUILD/src/$t" ] || { mkdir -p "$BUILD/src"; tar -C "$BUILD/src" -xf "$DL/$t.tar.xz"; echo "extracted $t"; }
done
