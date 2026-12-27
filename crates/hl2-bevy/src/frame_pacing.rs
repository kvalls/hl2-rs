//! Frame pacing for a capped frame rate (`fps_max`, `--max-fps`) and for an unfocused window
//! (`engine_no_focus_sleep`).
//!
//! The wait happens in the window event loop, not in a system: the winit runner sleeps until
//! the next frame is due (handling input as it arrives) and then runs one update. Its deadlines
//! advance by whole periods, so a late frame never shortens the next ones. While V-sync is on, a
//! cap that divides the display refresh rate waits whole refresh intervals (60 on a 120 Hz
//! panel is two), so each frame stays on screen for the same number of refreshes; a cap at or
//! above the refresh rate leaves pacing to V-sync. Each capped frame's clock reads its deadline,
//! so simulation ticks and the tick blend advance in equal steps, and it hands its world to the
//! renderer a fixed time after waking (`hold`), so a frame with one more tick is not drawn later.
use std::time::Duration;

mod hold;

use bevy::{
    platform::time::Instant,
    prelude::{
        App, First, Has, IRect, IVec2, IntoScheduleConfigs, Last, Plugin, Query, Res, ResMut,
        Resource, Window, With,
    },
    time::{TimeSystems, TimeUpdateStrategy},
    window::{Monitor, PrimaryMonitor, PrimaryWindow, WindowPosition},
    winit::{UpdateMode, WinitSettings},
};

/// A cap within this fraction of a whole number of refresh intervals waits exactly that many.
const REFRESH_SNAP: f64 = 0.05;

/// The pacing in force: how long a focused and an unfocused frame each take at least.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
struct Pacing {
    focused: Option<Duration>,
    unfocused: Option<Duration>,
    /// The period the current frame runs at, and its deadline (the clock it reads).
    period: Option<Duration>,
    deadline: Option<Instant>,
}

/// The shortest frame for a cap of `fps` frames a second, or `None` when V-sync alone paces
/// it (or nothing caps it).
fn frame_period(fps: Option<f64>, vsync: bool, refresh_hz: Option<f64>) -> Option<Duration> {
    let fps = fps.filter(|fps| *fps > 0.)?;
    if vsync && let Some(refresh) = refresh_hz.filter(|hz| *hz > 0.) {
        let intervals = refresh / fps;
        if intervals <= 1. + REFRESH_SNAP {
            return None;
        }
        if (intervals - intervals.round()).abs() < REFRESH_SNAP {
            return Some(Duration::from_secs_f64(intervals.round() / refresh));
        }
    }
    Some(Duration::from_secs_f64(1. / fps))
}

fn update_mode(wait: Option<Duration>) -> UpdateMode {
    match wait {
        // Only the deadline wakes the loop: input still arrives, buffered for the next update.
        Some(wait) => UpdateMode::Reactive {
            wait,
            react_to_device_events: false,
            react_to_user_events: false,
            react_to_window_events: false,
        },
        None => UpdateMode::Continuous,
    }
}

/// The deadline of the frame after one due at `previous`: a whole period later, or now when
/// the loop fell behind or woke early by more than half a period (a hitch, or a new cap).
fn next_deadline(previous: Option<Instant>, period: Duration, now: Instant) -> Instant {
    match previous {
        Some(previous) => {
            let due = previous + period;
            let drift = if now > due { now - due } else { due - now };
            if drift * 2 > period { now } else { due }
        }
        None => now,
    }
}

/// The refresh rate of the monitor the window is on (the primary one if its place is unknown).
fn refresh_hz(window: &Window, monitors: &Query<(&Monitor, Has<PrimaryMonitor>)>) -> Option<f64> {
    let at = match window.position {
        WindowPosition::At(at) => Some(at),
        _ => None,
    };
    let on = |monitor: &Monitor| {
        at.is_some_and(|at| {
            let size = IVec2::new(
                monitor.physical_width as i32,
                monitor.physical_height as i32,
            );
            let rect =
                IRect::from_corners(monitor.physical_position, monitor.physical_position + size);
            rect.contains(at)
        })
    };
    let monitor = monitors
        .iter()
        .find(|(monitor, _)| on(monitor))
        .or_else(|| monitors.iter().find(|(_, primary)| *primary))?
        .0;
    Some(f64::from(monitor.refresh_rate_millihertz?) / 1000.)
}

