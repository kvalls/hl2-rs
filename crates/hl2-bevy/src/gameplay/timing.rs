//! Stage timing helpers for the gameplay tick and the effects.

pub(super) fn timed<R>(
    performance: Option<&crate::performance::Performance>,
    name: &'static str,
    f: impl FnOnce() -> R,
) -> R {
    let started = performance.map(|_| std::time::Instant::now());
    let result = f();
    if let (Some(p), Some(t)) = (performance, started) {
        p.record_ms(name, t.elapsed().as_secs_f64() * 1000.);
    }
    result
}

/// Names the parts of a long stage, so a slow tick or frame shows which part was slow.
/// Without a profile it reads no clock.
pub(crate) struct Laps<'a> {
    performance: Option<&'a crate::performance::Performance>,
    since: Option<std::time::Instant>,
}

impl<'a> Laps<'a> {
    pub(crate) fn new(performance: Option<&'a crate::performance::Performance>) -> Self {
        Self {
            performance,
            since: performance.map(|_| std::time::Instant::now()),
        }
    }

    /// Records the time since the last mark as `name`.
    pub(crate) fn mark(&mut self, name: &'static str) {
        if let Some(performance) = self.performance {
            let now = std::time::Instant::now();
            if let Some(since) = self.since.replace(now) {
                performance.record_ms(name, (now - since).as_secs_f64() * 1000.);
            }
        }
    }

    /// Leaves out what ran since the last mark: a stage that is timed by itself.
    pub(super) fn skip(&mut self) {
        self.since = self.performance.map(|_| std::time::Instant::now());
    }
}
