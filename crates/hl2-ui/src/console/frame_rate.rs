//! The engine's frame-rate cvars: `fps_max` (the frame rate limiter) and `engine_no_focus_sleep`
//! (how long each frame waits while the game window is not focused). The host paces frames
//! from [`FrameRate::cap`] and [`FrameRate::unfocused_wait`].
use std::time::Duration;

/// Retail `fps_max` default.
pub const FPS_MAX_DEFAULT: f32 = 300.;
/// Without `sv_cheats`, a non-zero `fps_max` below this is raised to it.
pub const FPS_MAX_FLOOR: f32 = 30.;
/// The limiter never paces faster than this many frames a second.
pub const FPS_MAX_CEILING: f32 = 1000.;
/// Retail `engine_no_focus_sleep` default (the installed `hl2/cfg/config.cfg` holds the same).
pub const NO_FOCUS_SLEEP_DEFAULT_MS: f32 = 50.;

/// The values the console sets. Neither is saved: `fps_max` has no archive flag; retail archives
/// `engine_no_focus_sleep` in `cfg/config.cfg`, which HL2-RS does not write.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameRate {
    pub fps_max: f32,
    pub no_focus_sleep_ms: f32,
}

impl Default for FrameRate {
    fn default() -> Self {
        Self {
            fps_max: FPS_MAX_DEFAULT,
            no_focus_sleep_ms: NO_FOCUS_SLEEP_DEFAULT_MS,
        }
    }
}

impl FrameRate {
    /// The frame-rate cap `fps_max` asks for: `None` at 0 (unlimited), raised to 30 without
    /// cheats, at most 1000.
    pub fn cap(self, cheats: bool) -> Option<f32> {
        if self.fps_max.is_nan() || self.fps_max <= 0. {
            return None;
        }
        let floor = if cheats { 0. } else { FPS_MAX_FLOOR };
        Some(self.fps_max.max(floor).min(FPS_MAX_CEILING))
    }

    /// How long each frame waits while the window is unfocused (`None` at 0).
    pub fn unfocused_wait(self) -> Option<Duration> {
        (self.no_focus_sleep_ms > 0.)
            .then(|| Duration::from_micros((self.no_focus_sleep_ms.min(1000.) * 1000.) as u64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_max_follows_retail_limits() {
        let rate = |fps_max| FrameRate {
            fps_max,
            ..FrameRate::default()
        };
        assert_eq!(FrameRate::default().cap(false), Some(300.));
        assert_eq!(rate(0.).cap(false), None);
        assert_eq!(rate(60.).cap(false), Some(60.));
        // Below 30 needs sv_cheats; negative counts as off.
        assert_eq!(rate(10.).cap(false), Some(30.));
        assert_eq!(rate(10.).cap(true), Some(10.));
        assert_eq!(rate(-5.).cap(false), None);
        assert_eq!(rate(5000.).cap(true), Some(1000.));
    }

    #[test]
    fn unfocused_wait_is_off_at_zero() {
        assert_eq!(
            FrameRate::default().unfocused_wait(),
            Some(Duration::from_millis(50))
        );
        let off = FrameRate {
            no_focus_sleep_ms: 0.,
            ..FrameRate::default()
        };
        assert_eq!(off.unfocused_wait(), None);
    }
}
