# ADR-0004 Rust userspace: static musl binaries, tiny dependency set

**Decision:** `runtime/` is one Cargo workspace (Edition 2024, resolver 3, MSRV 1.88, tracking `stable` in `runtime/rust-toolchain.toml`): `aizo-protocol` (closed Request/Event enums, JSON
lines), `aizo-telemetry` (pure procfs parsers), `aizo-resource` (VM + Space limit validation), `aizo-runtime` (config,
host/accel detection, QEMU argv, VM lifecycle), `aizo-cli` (`aizo`), `aizo-guest-agent`, `aizo-init`. Modules rather
than daemons: only two guest processes exist (init, agent). Dependencies: `serde`, `serde_json`, `toml` (parse only),
`libc`. No HTTP server, DB, async runtime or Chromium. Guest binaries are built by cargo for
`x86_64-unknown-linux-musl` (`opt-level=s`, LTO, panic=abort, stripped) and copied into the Buildroot target by the
post-build script; Buildroot packages are not used for them because the workspace is the source of truth and incremental
cargo builds are faster. `unsafe` is confined to `sys.rs` in the agent and init (each block has a SAFETY note);
`unsafe_op_in_unsafe_fn` is denied. Fork use in the agent relies on it being single-threaded (documented in `sys::fork`).
