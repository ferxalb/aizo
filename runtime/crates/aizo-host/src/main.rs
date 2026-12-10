//! `AiZO` (bundle executable `aizo-app`): the native host of the AiZO guest.
//!
//! Modes: default = interactive launch; `--smoke` = headless acceptance run; `--verify` = integrity check;
//! `--reaper <pid>` = internal watchdog.
mod app;
mod bundle;
mod launch;
mod manifest;
mod metrics;
mod sha256;
mod smoke;
mod sys;

use bundle::{Bundle, StateDirs};
use std::process::ExitCode;

const USAGE: &str = "usage: AiZO [--compat-tcg]
       AiZO --smoke [--compat-tcg] [--idle-secs N]   headless end-to-end acceptance run (JSON report)
       AiZO --verify                                 verify bundle integrity manifest
       AiZO --version
developer: --contents <dir> uses an assembled Contents/ directory instead of the running bundle";

fn opt<'a>(a: &'a [String], n: &str) -> Option<&'a str> {
    a.iter()
        .position(|x| x == n)
        .and_then(|i| a.get(i + 1))
        .map(|s| s.as_str())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if let Some(pid) = opt(&args, "--reaper").and_then(|p| p.parse().ok()) {
        return launch::reaper_main(pid);
    }
    if has("--version") {
        println!("AiZO {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if has("--help") || has("-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    // Finder passes -psn_* on old systems; ignore anything we do not know only if it is that.
    if let Some(bad) = args.iter().find(|a| {
        !matches!(
            a.as_str(),
            "--smoke" | "--verify" | "--compat-tcg" | "--idle-secs" | "--contents"
        ) && !a.starts_with("-psn_")
            && !(a.parse::<f64>().is_ok() || std::path::Path::new(a).is_absolute())
    }) {
        eprintln!("aizo-app: unknown argument {bad}\n{USAGE}");
        return ExitCode::from(2);
    }
    let bundle = match opt(&args, "--contents") {
        Some(c) => Bundle::at(c.into()),
        None => match std::env::current_exe()
            .ok()
            .and_then(|e| Bundle::from_exe(&e))
        {
            Some(b) => b,
            None => {
                eprintln!("aizo-app: not running from an AiZO.app bundle; use --contents <dir>");
                return ExitCode::from(2);
            }
        },
    };
    let dirs = match StateDirs::resolve(
        std::env::var("HOME").ok().as_deref(),
        std::env::var("AIZO_STATE_DIR").ok().as_deref(),
    )
    .and_then(|d| {
        d.create()
            .map(|_| d)
            .map_err(|e| format!("cannot create state directory: {e}"))
    }) {
        Ok(d) => d,
        Err(e) => {
            sys::alert("AiZO cannot start", &e, "OK", None);
            return ExitCode::from(2);
        }
    };
    if has("--verify") {
        return match launch::verify_bundle(&bundle) {
            Ok(m) => {
                println!(
                    "bundle OK: AiZO {}, {} files, qemu {}, kernel {}",
                    m.app_version,
                    m.files.len(),
                    m.qemu_version,
                    m.kernel_version
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }
    // One running instance per user: the lock is held for the life of the process.
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dirs.lock_file());
    let Ok(lock) = lock else {
        sys::alert(
            "AiZO cannot start",
            "Cannot open the AiZO lock file in the state directory.",
            "OK",
            None,
        );
        return ExitCode::from(2);
    };
    if !sys::try_lock_exclusive(&lock) {
        eprintln!("aizo-app: another AiZO instance is already running");
        return ExitCode::SUCCESS;
    }
    let compat = has("--compat-tcg");
    if has("--smoke") {
        let idle = opt(&args, "--idle-secs")
            .and_then(|s| s.parse().ok())
            .unwrap_or(5.0);
        let mode = if compat {
            launch::Mode::CompatTcg
        } else {
            launch::Mode::Accelerated
        };
        return smoke::main_smoke(&bundle, &dirs, mode, idle);
    }
    app::run(&bundle, &dirs, compat)
}
