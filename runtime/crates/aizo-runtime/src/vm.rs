//! VM lifecycle: spawn QEMU, wait for structured guest readiness, talk to the guest agent,
//! shut down gracefully (guest-initiated power-off first, forced kill only as a last resort).
use crate::config::{Accel, RuntimeConfig};
use crate::host::{AccelError, HostInfo};
use crate::qemu::{self, RunDir};
use aizo_protocol::{Event, Ready, Request, decode, encode};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum VmError {
    Accel(AccelError),
    Io(std::io::Error),
    Spawn(String),
    /// Guest did not report readiness in time. Carries the tail of the serial log.
    BootTimeout {
        secs: u64,
        serial_tail: String,
    },
    /// QEMU exited before the guest became ready.
    Exited {
        status: String,
        serial_tail: String,
    },
    Protocol(String),
    NotReady(Vec<String>),
    Timeout(&'static str),
}
impl std::fmt::Display for VmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Accel(e) => write!(f, "{e}"),
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Spawn(e) => write!(f, "cannot start QEMU: {e}"),
            Self::BootTimeout { secs, serial_tail } => write!(
                f,
                "guest not ready after {secs}s; serial tail:\n{serial_tail}"
            ),
            Self::Exited {
                status,
                serial_tail,
            } => write!(
                f,
                "QEMU exited early ({status}); serial tail:\n{serial_tail}"
            ),
            Self::Protocol(e) => write!(f, "protocol error: {e}"),
            Self::NotReady(c) => write!(
                f,
                "guest reported failed readiness checks: {}",
                c.join(", ")
            ),
            Self::Timeout(w) => write!(f, "timed out waiting for {w}"),
        }
    }
}
impl std::error::Error for VmError {}
impl From<std::io::Error> for VmError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HostProcStats {
    pub rss_kb: u64,
    pub hwm_kb: u64,
    pub cpu_ticks: u64,
}

#[derive(Debug)]
pub struct ShutdownInfo {
    /// QEMU exited on its own within the shutdown timeout.
    pub graceful: bool,
    pub elapsed: Duration,
    /// QEMU's exit status was success. Only `graceful && exit_ok` is a clean shutdown.
    pub exit_ok: bool,
    /// The shutdown request itself failed (kept, not discarded: the cause of a forced kill).
    pub request_error: Option<String>,
    /// The timeout elapsed and QEMU had to be killed.
    pub timed_out: bool,
}

impl ShutdownInfo {
    pub fn clean(&self) -> bool {
        self.graceful && self.exit_ok && !self.timed_out
    }
}

pub struct Vm {
    child: Child,
    run: RunDir,
    accel: Accel,
    conn: Option<UnixStream>,
    buf: Vec<u8>,
    spawned: Instant,
    boot_timeout: Duration,
    shutdown_timeout: Duration,
    exited: Option<ExitStatus>,
}

