//! Service restart policy, kept pure so it is unit-testable without a PID 1 environment.
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    RestartAfter(Duration),
    /// Too many failures inside the window: stop restarting and mark the service failed.
    GiveUp,
}

pub struct RestartPolicy {
    max_in_window: usize,
    window: Duration,
    history: Vec<Instant>,
}

impl RestartPolicy {
    pub fn new(max_in_window: usize, window: Duration) -> Self {
        Self {
            max_in_window,
            window,
            history: Vec::new(),
        }
    }
    /// Record an unexpected exit at `now`; exponential backoff 50ms, 100ms, 200ms ... capped at 2s.
    pub fn on_exit(&mut self, now: Instant) -> Decision {
        self.history
            .retain(|t| now.duration_since(*t) < self.window);
        self.history.push(now);
        if self.history.len() > self.max_in_window {
            return Decision::GiveUp;
        }
        let n = (self.history.len() - 1) as u32;
        Decision::RestartAfter(Duration::from_millis((50u64 << n.min(6)).min(2000)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backoff_then_give_up() {
        let mut p = RestartPolicy::new(3, Duration::from_secs(30));
        let t = Instant::now();
        assert_eq!(
            p.on_exit(t),
            Decision::RestartAfter(Duration::from_millis(50))
        );
        assert_eq!(
            p.on_exit(t),
            Decision::RestartAfter(Duration::from_millis(100))
        );
        assert_eq!(
            p.on_exit(t),
            Decision::RestartAfter(Duration::from_millis(200))
        );
        assert_eq!(p.on_exit(t), Decision::GiveUp);
    }
    #[test]
    fn window_expiry_resets() {
        let mut p = RestartPolicy::new(1, Duration::from_secs(10));
        let t = Instant::now();
        assert!(matches!(p.on_exit(t), Decision::RestartAfter(_)));
        assert_eq!(p.on_exit(t), Decision::GiveUp);
        assert!(matches!(
            p.on_exit(t + Duration::from_secs(11)),
            Decision::RestartAfter(_)
        ));
    }
}
