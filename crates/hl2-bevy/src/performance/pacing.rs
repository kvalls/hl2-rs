//! Pace of the frame loop in background runs, which have no window event loop to wait in.
use std::time::Duration;

/// How long one frame of a background run lasts at least: its share of a second at `--max-fps`,
/// nothing when profiling, a 60th of a second otherwise.
pub(crate) fn background_interval(profile: bool, max_fps: Option<u32>) -> Duration {
    match max_fps {
        Some(fps) => Duration::from_secs_f64(1. / f64::from(fps)),
        None if profile => Duration::ZERO,
        None => Duration::from_secs_f64(1. / 60.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_profiling_removes_the_background_interval() {
        assert_eq!(background_interval(true, None), Duration::ZERO);
        let sixtieth = Duration::from_secs_f64(1. / 60.);
        assert_eq!(background_interval(false, None), sixtieth);
    }

    /// A cap above 60 makes the loop faster, one below slower, with and without profiling.
    #[test]
    fn a_frame_cap_sets_the_background_interval() {
        for profile in [false, true] {
            for (fps, seconds) in [(240, 1. / 240.), (30, 1. / 30.)] {
                let interval = background_interval(profile, Some(fps));
                assert_eq!(interval, Duration::from_secs_f64(seconds));
            }
        }
    }
}
