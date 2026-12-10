# ADR-0018 Hosted kernel (Unkernel) evaluation — provisional: NO-GO as product backend yet, CONTINUE one more measurement step
**Status:** provisional, written from incomplete evidence (see `docs/research/r002-hosted-kernel.md` §5).
**Hypothesis:** an upstream hosted kernel gives AiZO a meaningfully better execution foundation than TCG on an Intel Mac without HVF.
**Evidence (n=30, this Mac):** real Linux + Linux apps (incl. Xorg/xterm/xeyes) work unmodified; boot 4.7x, fork/exec 5x, shutdown 8x faster than
TCG; but user compute is 1.5-3.2x slower than x86 TCG and host memory is higher. Desktop composition (FP/SIMD heavy) is unmeasured.
**Decision:** do not adopt as backend, do not integrate into the Rust runtime, no Node dependency. The hypothesis is neither confirmed nor
rejected: it is confirmed for kernel-bound work and contradicted for compute-bound work, and AiZO's product workload (desktop composition) is the deciding unknown.
**Next milestone (only step proposed):** run `aizo-shell --replay` (aarch64 and x86_64 builds, same source) on Unkernel vs TCG, plus the browser
runtime battery (`benchmarks/browser/`). If composition on kwemu is not within ~2x of TCG, reject.
Constraints kept: no fork, no kernel rebuild, no host security changes, AiZO kernel unchanged.
