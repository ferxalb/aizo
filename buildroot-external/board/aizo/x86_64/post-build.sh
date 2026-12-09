#!/bin/sh
# Install AiZO Rust guest binaries (built by `make guest-rust`) into the target tree.
set -eu
TARGET="$1"
BIN="${AIZO_GUEST_BIN:?AIZO_GUEST_BIN must point at the musl release dir}"
for b in aizo-init aizo-guest-agent; do
  install -D -m 0755 "$BIN/$b" "$TARGET/sbin/$b"
done
# Drop things a console-only research image does not need.
rm -rf "$TARGET/usr/share/man" "$TARGET/usr/share/doc"