/// Recomputes the pacing from the cvars, the launch options, V-sync and the display, and hands a
/// changed one to the winit runner.
fn plan(
    options: Res<crate::Options>,
    ui: Option<Res<crate::ui_host::Console>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    monitors: Query<(&Monitor, Has<PrimaryMonitor>)>,
    mut pacing: ResMut<Pacing>,
    mut winit: ResMut<WinitSettings>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let console = ui.as_deref().map(|ui| &ui.source);
    let vsync = console.is_none_or(|c| c.config.video.advanced.vsync) && !options.uncapped;
    // `--max-fps` overrides `fps_max`; `--uncapped` drops `fps_max` (profiling throughput).
    let fps = match (options.max_fps, console) {
        (Some(fps), _) => Some(f64::from(fps)),
        (None, Some(c)) if !options.uncapped => c.frame_rate.cap(c.cheats).map(f64::from),
        _ => None,
    };
    let focused = frame_period(fps, vsync, refresh_hz(window, &monitors));
    // Unattended `--no-focus` runs keep their pace without focus.
    let sleep = console
        .filter(|_| !options.no_focus)
        .and_then(|c| c.frame_rate.unfocused_wait());
    let unfocused = match (focused, sleep) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    if (pacing.focused, pacing.unfocused) != (focused, unfocused) {
        pacing.focused = focused;
        pacing.unfocused = unfocused;
        winit.focused_mode = update_mode(focused);
        winit.unfocused_mode = update_mode(unfocused);
    }
    let period = if window.focused { focused } else { unfocused };
    if pacing.period != period {
        pacing.period = period;
        pacing.deadline = None;
    }
}

/// Gives a capped frame its deadline as its clock, before Bevy's time update reads it.
fn steady_clock(mut pacing: ResMut<Pacing>, mut strategy: ResMut<TimeUpdateStrategy>) {
    let Some(period) = pacing.period else {
        if !matches!(*strategy, TimeUpdateStrategy::Automatic) {
            *strategy = TimeUpdateStrategy::Automatic;
        }
        return;
    };
    let deadline = next_deadline(pacing.deadline, period, Instant::now());
    pacing.deadline = Some(deadline);
    *strategy = TimeUpdateStrategy::ManualInstant(deadline);
}

/// Paces windowed runs; headless runs have no window event loop (see `launch::limit_frame_rate`).
pub(crate) struct FramePacingPlugin;
impl Plugin for FramePacingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pacing>()
            // Bevy's default slows an unfocused window to 60 Hz; here `engine_no_focus_sleep` does.
            .insert_resource(WinitSettings {
                focused_mode: UpdateMode::Continuous,
                unfocused_mode: UpdateMode::Continuous,
            })
            .init_resource::<TimeUpdateStrategy>()
            .init_resource::<hold::Hold>()
            .add_systems(First, (hold::wake, steady_clock).before(TimeSystems))
            // The hand-off waits last of all, after this frame's pacing is planned.
            .add_systems(Last, (plan, hold::hand_off).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(period: Option<Duration>) -> Option<f64> {
        period.map(|p| (p.as_secs_f64() * 1e5).round() / 100.)
    }

    #[test]
    fn caps_that_divide_the_refresh_rate_wait_whole_refreshes() {
        // 60 and 30 on a 120 Hz panel: two and four refreshes.
        assert_eq!(ms(frame_period(Some(60.), true, Some(120.))), Some(16.67));
        assert_eq!(ms(frame_period(Some(30.), true, Some(120.))), Some(33.33));
        // A 119.88 Hz panel paces 60 at two of its own refreshes, not at 1/60 s.
        assert_eq!(
            frame_period(Some(60.), true, Some(119.88)),
            Some(Duration::from_secs_f64(2. / 119.88))
        );
        // At or above the refresh rate V-sync paces alone; the retail default 300 included.
        assert_eq!(frame_period(Some(120.), true, Some(120.)), None);
        assert_eq!(frame_period(Some(300.), true, Some(120.)), None);
        // A cap between whole refreshes, without V-sync, or on an unknown display: its period.
        assert_eq!(ms(frame_period(Some(50.), true, Some(120.))), Some(20.));
        assert_eq!(ms(frame_period(Some(60.), false, Some(120.))), Some(16.67));
        assert_eq!(ms(frame_period(Some(300.), false, Some(120.))), Some(3.33));
        assert_eq!(ms(frame_period(Some(60.), true, None)), Some(16.67));
        assert_eq!(frame_period(None, false, Some(120.)), None);
    }

    #[test]
    fn deadlines_advance_by_whole_periods_and_resync_after_a_hitch() {
        let period = Duration::from_millis(16);
        let start = Instant::now();
        assert_eq!(next_deadline(None, period, start), start);
        // Woken a little late: the next deadline still follows the schedule, so lateness never
        // accumulates.
        let late = start + period + Duration::from_millis(1);
        assert_eq!(next_deadline(Some(start), period, late), start + period);
        // A frame that took far longer than a period starts a new schedule instead of bursting.
        let hitch = start + period * 4;
        assert_eq!(next_deadline(Some(start), period, hitch), hitch);
    }

    #[test]
    fn a_capped_frame_waits_only_for_its_deadline() {
        let wait = Duration::from_millis(33);
        assert_eq!(
            update_mode(Some(wait)),
            UpdateMode::Reactive {
                wait,
                react_to_device_events: false,
                react_to_user_events: false,
                react_to_window_events: false,
            }
        );
        assert_eq!(update_mode(None), UpdateMode::Continuous);
    }
}
