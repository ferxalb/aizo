//! Host resource sampling through `ps` (portable across macOS and Linux, no private APIs).
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub rss_kb: u64,
    pub cpu_secs: f64,
}

/// "0:01.23", "12:34", "1:02:03" -> seconds.
pub fn parse_cpu_time(s: &str) -> Option<f64> {
    let mut total = 0.0;
    for part in s.trim().split(':') {
        total = total * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(total)
}

pub fn parse_ps(line: &str) -> Option<Sample> {
    let mut it = line.split_whitespace();
    let rss_kb = it.next()?.parse().ok()?;
    let cpu_secs = parse_cpu_time(it.next()?)?;
    Some(Sample { rss_kb, cpu_secs })
}

pub fn sample(pid: u32) -> Option<Sample> {
    let o = Command::new("ps")
        .args(["-o", "rss=,time=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    parse_ps(&String::from_utf8_lossy(&o.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses() {
        assert_eq!(parse_cpu_time("0:01.50"), Some(1.5));
        assert_eq!(parse_cpu_time("1:02:03"), Some(3723.0));
        assert_eq!(parse_cpu_time("x"), None);
        assert_eq!(
            parse_ps("  51200  0:03.25\n"),
            Some(Sample {
                rss_kb: 51200,
                cpu_secs: 3.25
            })
        );
        assert_eq!(parse_ps(""), None);
    }
}
