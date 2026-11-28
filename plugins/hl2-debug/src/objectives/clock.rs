//! The two clocks: the capture budget (wall time, never pauses) and objective time (live frames).
use std::time::{Duration, Instant};

/// Objective time: real monotonic time accumulated only while running. A pause folds the
/// running span into `accumulated`; a resume starts a new span. Real time, not scene time, so
/// a 5 s hold is 5 s under frame drops, without jumping across pauses or map loads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActiveClock {
    accumulated: Duration,
    running_since: Option<Instant>,
}
impl ActiveClock {
    pub fn running(&self) -> bool {
        self.running_since.is_some()
    }
    pub fn resume(&mut self, now: Instant) {
        self.running_since.get_or_insert(now);
    }
    pub fn pause(&mut self, now: Instant) {
        if let Some(since) = self.running_since.take() {
            self.accumulated += now.saturating_duration_since(since);
        }
    }
    pub fn elapsed(&self, now: Instant) -> Duration {
        self.accumulated
            + self
                .running_since
                .map_or(Duration::ZERO, |since| now.saturating_duration_since(since))
    }
}

/// The capture budget: wall time from the start, frozen when the session finishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionClock {
    started: Instant,
    finished: Option<Instant>,
}
impl SessionClock {
    pub fn start(now: Instant) -> Self {
        Self {
            started: now,
            finished: None,
        }
    }
    pub fn finish(&mut self, now: Instant) {
        self.finished.get_or_insert(now);
    }
    pub fn elapsed(&self, now: Instant) -> Duration {
        self.finished
            .unwrap_or(now)
            .saturating_duration_since(self.started)
    }
}
