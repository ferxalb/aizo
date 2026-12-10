//! R003 same-ISA execution engine (research, trusted code only — NOT an isolation boundary).
//!
//! Runs static x86-64 Linux ELF programs on an x86-64 host by translating basic blocks into a code cache and
//! executing them natively. Ordinary instructions run unmodified (re-encoded at a new address); control flow and
//! `syscall` are rewritten so the engine keeps control and every Linux system call reaches a pluggable [`Kernel`]
//! — a host passthrough, or the hosted Linux kernel (LKL) in r003-lkl.
//!
//! Portable core: ELF planning (r003-elf), translation (translate.rs, emit.rs), dispatch (engine.rs) and the
//! Linux ABI (kernel.rs) contain no OS-specific code. Host operations are confined to `sys.rs` (POSIX only).
pub mod emit;
pub mod engine;
pub mod kernel;
pub mod sys;
pub mod translate;

pub use engine::{Engine, Stats};
pub use kernel::{HostKernel, Kernel, Sys};
