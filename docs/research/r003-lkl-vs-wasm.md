# R003 — Native kernel library (LKL) vs AOT WebAssembly kernel (Unkernel)

Inputs:
- R002, upstream Unkernel, measured on the reference Intel Mac (i5-10400F, macOS, n=30).
- R003, LKL plus the same-ISA engine, measured in a cloud Linux VM (Xeon 2.30 GHz, 4 vCPU).

**The two sets of numbers come from different hosts and must not be divided into each other.** The table compares architectural properties. Numbers appear only with their host.

| Axis | Native LKL (+ R003 engine) | AOT Wasm kernel (Unkernel: Linux → wasm, user code on the kwemu aarch64 interpreter/JIT) |
|---|---|---|
| Host portability | One build per host architecture. xlinuxfs proves Darwin arm64+x86_64 builds of a **6.12** fixed profile (714 objects, LLVM 19); not yet built here (macOS CI job pending). Upstream LKL builds on Linux/Windows hosts. The R003 **engine is same-ISA x86-64**: no path on Apple Silicon without a cross-ISA translator (out of scope) | One `.wasm` runs on any engine with JSPI: browser, Node, and potentially wasmtime/V8 embedded in Rust. Architecture-independent by construction |
| Guest ISA | x86-64 guests on x86-64 hosts only | aarch64 guests on every host (interpreted/JITted) |
| Kernel-path speed | **[obs, cloud]** boot to a usable kernel 15–50 ms; syscall 15–50 µs (slow, see process-boundary §1); ext4 at host speed | **[obs, Mac R002]** boot to shell 525 ms; fork+exec 994 µs |
| User compute speed | **[obs, cloud]** arithmetic, memory and SIMD at native speed (ratios ≈ 1.0–1.2×); calls 3.4× and indirect branches 8× native after one optimisation | **[obs, Mac R002]** gzip 3.2× and gunzip 1.5× *slower than x86 TCG* (kwemu interprets aarch64) |
| Security / isolation | **None.** Kernel, engine and guest share one host process with full host privileges; the engine is trusted-code only. A boundary needs SFI in the translator or a host-process-per-guest design with IPC to the kernel | Wasm linear memory is a sandbox (bounds-checked). The kernel's imports (83 functions, R002 §6) are the attack surface: a meaningful, auditable boundary already exists |
| Process model | Must be built (address spaces, fork, signals, threads, TLS: see `r003-process-boundary.md`) | Provided: kwemu runs real aarch64 user processes under the wasm kernel (Alpine works unmodified, R002) |
| Licensing | GPL-2.0 kernel **statically linked** into the Rust host binary: the host binary becomes a combined work. GPL compliance (source offer for the whole binary) is required or the kernel must live in a separate process | Kernel and kwemu are GPL-2.0, the SDK is MIT. Loading the GPL `.wasm` in-process is a combined-work question as well (R002 §6); a separate worker/process is the conservative design |
| Maintenance | Upstream `lkl/linux` tracks mainline (pinned at 6.18.0, close to AiZO's 6.18.67). The Darwin port is a third-party fork on 6.12 with a fixed object profile replayed outside Kbuild, so every kernel bump means re-exporting the profile | Single-vendor project; custom kernel patches plus kwemu. Bumping means taking their release |
| Unsafe surface in AiZO | FFI to LKL plus raw mapping/execution in the engine (all in two `sys.rs` files) | A Wasm runtime dependency (large) plus a JSPI requirement |

## Reading
- **[obs]** LKL wins decisively on kernel-path latency, and the same-ISA engine wins decisively on user compute.
- **[src]** Neither advantage reaches a product without a process model and an isolation boundary. Unkernel already has both.
- **[hyp]** Adding SFI to the R003 translator (masking or guarding every guest memory access) would cost a share of the native-speed compute advantage. Wasm engines pay a similar cost today. This has not been measured.
- **[hyp]** The realistic native-LKL product shape is narrower: a host-side ext4/rootfs library (what xlinuxfs does), not the execution foundation.
