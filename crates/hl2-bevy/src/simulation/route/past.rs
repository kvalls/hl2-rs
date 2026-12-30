//! What somebody does when a thing is in his way: a step to the side, and when that does not
//! help, over it, jumping with his legs drawn up.

use glam::Vec2;

/// Pressing keys for this long (s) without getting on means something is in the way.
const STUCK_AFTER: f64 = 0.6;
/// So does walking for this long (s) within one spot (units): he sways in front of it.
const SWAYS_AFTER: f64 = 2.5;
const SPOT: f32 = 40.;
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
    /// Since when he walks, and where he was then or when he last left a spot.
    spot: Option<(f64, Vec2)>,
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
        self.spot = None;
        self.began = None;
    }

    /// He walks at `speed` with keys pressed. What he tries now, and whether something holds
    /// him up since this moment.
    pub fn tick(&mut self, time: f64, feet: Vec2, speed: f32) -> (Option<Try>, bool) {
        if speed > 25. {
            self.pressed_since = time;
        }
        let same = |(_, place): &(f64, Vec2)| place.distance(feet) <= SPOT;
        let spot = self.spot.filter(same).unwrap_or((time, feet));
        self.spot = Some(spot);
        let stands = time - self.pressed_since > STUCK_AFTER;
        let held_up = self.began.is_none() && (stands || time - spot.0 > SWAYS_AFTER);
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
    fn whoever_sways_in_front_of_a_thing_is_held_up_and_a_slow_walker_is_not() {
        let when = |walk: &dyn Fn(f64) -> Vec2| {
            let mut past = Past::default();
            (0..600)
                .map(|tick| f64::from(tick) * 0.015)
                .find(|time| past.tick(*time, walk(*time), 60.).1)
        };
        let sways = when(&|time| Vec2::new(0., 15. * (time * 4.).sin() as f32));
        assert!(
            sways.is_some_and(|time| (2.5..2.6).contains(&time)),
            "{sways:?}"
        );
        assert_eq!(when(&|time| Vec2::X * 30. * time as f32), None);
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
