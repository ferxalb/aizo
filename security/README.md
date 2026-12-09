# Security notes (Milestone 001)

* **Supply chain:** sources pinned by sha256 in `versions.env`; kernel additionally verified against kernel.org's
  PGP-signed `sha256sums.asc` (key in `keys/kernel-org-autosigner.asc`, fingerprint B886 8C80 BA62 A1FF FAF5 FDA9 632D 3A06
  589D A6B1); Buildroot's `.sign` verified with Arnout Vandecappelle's key (`keys/buildroot-arnout.asc`, fingerprint
  18C7 DF28 19C1 733D 822D 599E A500 D6EE 9CB0 E540) at pin time. Cargo dependencies are locked (`Cargo.lock`, `--locked`).
  Not yet done: `cargo vet`/`cargo deny`, SBOM, reproducible *rootfs* check.
* **Host safety:** no host disks/dirs are attached; `qemu_extra_args` rejects storage/USB passthrough flags; QEMU is
  started with `-nodefaults`; networking is off unless `devices.network = true` (user-mode, `restrict=on`).
  No privileged host change is performed by any script. Nothing listens on a TCP port.
* **Control channel:** unix socket in a `0700` run directory; closed request enum; 64 KiB line cap; no command execution.
  The channel is not authenticated beyond filesystem permissions of the run dir — acceptable for a single-user dev tool,
  to be replaced by per-session capability tokens before any multi-user or remote use.
* **Guest hardening kept on:** see `docs/adr/0002`. Production kernel has no modules, no `/dev/mem`, no debug facilities.
  Not enabled: SELinux/AppArmor/BPF-LSM, audit, keyring (kselftest shows landlock/keyctl tests depend on KEYS/AUDIT).
* **Guest is root-only, single tenant** in M001. Spaces are container-level isolation; see ADR-0008.
* **Secrets:** none exist in the repo or guest. Future provider keys live in the host-side Model Gateway only.
