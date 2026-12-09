//! AiZO Pulse v0. Real data only: every field is read from /proc, /sys or /run/aizo at sample time; anything that
//! cannot be read is `None`/empty (never invented). Guest-only: host-side figures (QEMU RSS/CPU) are measured by the
//! host and are NOT included here, so guest and host numbers can never be summed by accident.
use serde::{Deserialize, Serialize};
use std::fs;

pub mod sys;

pub const SNAPSHOT_PATH: &str = "/run/aizo/pulse.json";
pub const SHELL_STATE_PATH: &str = "/run/aizo/shell.json";
pub const SPACES_DIR: &str = "/run/aizo/spaces";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PulseSelf {
    /// Resident set of the pulse process itself (kB) and its cumulative CPU time in clock ticks.
    pub rss_kb: Option<u64>,
    pub cpu_ticks: u64,
    pub samples: u64,
    /// Percent of one CPU consumed by pulse since it started (cpu_ticks / wall).
    pub cpu_pct_lifetime: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub schema: u32,
    pub uptime_s: f64,
    pub kernel: String,
    pub arch: String,
    pub runtime_state: String,
    pub mem_total_kb: u64,
    /// MemTotal - MemAvailable (what the guest cannot cheaply reclaim). Guest view, not host footprint.
    pub mem_used_kb: u64,
    pub cpu_pct: f64,
    pub procs: u32,
    pub spaces_active: u32,
    /// Seconds from kernel start to the shell's first presented frame (None until the shell reports it).
    pub boot_secs: Option<f64>,
    pub display: Option<(u32, u32)>,
    pub compositor: String,
    pub pulse: PulseSelf,
}

pub fn parse_uptime(s: &str) -> Option<f64> {
    s.split_whitespace().next()?.parse().ok()
}

/// utime+stime (ticks) from the contents of /proc/<pid>/stat. The comm field may contain spaces/parens,
/// so fields are counted after the last ')'.
pub fn parse_stat_ticks(s: &str) -> Option<u64> {
    let rest = &s[s.rfind(')')? + 1..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    // after ')' : state(0) ppid(1) ... utime is overall field 14 => index 11, stime index 12
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

pub fn count_pids(dir: &str) -> u32 {
    fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|e| {
                    e.file_name()
                        .to_str()
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                })
                .count() as u32
        })
        .unwrap_or(0)
}

pub fn count_dirs(dir: &str) -> u32 {
    fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .count() as u32
        })
        .unwrap_or(0)
}

/// Shell state file written by aizo-shell: {"pid":N,"state":"...","width":W,"height":H,"boot_secs":S,...}
pub fn read_shell_state() -> Option<serde_json::Value> {
    serde_json::from_str(&fs::read_to_string(SHELL_STATE_PATH).ok()?).ok()
}

pub struct Sampler {
    prev_cpu: Option<aizo_telemetry::CpuTimes>,
    start_uptime: f64,
    samples: u64,
    kernel: String,
    arch: String,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    pub fn new() -> Self {
        let (kernel, arch) = sys::uname();
        Self {
            prev_cpu: None,
            start_uptime: fs::read_to_string("/proc/uptime")
                .ok()
                .and_then(|s| parse_uptime(&s))
                .unwrap_or(0.0),
            samples: 0,
            kernel,
            arch,
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        self.samples += 1;
        let uptime = fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|s| parse_uptime(&s))
            .unwrap_or(0.0);
        let mem = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| aizo_telemetry::MemInfo::parse(&s))
            .unwrap_or_default();
        let cpu = fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|s| aizo_telemetry::CpuTimes::parse(&s));
        let cpu_pct = match (self.prev_cpu, cpu) {
            (Some(a), Some(b)) => aizo_telemetry::cpu_busy_pct(a, b),
            _ => 0.0,
        };
        self.prev_cpu = cpu;
        let shell = read_shell_state();
        let alive =
            |pid: Option<u64>| pid.is_some_and(|p| fs::metadata(format!("/proc/{p}")).is_ok());
        let (compositor, boot_secs, display) = match &shell {
            Some(v) => {
                let up = alive(v["pid"].as_u64());
                let name = v["name"].as_str().unwrap_or("aizo-shell");
                let st = v["state"].as_str().unwrap_or("unknown");
                let comp = if up {
                    format!("{name}: {st}")
                } else {
                    format!("{name}: not running")
                };
                let res = match (v["width"].as_u64(), v["height"].as_u64()) {
                    (Some(w), Some(h)) => Some((w as u32, h as u32)),
                    _ => None,
                };
                (comp, v["boot_secs"].as_f64(), res)
            }
            None => ("none".to_string(), None, None),
        };
        let ticks = fs::read_to_string("/proc/self/stat")
            .ok()
            .and_then(|s| parse_stat_ticks(&s))
            .unwrap_or(0);
        let rss = fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| aizo_telemetry::parse_proc_status(&s).0);
        let hz = sys::clk_tck() as f64;
        let wall = (uptime - self.start_uptime).max(0.001);
        Snapshot {
            schema: 1,
            uptime_s: uptime,
            kernel: self.kernel.clone(),
            arch: self.arch.clone(),
            runtime_state: if shell.is_some() {
                "running".into()
            } else {
                "booted".into()
            },
            mem_total_kb: mem.total_kb,
            mem_used_kb: mem.used_kb(),
            cpu_pct,
            procs: count_pids("/proc"),
            spaces_active: count_dirs(SPACES_DIR),
            boot_secs,
            display,
            compositor,
            pulse: PulseSelf {
                rss_kb: rss,
                cpu_ticks: ticks,
                samples: self.samples,
                cpu_pct_lifetime: 100.0 * (ticks as f64 / hz) / wall,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_parses() {
        assert_eq!(parse_uptime("12.34 56.78\n"), Some(12.34));
        assert_eq!(parse_uptime(""), None);
    }

    #[test]
    fn stat_ticks_handle_hostile_comm() {
        // comm contains spaces and parens; utime=7 stime=5 are fields 14/15.
        let s = "42 (a) b)c) S 1 42 42 0 -1 4194560 100 0 0 0 7 5 0 0 20 0 1 0 100 1000 10";
        assert_eq!(parse_stat_ticks(s), Some(12));
        assert_eq!(parse_stat_ticks("garbage"), None);
    }

    #[test]
    fn snapshot_roundtrips() {
        let s = Snapshot {
            schema: 1,
            display: Some((1024, 768)),
            ..Default::default()
        };
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Snapshot>(&j).unwrap(), s);
    }
}
