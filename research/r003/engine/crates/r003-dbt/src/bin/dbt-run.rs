//! `dbt-run [--stats] PROG.elf [ARGS...]`: run a static x86-64 Linux program on the R003 same-ISA engine with the
//! portable host passthrough kernel. Exits with the guest's exit status; engine failures exit 70.
//! `--stats` prints one JSON line of engine counters to stderr. Trusted code only: this is not a sandbox.
use r003_dbt::{Engine, HostKernel};

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let stats = a.first().is_some_and(|s| s == "--stats");
    if stats {
        a.remove(0);
    }
    let Some(prog) = a.first().cloned() else {
        eprintln!("usage: dbt-run [--stats] PROG.elf [ARGS...]");
        std::process::exit(2);
    };
    let elf = match std::fs::read(&prog) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("dbt-run: {prog}: {e}");
            std::process::exit(2);
        }
    };
    let argv: Vec<&str> = a.iter().map(String::as_str).collect();
    let t0 = std::time::Instant::now();
    let mut eng = match Engine::load(&elf, &argv, &["PATH=/bin"]) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("dbt-run: load: {e}");
            std::process::exit(70);
        }
    };
    let load_us = t0.elapsed().as_micros();
    let mut k = HostKernel::new(eng.mem_services(), false);
    let r = eng.run(&mut k);
    let wall_us = t0.elapsed().as_micros();
    if stats {
        let s = &eng.stats;
        eprintln!(
            "{{\"tool\":\"dbt-run\",\"load_us\":{load_us},\"wall_us\":{wall_us},\"blocks\":{},\"guest_insns_translated\":{},\"guest_bytes_translated\":{},\"cache_bytes\":{},\"dispatches\":{},\"chain_patches\":{},\"syscalls\":{},\"indirect_misses\":{},\"translate_us\":{},\"unhandled_syscalls\":{:?}}}",
            s.blocks,
            s.guest_insns_translated,
            s.guest_bytes_translated,
            s.cache_bytes,
            s.dispatches,
            s.chain_patches,
            s.syscalls,
            s.indirect_misses,
            s.translate_ns / 1000,
            k.unhandled
        );
    }
    match r {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("dbt-run: {e}");
            std::process::exit(70);
        }
    }
}
