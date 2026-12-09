//! CPU and memory telemetry. Parsers are pure functions over procfs text so they are testable
//! anywhere; thin readers wrap them. Host and guest numbers are never summed (they overlap).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MemInfo {
    pub total_kb: u64,
    pub free_kb: u64,
    pub available_kb: u64,
}

impl MemInfo {
    pub fn parse(s: &str) -> Option<Self> {
        let (mut total, mut free, mut avail) = (None, None, None);
        for l in s.lines() {
            let mut it = l.split_whitespace();
            match (it.next(), it.next().and_then(|v| v.parse::<u64>().ok())) {
                (Some("MemTotal:"), Some(v)) => total = Some(v),
                (Some("MemFree:"), Some(v)) => free = Some(v),
                (Some("MemAvailable:"), Some(v)) => avail = Some(v),
                _ => {}
            }
        }
        let total_kb = total?;
        let free_kb = free?;
        // Very old kernels lack MemAvailable; fall back to MemFree (an underestimate of headroom).
        Some(Self {
            total_kb,
            free_kb,
            available_kb: avail.unwrap_or(free_kb),
        })
    }
    /// Memory the guest cannot reclaim: MemTotal - MemAvailable.
    pub fn used_kb(&self) -> u64 {
        self.total_kb.saturating_sub(self.available_kb)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

impl CpuTimes {
    /// Parse the aggregate `cpu ` line of /proc/stat. idle+iowait count as idle; steal counts as busy
    /// time of the host, not the guest, so it is excluded from `busy` but kept in `total`.
    pub fn parse(s: &str) -> Option<Self> {
        let l = s.lines().find(|l| l.starts_with("cpu "))?;
        let v: Vec<u64> = l
            .split_whitespace()
            .skip(1)
            .map(|x| x.parse().unwrap_or(0))
            .collect();
        if v.len() < 8 {
            return None;
        }
        let (user, nice, sys, idle, iowait, irq, softirq, steal) =
            (v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]);
        let busy = user + nice + sys + irq + softirq;
        Some(Self {
            busy,
            total: busy + idle + iowait + steal,
        })
    }
}

/// Busy percentage between two samples (0.0 when no time elapsed).
pub fn cpu_busy_pct(a: CpuTimes, b: CpuTimes) -> f64 {
    let dt = b.total.saturating_sub(a.total);
    if dt == 0 {
        return 0.0;
    }
    100.0 * b.busy.saturating_sub(a.busy) as f64 / dt as f64
}

/// VmRSS / VmHWM (kB) from /proc/<pid>/status.
pub fn parse_proc_status(s: &str) -> (Option<u64>, Option<u64>) {
    let get = |k: &str| {
        s.lines()
            .find_map(|l| l.strip_prefix(k)?.split_whitespace().next()?.parse().ok())
    };
    (get("VmRSS:"), get("VmHWM:"))
}

/// utime+stime in clock ticks from /proc/<pid>/stat (fields 14 and 15; the comm field may hold spaces).
pub fn parse_proc_stat_ticks(s: &str) -> Option<u64> {
    let rest = &s[s.rfind(')')? + 1..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    // After ')' field 3 (state) is f[0]; utime is field 14 => f[11], stime => f[12].
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

pub fn parse_uptime_ms(s: &str) -> Option<u64> {
    let secs: f64 = s.split_whitespace().next()?.parse().ok()?;
    Some((secs * 1000.0) as u64)
}

pub fn read_to_string(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo() {
        let m = MemInfo::parse(
            "MemTotal:  100 kB\nMemFree: 40 kB\nMemAvailable: 60 kB\nBuffers: 1 kB\n",
        )
        .unwrap();
        assert_eq!((m.total_kb, m.available_kb, m.used_kb()), (100, 60, 40));
        assert!(MemInfo::parse("garbage").is_none());
        let old = MemInfo::parse("MemTotal: 10 kB\nMemFree: 4 kB\n").unwrap();
        assert_eq!(old.available_kb, 4);
    }

    #[test]
    fn cpu() {
        let a = CpuTimes::parse("cpu  10 0 10 80 0 0 0 0 0 0\ncpu0 1 1 1 1 1 1 1 1\n").unwrap();
        let b = CpuTimes::parse("cpu  20 0 20 160 0 0 0 0 0 0\n").unwrap();
        assert_eq!(a.busy, 20);
        assert!((cpu_busy_pct(a, b) - 20.0).abs() < 1e-9);
        assert_eq!(cpu_busy_pct(a, a), 0.0);
        assert!(CpuTimes::parse("cpu 1 2").is_none());
    }

    #[test]
    fn proc_parsers() {
        assert_eq!(
            parse_proc_status("Name:\tq\nVmHWM:\t 900 kB\nVmRSS:\t 800 kB\n"),
            (Some(800), Some(900))
        );
        let st = "123 (qemu sys x86) S 1 2 3 4 5 6 7 8 9 10 111 222 0 0 20 0 1";
        assert_eq!(parse_proc_stat_ticks(st), Some(333));
        assert_eq!(parse_uptime_ms("12.50 30.0"), Some(12500));
    }
}
