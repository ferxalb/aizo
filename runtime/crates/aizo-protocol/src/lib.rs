//! Host <-> guest wire protocol: newline-delimited JSON over a virtio-console port.
//!
//! The channel is not authenticated by itself: the transport is a point-to-point virtio port
//! exposed by the hypervisor to exactly one host process (a unix socket in a 0700 run dir).
//! The guest must still treat every request as untrusted input, hence the size cap and the
//! closed `Request` enum (no generic "run command" request exists, by design).
use serde::{Deserialize, Serialize};

/// Name of the virtio-serial port the guest agent listens on.
pub const AGENT_PORT_NAME: &str = "org.aizo.agent.0";
/// Maximum accepted line length in bytes; longer lines are rejected.
pub const MAX_LINE: usize = 64 * 1024;
/// Console marker printed by the guest once all readiness checks passed.
pub const READY_MARKER: &str = "AIZO_READY";

/// Graphics smoke-test pattern: four vertical bands (R, G, B, white) across the full framebuffer width.
pub const GFX_STRIPES: [(u8, u8, u8); 4] = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255)];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Ask for the readiness report computed at guest start-up.
    Hello,
    Ping,
    /// Memory / CPU telemetry snapshot.
    Status,
    /// Run the AiZO Space lifecycle self-test (create, limit, destroy, persist).
    SpaceTest,
    /// Graphical smoke test: draw a known pattern to /dev/fb0.
    GfxTest,
    /// Graceful power-off through PID 1.
    Shutdown,
    /// Crash the agent on purpose (honoured only with `aizo.debug=1` on the kernel cmdline).
    Abort,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

impl Check {
    pub fn new(name: &str, ok: bool, detail: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ok,
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ready {
    pub agent_version: String,
    pub kernel_release: String,
    pub pid1: String,
    pub uptime_ms: u64,
    pub ready: bool,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuestStatus {
    pub uptime_ms: u64,
    pub mem_total_kb: u64,
    pub mem_available_kb: u64,
    pub mem_used_kb: u64,
    pub cpu_busy_pct: f64,
    pub cpu_sample_ms: u64,
    pub nr_procs: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestReport {
    pub name: String,
    pub passed: u32,
    pub failed: u32,
    pub checks: Vec<Check>,
    /// Named durations in microseconds (e.g. space_create_us, space_destroy_us).
    pub timings_us: Vec<(String, u64)>,
}

impl TestReport {
    pub fn from_checks(name: &str, checks: Vec<Check>, timings_us: Vec<(String, u64)>) -> Self {
        let passed = checks.iter().filter(|c| c.ok).count() as u32;
        let failed = checks.len() as u32 - passed;
        Self {
            name: name.into(),
            passed,
            failed,
            checks,
            timings_us,
        }
    }
    pub fn ok(&self) -> bool {
        self.failed == 0 && self.passed > 0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Ready(Ready),
    Pong,
    Status(GuestStatus),
    Report(TestReport),
    Ack,
    Error { message: String },
}

#[derive(Debug)]
pub enum ProtocolError {
    TooLong(usize),
    Json(serde_json::Error),
}
impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLong(n) => write!(f, "protocol line of {n} bytes exceeds {MAX_LINE}"),
            Self::Json(e) => write!(f, "malformed protocol message: {e}"),
        }
    }
}
impl std::error::Error for ProtocolError {}

pub fn encode<T: Serialize>(msg: &T) -> String {
    let mut s = serde_json::to_string(msg).expect("protocol types always serialize");
    s.push('\n');
    s
}

pub fn decode<'a, T: Deserialize<'a>>(line: &'a str) -> Result<T, ProtocolError> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.len() > MAX_LINE {
        return Err(ProtocolError::TooLong(line.len()));
    }
    serde_json::from_str(line).map_err(ProtocolError::Json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_roundtrip() {
        for r in [
            Request::Hello,
            Request::Ping,
            Request::Status,
            Request::SpaceTest,
            Request::Shutdown,
        ] {
            let s = encode(&r);
            assert!(s.ends_with('\n'));
            assert_eq!(decode::<Request>(&s).unwrap(), r);
        }
    }

    #[test]
    fn wire_format_is_stable() {
        assert_eq!(encode(&Request::Ping), "{\"type\":\"ping\"}\n");
        assert_eq!(encode(&Event::Pong), "{\"type\":\"pong\"}\n");
    }

    #[test]
    fn rejects_unknown_and_oversized() {
        assert!(decode::<Request>("{\"type\":\"exec\",\"cmd\":\"sh\"}").is_err());
        assert!(decode::<Request>("not json").is_err());
        let big = format!("{{\"type\":\"{}\"}}", "a".repeat(MAX_LINE));
        assert!(matches!(
            decode::<Request>(&big),
            Err(ProtocolError::TooLong(_))
        ));
    }

    #[test]
    fn report_counts() {
        let r = TestReport::from_checks(
            "t",
            vec![Check::new("a", true, ""), Check::new("b", false, "x")],
            vec![],
        );
        assert_eq!((r.passed, r.failed), (1, 1));
        assert!(!r.ok());
    }
}
