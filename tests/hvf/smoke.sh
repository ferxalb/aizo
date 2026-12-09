#!/usr/bin/env bash
# HVF smoke test for the reference Intel iMac. Uses the AiZO runtime's own launcher (virtio-serial agent port, ready protocol)
# with accel="hvf" and allow_emulation=false, so it can never fall back to TCG.
# Exit: 0 PASS, 1 FAIL, 2 setup error, 3 BLOCKED (HVF unavailable).
set -u; cd "$(dirname "$0")/../.."
AIZO=runtime/target/release/aizo
[ -x "$AIZO" ] || (cd runtime && cargo build --release -p aizo-cli) || exit 2
"$AIZO" hvf-check || { echo "HVF smoke: BLOCKED (no TCG fallback performed)"; exit 3; }
cfg=$(mktemp -t aizo-hvf.XXXXXX)
cat > "$cfg" <<T
[vm]
name = "hvf-smoke"
memory_mib = 512
vcpus = 2
accel = "hvf"
allow_emulation = false
kernel = "artifacts/bzImage-min"
initrd = "artifacts/initramfs-min.cpio.zst"
cmdline_extra = ""
T
"$AIZO" boot "$cfg" --json; rc=$?
rm -f "$cfg"
[ $rc -eq 0 ] && echo "HVF smoke: PASS (see accel field above; must be hvf)" || echo "HVF smoke: rc=$rc (3 = accelerator unavailable)"
exit $rc
