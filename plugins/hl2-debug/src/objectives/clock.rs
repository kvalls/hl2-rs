//! The two clocks over virtual time: the session budget (never pauses once started) and
//! objective time (only while running). Both read the adapter's monotonic virtual `now`
//! (scene seconds), so a 5 s hold is 5 s of game time under frame drops, `--timescale`
//! and across pauses or map loads, without jumping.
use std::time::Duration;

/// Objective time: virtual time accumulated only while running. A pause folds the
/// running span into `accumulated`; a resume starts a new span.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActiveClock {
    accumulated: Duration,
    running_since: Option<Duration>,
}
impl ActiveClock {
    pub fn running(&self) -> bool {
        self.running_since.is_some()
    }
    pub fn resume(&mut self, now: Duration) {
        self.running_since.get_or_insert(now);
    }
    pub fn pause(&mut self, now: Duration) {
        if let Some(since) = self.running_since.take() {
            self.accumulated += now.saturating_sub(since);
        }
    }
    pub fn elapsed(&self, now: Duration) -> Duration {
        self.accumulated
            + self
                .running_since
                .map_or(Duration::ZERO, |since| now.saturating_sub(since))
    }
}

/// The session budget: virtual time from the start, frozen when the session finishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionClock {
    started: Duration,
    finished: Option<Duration>,
}
impl SessionClock {
    pub fn start(now: Duration) -> Self {
        Self {
            started: now,
            finished: None,
        }
    }
    pub fn finish(&mut self, now: Duration) {
        self.finished.get_or_insert(now);
    }
    pub fn elapsed(&self, now: Duration) -> Duration {
        self.finished.unwrap_or(now).saturating_sub(self.started)
    }
}
