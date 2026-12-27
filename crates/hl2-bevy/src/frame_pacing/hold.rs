//! The submission hold: a capped frame hands its world to the renderer a fixed time after it
//! woke, not as soon as its own work is done. A frame that runs one more 15 ms tick than the
//! last takes longer; without the hold its picture would reach the screen that much later,
//! cross a refresh, and stay up one refresh too long or too short. With it, when a frame is
//! drawn varies only with render and GPU time.
use std::{collections::VecDeque, time::Duration};

use bevy::{
    log::debug,
    platform::time::Instant,
    prelude::{Res, ResMut, Resource},
};

/// How many recent frames' work the hold covers (about two seconds at 60 frames a second).
const WINDOW: usize = 120;
/// The hold covers all but this many of the slowest recent frames: a lone hitch (a loading
/// stall, a burst of spawns) runs over instead of holding every frame for two seconds.
const OUTLIERS: usize = 3;
/// Frames seen before the hold starts.
const WARMUP: usize = 30;
/// Slack over the covered frames.
const MARGIN: Duration = Duration::from_millis(1);
/// The hold always leaves this much of the period for the render and present.
const RESERVE: Duration = Duration::from_millis(2);
/// How often the pacing statistics are logged (debug level).
const LOG_EVERY: Duration = Duration::from_secs(5);

#[derive(Resource, Default)]
pub(super) struct Hold {
    woke: Option<Instant>,
    /// Wake-to-hand-off times of the recent frames.
    recent: VecDeque<Duration>,
    /// Reused to rank `recent`.
    ranked: Vec<Duration>,
    /// Since the last log: frames, frames over their hold, the time spent holding.
    frames: u32,
    over: u32,
    held: Duration,
    logged: Option<Instant>,
}

impl Hold {
    /// Where a frame of `period` hands off after waking, given the recent frames' work: just
    /// after the slowest of them but the [`OUTLIERS`], within the period; `None` before
    /// [`WARMUP`] frames or when even that leaves no room.
    fn offset(&mut self, period: Duration) -> Option<Duration> {
        if self.recent.len() < WARMUP {
            return None;
        }
        self.ranked.clear();
        self.ranked.extend(self.recent.iter().copied());
        let at = self.ranked.len() - 1 - OUTLIERS;
        let slowest = *self.ranked.select_nth_unstable(at).1;
        let offset = slowest + MARGIN;
        (offset + RESERVE <= period).then_some(offset)
    }

    fn remember(&mut self, work: Duration) {
        if self.recent.len() == WINDOW {
            self.recent.pop_front();
        }
        self.recent.push_back(work);
    }
}

/// Notes when the frame woke (`First`, before anything else runs).
pub(super) fn wake(mut hold: ResMut<Hold>) {
    hold.woke = Some(Instant::now());
}

/// Waits, at the end of a capped frame, until its hand-off time.
pub(super) fn hand_off(mut hold: ResMut<Hold>, pacing: Res<super::Pacing>) {
    let (Some(period), Some(woke)) = (pacing.period, hold.woke) else {
        hold.recent.clear();
        return;
    };
    let now = Instant::now();
    let work = now - woke;
    let offset = hold.offset(period);
    hold.remember(work);
    hold.frames += 1;
    match offset {
        Some(offset) if work < offset => {
            let wait = offset - work;
            std::thread::sleep(wait);
            hold.held += wait;
        }
        _ => hold.over += 1,
    }
    if hold.logged.is_none_or(|at| now - at >= LOG_EVERY) {
        if hold.logged.is_some() {
            debug!(
                "frame pacing: period {:.2} ms, hand-off {:.2} ms, {} of {} frames over it, \
                 mean hold {:.2} ms, slowest work {:.2} ms",
                period.as_secs_f64() * 1e3,
                offset.map_or(0., |o| o.as_secs_f64() * 1e3),
                hold.over,
                hold.frames,
                hold.held.as_secs_f64() * 1e3 / f64::from(hold.frames.max(1)),
                hold.recent
                    .iter()
                    .max()
                    .map_or(0., |w| w.as_secs_f64() * 1e3),
            );
        }
        (hold.frames, hold.over, hold.held, hold.logged) = (0, 0, Duration::ZERO, Some(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn seen(works: impl IntoIterator<Item = u64>) -> Hold {
        let mut hold = Hold::default();
        for work in works {
            hold.remember(ms(work));
        }
        hold
    }

    #[test]
    fn frames_hand_off_after_the_slow_ones_but_a_few_hitches() {
        // Not enough frames seen yet: no hold.
        assert_eq!(seen([5; WARMUP - 1]).offset(ms(16)), None);
        // One frame in nine runs a second tick (9 ms against 5): the hold covers it.
        let ticks = (0..WINDOW as u64).map(|i| if i % 9 == 0 { 9 } else { 5 });
        assert_eq!(seen(ticks).offset(ms(16)), Some(ms(10)));
        // Three hitches are left to run over; the fourth slowest frame sets the hold.
        let mut hold = seen([5; WINDOW]);
        for work in [30, 40, 50] {
            hold.remember(ms(work));
        }
        assert_eq!(hold.offset(ms(16)), Some(ms(6)));
    }

    #[test]
    fn no_hold_when_the_work_leaves_no_room_in_the_period() {
        let hold = &mut seen([14; WARMUP]);
        assert_eq!(hold.offset(ms(16)), None);
        assert_eq!(hold.offset(ms(33)), Some(ms(15)));
    }
}
