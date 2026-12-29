//! When characters blink: every few seconds, as soon as their eyes turn to something else, and when
//! a scene tells them to (Source SDK `game/server/ai_baseactor.cpp`, MaintainLookTargets and
//! AI_BLINK; the lids' way is `game/client/c_baseflex.cpp`'s).
use crate::attention::Target;
use crate::map_effects::between;
use std::collections::BTreeMap;

/// `blink_duration`: the lids are down and up again after this long.
const LASTS: f64 = 0.2;
/// The least and the most seconds from one blink to the next.
const REST: (f32, f32) = (1.5, 4.5);
/// How much sooner eyes blink that turn to something else.
const SOONER: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default)]
struct Eyes {
    /// When they shut by themselves again.
    next: f64,
    /// When they last shut.
    shut: Option<f64>,
    looks_at: Option<Target>,
}

#[derive(Clone, Debug, Default)]
pub struct Blinks {
    eyes: BTreeMap<usize, Eyes>,
    seed: u64,
}

impl Blinks {
    fn rest(&mut self) -> f64 {
        f64::from(between(&mut self.seed, REST.0, REST.1))
    }

    /// One think of a character in the player's sight, whose eyes are on `looks_at`.
    pub fn think(&mut self, actor: usize, now: f64, looks_at: Option<Target>) {
        let rest = self.rest();
        let eyes = self.eyes.entry(actor).or_default();
        if eyes.looks_at != looks_at {
            eyes.looks_at = looks_at;
            eyes.next -= SOONER;
        }
        if eyes.next < now {
            (eyes.shut, eyes.next) = (Some(now), now + rest);
        }
    }

    /// AI_BLINK: a blink now, and then none for `seconds`.
    pub fn blink(&mut self, actor: usize, now: f64, seconds: f64) {
        let rest = self.rest().max(seconds);
        let eyes = self.eyes.entry(actor).or_default();
        (eyes.shut, eyes.next) = (Some(now), now + rest);
    }

    /// No blink for `seconds`, whatever the eyes do.
    pub fn hold(&mut self, actor: usize, now: f64, seconds: f64) {
        let eyes = self.eyes.entry(actor).or_default();
        eyes.next = eyes.next.max(now + seconds);
    }

    /// How far down the lids are, 0 to 1: down at once and slowly up.
    pub fn lids(&self, actor: usize, now: f64) -> f32 {
        let Some(shut) = self.eyes.get(&actor).and_then(|eyes| eyes.shut) else {
            return 0.;
        };
        let left = ((shut + LASTS - now) / LASTS) as f32;
        if left <= 0. || left >= 1. {
            return 0.;
        }
        let way = (left * std::f32::consts::FRAC_PI_2).cos().sqrt() * 2.;
        if way > 1. {
            2. - way
        } else {
            way
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_blink_every_few_seconds_and_sooner_when_they_turn_away() {
        let mut blinks = Blinks::default();
        blinks.think(1, 0.1, None);
        let first = blinks.eyes[&1];
        assert_eq!(first.shut, Some(0.1), "at the first think");
        let rest = first.next - 0.1;
        assert!((1.5..=4.5).contains(&rest), "{rest}");
        blinks.think(1, 0.2, Some(Target::Player));
        assert!((first.next - blinks.eyes[&1].next - 0.5).abs() < 1e-9);
        blinks.think(1, 0.3, Some(Target::Player));
        assert_eq!(blinks.eyes[&1].shut, Some(0.1), "not yet");
        blinks.think(1, 5., Some(Target::Player));
        assert_eq!(blinks.eyes[&1].shut, Some(5.));
    }

    #[test]
    fn the_lids_go_down_at_once_and_slowly_up() {
        let mut blinks = Blinks::default();
        assert_eq!(blinks.lids(1, 0.), 0.);
        blinks.blink(1, 10., 0.);
        let at = |seconds: f64| blinks.lids(1, 10. + seconds);
        assert!(at(0.) < 0.01);
        assert!(at(0.033) > 0.97, "{}", at(0.033));
        assert!((at(0.1) - 0.32).abs() < 0.01, "{}", at(0.1));
        assert!(at(0.1) > at(0.15) && at(0.15) > at(0.19));
        assert_eq!(at(0.21), 0.);
        assert_eq!(blinks.lids(2, 10.03), 0., "somebody else");
    }

    #[test]
    fn a_scene_keeps_the_eyes_open_after_its_blink() {
        let mut blinks = Blinks::default();
        blinks.blink(1, 1., 20.);
        blinks.think(1, 20., None);
        assert_eq!(blinks.eyes[&1].shut, Some(1.));
        blinks.hold(1, 20., 5.);
        blinks.think(1, 24.9, None);
        assert_eq!(blinks.eyes[&1].shut, Some(1.));
        blinks.think(1, 25.1, None);
        assert_eq!(blinks.eyes[&1].shut, Some(25.1));
    }
}
