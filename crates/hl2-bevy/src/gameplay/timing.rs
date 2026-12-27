//! Stage timing helper for the gameplay tick (moved out of `gameplay.rs` when it grew
//! past the architecture file limit).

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
