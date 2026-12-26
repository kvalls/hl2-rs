//! What somebody does when a thing is in his way: a step to the side, and when that does not
//! help, over it, jumping with his legs drawn up.

use glam::Vec2;

/// Pressing keys for this long (s) without getting on means something is in the way.
const STUCK_AFTER: f64 = 0.6;
/// How long a step to the side and one try to climb over last (s).
const SIDESTEP: f64 = 0.5;
const CLIMB: f64 = 1.5;
/// The jump key is down for so long (s) at the start of a climb; the legs follow a moment later.
const JUMP: f64 = 0.15;
const LEGS: f64 = 0.08;
/// Held up again within this distance, he tries the next thing.
const SAME_PLACE: f32 = 64.;

/// What he tries at the moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Try {
    /// To the right (1) or to the left (-1).
    Side(i8),
    /// Straight on, with the jump key and the crouch key as they are now.
    Over { jump: bool, crouch: bool },
}

#[derive(Debug, Default)]
pub struct Past {
    pressed_since: f64,
    /// When the current try began, and whether he climbs.
    began: Option<(f64, bool)>,
    left: bool,
    place: Vec2,
    tries: u32,
}

impl Past {
    /// He stands because he wants to.
    pub fn rests(&mut self, time: f64) {
        self.pressed_since = time;
        self.began = None;
    }

    /// He walks at `speed` with keys pressed. What he tries now, and whether something holds
    /// him up since this moment.
    pub fn tick(&mut self, time: f64, feet: Vec2, speed: f32) -> (Option<Try>, bool) {
        if speed > 25. {
            self.pressed_since = time;
        }
        let held_up = self.began.is_none() && time - self.pressed_since > STUCK_AFTER;
        if held_up {
            let again = self.tries > 0 && self.place.distance(feet) < SAME_PLACE;
            self.tries = if again { self.tries + 1 } else { 1 };
            self.place = if again { self.place } else { feet };
            let climbs = self.tries.is_multiple_of(2);
            self.left ^= !climbs;
            self.began = Some((time, climbs));
        }
        let Some((began, climbs)) = self.began else {
            return (None, false);
        };
        let since = time - began;
        if since >= if climbs { CLIMB } else { SIDESTEP } {
            self.rests(time);
            return (None, false);
        }
        let side = if self.left { 1 } else { -1 };
        let act = if climbs {
            Try::Over {
                jump: since < JUMP,
                crouch: since >= LEGS,
            }
        } else {
            Try::Side(side)
        };
        (Some(act), held_up)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_steps_aside_then_climbs_and_starts_over_elsewhere() {
        let mut past = Past::default();
        let mut seen: Vec<Try> = Vec::new();
        let mut held_up = 0;
        for tick in 0..400 {
            let (act, now) = past.tick(f64::from(tick) * 0.015, Vec2::ZERO, 0.);
            held_up += u32::from(now);
            seen.extend(act.filter(|act| seen.last() != Some(act)));
        }
        let over = |jump, crouch| Try::Over { jump, crouch };
        let climb = [over(true, false), over(true, true), over(false, true)];
        let first = [&[Try::Side(1)][..], &climb, &[Try::Side(-1)], &climb].concat();
        assert_eq!(seen[..first.len()], first);
        assert!((4..=5).contains(&held_up), "{held_up}");
        // Somewhere else he begins with a step to the side again.
        let mut far = Past::default();
        far.tick(0.7, Vec2::ZERO, 0.);
        far.tick(1.3, Vec2::ZERO, 0.);
        let (act, _) = far.tick(2., Vec2::new(100., 0.), 0.);
        assert_eq!(act, Some(Try::Side(-1)));
    }

    #[test]
    fn whoever_gets_on_or_rests_tries_nothing() {
        let mut past = Past::default();
        assert_eq!(past.tick(5., Vec2::ZERO, 100.), (None, false));
        assert_eq!(past.tick(5.5, Vec2::ZERO, 0.), (None, false));
        past.rests(5.6);
        assert_eq!(past.tick(6.1, Vec2::ZERO, 0.), (None, false));
    }
}