fn tail(path: &std::path::Path, n: usize) -> String {
    let s = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = s.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

impl Vm {
    pub fn accel(&self) -> Accel {
        self.accel
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    pub fn run_dir(&self) -> &std::path::Path {
        &self.run.root
    }
    pub fn serial_log(&self) -> std::path::PathBuf {
        self.run.serial_log()
    }
    pub fn since_spawn(&self) -> Duration {
        self.spawned.elapsed()
    }

    /// Validate, resolve the accelerator (no silent fallback) and spawn QEMU.
    pub fn start(cfg: &RuntimeConfig, host: &HostInfo) -> Result<Vm, VmError> {
        cfg.validate().map_err(|e| VmError::Spawn(e.to_string()))?;
        cfg.check_files()
            .map_err(|e| VmError::Spawn(e.to_string()))?;
        let accel = host
            .resolve_accel(cfg.vm.accel, cfg.vm.allow_emulation)
            .map_err(VmError::Accel)?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let root = cfg
            .workspace
            .join(format!("{}-{}-{nanos}", cfg.vm.name, std::process::id()));
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root)?;
        let run = RunDir { root };
        let stderr = std::fs::File::create(run.root.join("qemu.stderr.log"))?;
        let bin = host
            .qemu
            .as_ref()
            .map(|q| q.path.clone())
            .ok_or(VmError::Accel(AccelError::NoQemu))?;
        let child = Command::new(bin)
            .args(qemu::args(cfg, accel, &run))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
            .map_err(|e| VmError::Spawn(e.to_string()))?;
        Ok(Vm {
            child,
            run,
            accel,
            conn: None,
            buf: Vec::new(),
            spawned: Instant::now(),
            boot_timeout: Duration::from_secs(cfg.timeouts.boot_secs),
            shutdown_timeout: Duration::from_secs(cfg.timeouts.shutdown_secs),
            exited: None,
        })
    }

    fn poll_exit(&mut self) -> Option<ExitStatus> {
        if self.exited.is_none() {
            self.exited = self.child.try_wait().ok().flatten();
        }
        self.exited
    }

    fn exited_err(&self, st: ExitStatus) -> VmError {
        let mut t = tail(&self.run.serial_log(), 15);
        let e = tail(&self.run.root.join("qemu.stderr.log"), 5);
        if !e.is_empty() {
            t.push_str("\n[qemu stderr] ");
            t.push_str(&e);
        }
        VmError::Exited {
            status: st.to_string(),
            serial_tail: t,
        }
    }

    /// Read one protocol line with a deadline. Ok(None) = no complete line yet.
    fn read_line(&mut self, wait: Duration) -> Result<Option<String>, VmError> {
        let deadline = Instant::now() + wait;
        loop {
            if let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if self.buf.len() > aizo_protocol::MAX_LINE {
                self.buf.clear();
                return Err(VmError::Protocol("guest sent an oversized line".into()));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            let Some(c) = self.conn.as_mut() else {
                return Ok(None);
            };
            c.set_read_timeout(Some(left.max(Duration::from_millis(1))))?;
            let mut tmp = [0u8; 4096];
            match c.read(&mut tmp) {
                Ok(0) => {
                    self.conn = None;
                    return Ok(None);
                }
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(None);
                }
                // QEMU resets the socket when it exits (or before the guest opens the port): drop the
                // connection and let the caller re-check process state / reconnect.
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::ConnectionReset
                            | std::io::ErrorKind::BrokenPipe
                            | std::io::ErrorKind::ConnectionAborted
                    ) =>
                {
                    self.conn = None;
                    return Ok(None);
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    fn send(&mut self, r: &Request) -> Result<(), VmError> {
        let c = self
            .conn
            .as_mut()
            .ok_or_else(|| VmError::Protocol("no agent connection".into()))?;
        c.write_all(encode(r).as_bytes())?;
        Ok(())
    }

    /// Block until the guest agent answers `Hello` with a readiness report, or fail.
    /// Success requires `ready == true` (all in-guest checks passed), not merely a reply.
    pub fn wait_ready(&mut self) -> Result<(Ready, Duration), VmError> {
        let deadline = self.spawned + self.boot_timeout;
        loop {
            if let Some(st) = self.poll_exit() {
                return Err(self.exited_err(st));
            }
            if Instant::now() >= deadline {
                return Err(VmError::BootTimeout {
                    secs: self.boot_timeout.as_secs(),
                    serial_tail: tail(&self.run.serial_log(), 20),
                });
            }
            if self.conn.is_none() {
                match UnixStream::connect(self.run.agent_sock()) {
                    Ok(s) => self.conn = Some(s),
                    Err(_) => {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                }
            }
            // The guest drops host->guest bytes until the agent opens the port, so poll with Hello.
            if self.send(&Request::Hello).is_err() {
                self.conn = None;
                continue;
            }
            if let Some(line) = self.read_line(Duration::from_millis(20))?
                && let Ok(Event::Ready(r)) = decode::<Event>(&line)
            {
                let took = self.spawned.elapsed();
                if !r.ready {
                    let bad = r
                        .checks
                        .iter()
                        .filter(|c| !c.ok)
                        .map(|c| format!("{}: {}", c.name, c.detail))
                        .collect();
                    return Err(VmError::NotReady(bad));
                }
                return Ok((r, took));
            }
        }
    }

    /// Send one request and wait for its answer (stale `Ready` replies from polling are skipped).
    pub fn request(&mut self, req: &Request, timeout: Duration) -> Result<Event, VmError> {
        if let Some(st) = self.poll_exit() {
            return Err(self.exited_err(st));
        }
        if let Err(e) = self.send(req) {
            // A failed write usually means QEMU just died; report that rather than the EPIPE.
            std::thread::sleep(Duration::from_millis(20));
            return Err(match self.poll_exit() {
                Some(st) => self.exited_err(st),
                None => e,
            });
        }
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(st) = self.poll_exit() {
                return Err(self.exited_err(st));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(VmError::Timeout("guest reply"));
            }
            if let Some(line) = self.read_line(left.min(Duration::from_millis(100)))? {
                match decode::<Event>(&line) {
                    Ok(Event::Ready(_)) if *req != Request::Hello => continue,
                    Ok(Event::Error { message }) => return Err(VmError::Protocol(message)),
                    Ok(ev) => return Ok(ev),
                    Err(e) => return Err(VmError::Protocol(e.to_string())),
                }
            }
        }
    }

    /// RSS, peak RSS and CPU ticks of the QEMU process (host-side, includes guest RAM actually touched).
    pub fn host_stats(&self) -> Option<HostProcStats> {
        host_proc_stats(self.child.id())
    }

    /// Execute one QMP command on a fresh connection.
    pub fn qmp(&self, cmd: &serde_json::Value) -> Result<serde_json::Value, VmError> {
        let mut s = UnixStream::connect(self.run.qmp_sock())?;
        s.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut rd = std::io::BufReader::new(s.try_clone()?);
        let mut line = String::new();
        use std::io::BufRead;
        rd.read_line(&mut line)?; // greeting
        s.write_all(b"{\"execute\":\"qmp_capabilities\"}\n")?;
        line.clear();
        rd.read_line(&mut line)?;
        s.write_all(format!("{cmd}\n").as_bytes())?;
        loop {
            line.clear();
            if rd.read_line(&mut line)? == 0 {
                return Err(VmError::Protocol("QMP closed".into()));
            }
            let v: serde_json::Value =
                serde_json::from_str(&line).map_err(|e| VmError::Protocol(e.to_string()))?;
            if v.get("return").is_some() || v.get("error").is_some() {
                return Ok(v);
            }
        }
    }

    /// Ask the guest to power off through PID 1; wait for QEMU to exit; kill only if that fails.
    pub fn shutdown(&mut self) -> Result<ShutdownInfo, VmError> {
        let t0 = Instant::now();
        let mut request_error = None;
        if self.poll_exit().is_none() {
            // The ack may legitimately never arrive because the guest is already going down; the error is
            // recorded (not discarded) so a forced kill below can be explained.
            if let Err(e) = self.request(&Request::Shutdown, Duration::from_secs(2)) {
                request_error = Some(e.to_string());
            }
        }
        let deadline = t0 + self.shutdown_timeout;
        while Instant::now() < deadline {
            if let Some(st) = self.poll_exit() {
                return Ok(ShutdownInfo {
                    graceful: true,
                    elapsed: t0.elapsed(),
                    exit_ok: st.success(),
                    request_error,
                    timed_out: false,
                });
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // Timeout: SIGKILL, then a *bounded* reap. Pre-R003 an unbounded wait() could hang the supervisor.
        if let Err(e) = self.child.kill()
            && self.poll_exit().is_none()
        {
            return Err(VmError::Spawn(format!(
                "shutdown timed out after {:?} and SIGKILL failed: {e}",
                self.shutdown_timeout
            )));
        }
        if self.wait_exit(Duration::from_secs(5)).is_none() {
            return Err(VmError::Spawn(format!(
                "shutdown timed out after {:?}; QEMU (pid {}) not reaped 5 s after SIGKILL",
                self.shutdown_timeout,
                self.child.id()
            )));
        }
        Ok(ShutdownInfo {
            graceful: false,
            elapsed: t0.elapsed(),
            exit_ok: false,
            request_error,
            timed_out: true,
        })
    }

    /// Terminate the VM abruptly (used by negative tests and on drop).
    pub fn kill(&mut self) {
        if self.poll_exit().is_none() {
            let _ = self.child.kill();
            self.exited = self.child.wait().ok();
        }
    }

    pub fn wait_exit(&mut self, timeout: Duration) -> Option<ExitStatus> {
        let end = Instant::now() + timeout;
        while Instant::now() < end {
            if let Some(s) = self.poll_exit() {
                return Some(s);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }
}

impl Drop for Vm {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Host-side process stats. Linux reads procfs; other hosts fall back to `ps` (RSS only, ticks = 0).
pub fn host_proc_stats(pid: u32) -> Option<HostProcStats> {
    if let Ok(st) = std::fs::read_to_string(format!("/proc/{pid}/status")) {
        let (rss, hwm) = aizo_telemetry::parse_proc_status(&st);
        let ticks = std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .ok()
            .and_then(|s| aizo_telemetry::parse_proc_stat_ticks(&s))
            .unwrap_or(0);
        return Some(HostProcStats {
            rss_kb: rss?,
            hwm_kb: hwm.unwrap_or(rss?),
            cpu_ticks: ticks,
        });
    }
    let o = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let rss: u64 = String::from_utf8_lossy(&o.stdout).trim().parse().ok()?;
    Some(HostProcStats {
        rss_kb: rss,
        hwm_kb: rss,
        cpu_ticks: 0,
    })
}

/// Clock ticks per second for converting `cpu_ticks`.
pub fn clk_tck() -> u64 {
    // SAFETY: sysconf with a valid constant has no memory-safety preconditions.
    let v = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if v > 0 { v as u64 } else { 100 }
}
