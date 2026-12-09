# ADR-0001 Kernel: upstream Linux 6.18.67 LTS, verified, unpatched
**Status:** accepted. **Decision:** consume vanilla `linux-6.18.67.tar.xz` from cdn.kernel.org. The sha256 is pinned in
`versions.env`; `scripts/fetch.sh` re-verifies it and additionally checks it against kernel.org's PGP-signed
`sha256sums.asc` (autosigner key B886 8C80 BA62 A1FF FAF5 FDA9 632D 3A06 589D A6B1, stored in `security/keys/`).
**Why 6.18:** newest longterm series on 2026-12-09 → longest support horizon; recent enough for modern cgroup v2,
landlock, EROFS and virtio-gpu fbdev paths. 6.12/6.6 were considered: older but no capability we need is missing in
6.18, and Buildroot 2026.02 supports 6.18 headers. **Downstream patch set: empty** (`kernel/patches/` is applied
if populated). **Identification:** `CONFIG_LOCALVERSION="-aizo-m001"` (`-aizo-m001-debug`), `LOCALVERSION_AUTO=n`,
so `uname -r` = `6.18.67-aizo-m001` and never claims to be a different upstream version. The scheduler, allocator,
network stack and filesystems are untouched; changing any requires profiling evidence recorded in a new ADR.
