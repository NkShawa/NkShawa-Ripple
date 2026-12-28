//! Retry only idempotent background reads. A crashed service never replays
//! login, logout, playlist edits or ratings submitted by the user.
use super::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Retry {
    failures: usize,
    due: Option<Instant>,
}

impl Retry {
    pub(super) fn failed(&mut self, now: Instant) {
        if self.due.is_none() {
            if let Some(&s) = [2, 8, 30, 120].get(self.failures) {
                self.due = Some(now + Duration::from_secs(s));
                self.failures += 1;
            }
        }
    }
    fn take_due(&mut self, now: Instant) -> bool {
        if self.due.is_some_and(|when| now >= when) {
            self.due = None;
            return true;
        }
        false
    }
    pub(super) fn reset(&mut self) { *self = Self::default(); }
}

#[derive(Default)]
pub(super) struct Recovery {
    pub(super) worker: Retry,
    pub(super) library: Retry,
    pub(super) started: Option<Instant>,
}

impl Player {
    pub(super) fn recover_background(&mut self, w: &App) {
        let now = Instant::now();
        // Do not reset the crash budget on a short-lived "ready" message.
        if self.recovery.started.is_some_and(|t| now.duration_since(t) >= Duration::from_secs(90)) {
            self.recovery.worker.reset();
            self.recovery.started = None;
        }
        if self.net.is_none() && self.recovery.worker.take_due(now) {
            self.hot_reload_workers(w, false);
            if self.net.is_none() { self.recovery.worker.failed(now); }
        }
        if w.get_logged_in() && !w.get_reconnect() && w.get_account_ready()
            && self.net.is_some() && !self.library_pending && self.recovery.library.take_due(now)
        {
            self.library_pending = true;
            self.send(w, json!({"op":"library","seq":2,"revision":self.account_rev,"refresh":true}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_failures_do_not_postpone_retry_or_loop_forever() {
        let mut r = Retry::default();
        let mut t = Instant::now();
        for delay in [2,8,30,120] {
            r.failed(t);
            t += Duration::from_secs(delay);
            r.failed(t - Duration::from_secs(1));
            assert!(!r.take_due(t - Duration::from_millis(1)));
            assert!(r.take_due(t));
            assert!(!r.take_due(t));
        }
        r.failed(t);
        assert!(!r.take_due(t + Duration::from_secs(600)));
        r.reset();
        r.failed(t);
        assert!(r.take_due(t + Duration::from_secs(2)));
        r.failed(t);
        r.reset();
        assert!(!r.take_due(t + Duration::from_secs(600)));
    }
}
