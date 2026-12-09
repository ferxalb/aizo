# AGENTS.md — rules for contributors and coding agents

1. **Measured, not claimed.** Never fabricate or estimate results. Benchmarks come from `make benchmark` raw JSONL.
   Label every number with accelerator (TCG vs HVF/KVM), run count and host. <30 runs = preliminary.
2. **No fake success.** Make targets and scripts must do the work or fail with a meaningful exit code.
3. **Upstream first.** Linux is consumed from kernel.org, pinned in `versions.env` with sha256 + PGP check.
   Downstream kernel patches go in `kernel/patches/` with justification in an ADR. Do not weaken upstream security
   options to improve a benchmark.
4. **One variable at a time** when optimizing; record before/after in `benchmarks/results/`.
5. **Rust:** `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` must pass (`make test-rust`). Minimal
   dependencies (currently serde, serde_json, toml, libc). `unsafe` only in the audited `sys.rs` wrappers, each block
   with a SAFETY comment.
6. **Host safety:** never attach host disks or mount host directories into guests; no privileged host changes; no
   secrets in the guest; networking off by default; no unauthenticated remote control endpoints.
7. **AI stays outside the kernel.** The kernel and guest must work with every AI service disabled. Any future AI
   instruction reaches privileged operations only via deterministic validation + capability authorization.
8. **Do not commit** downloaded sources, `build/`, large images or `artifacts/` (hashes live in manifests).
9. Record architectural decisions as ADRs in `docs/adr/`.
