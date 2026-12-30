//! What the walker does by himself, whatever his route says: whoever could shoot him and stands
//! in sight is dealt with before he walks on. He takes a gun in hand, shoots, goes back the way
//! he came into cover when the magazine is empty or he is badly hurt, and then goes on.

use glam::{Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Whoever is further away is left alone: a pistol only wastes its rounds there.
pub const FAR: f32 = 800.;
/// The same with a mounted gun.
pub const MOUNTED_FAR: f32 = 2048.;
/// How long (s) he waits for somebody to come back into sight.
const MEMORY: f64 = 1.;
/// Seconds at one foe that change nothing: he walks on while he shoots, and after more of them he
/// leaves it alone for as long.
const IN_PASSING: f64 = 4.;
const ENOUGH: f64 = 10.;
/// With less health he goes into cover, once for every foe.
const WEAK: f32 = 35.;
/// How long (s) he waits there for it to come.
const AMBUSH: f64 = 4.;
/// How far back on his own way cover may be, and how far with an empty magazine.
const BACK: f32 = 400.;
const NEAR_COVER: f32 = 130.;
/// As near a crowbar has to be.
const CLUB: f32 = 64.;
/// Without a round left he goes only for whom he can walk up to: so near, hardly above or below
/// him, and with a floor all the way there as far as he sees. From everybody else he walks on.
const CHARGE: f32 = 250.;
const FLOOR_AHEAD: f32 = 32.;
pub const CHARGE_UP: f32 = 100.;
/// How far apart the places are that he remembers of his way, and how many.
const TRAIL_STEP: f32 = 24.;
const TRAIL: usize = 60;

/// Somebody who could shoot him, in sight: who, and where to aim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    pub id: usize,
    pub at: Vec3,
}

/// What the player has to fight with.
#[derive(Clone, Debug, Default)]
pub struct Arms {
    pub weapon: String,
    /// Rounds in the gun; `None`: a club, or bare hands without a `weapon`.
    pub rounds: Option<i32>,
    /// The gun with rounds left that he takes for a fight, if he has one.
    pub gun: Option<String>,
    pub health: f32,
}

impl Arms {
    /// At a mounted gun: it never runs dry, and he stays there.
    pub fn mounted() -> Self {
        Self {
            weapon: MOUNTED.into(),
            rounds: Some(1),
            gun: Some(MOUNTED.into()),
            health: 100.,
        }
    }

    /// Nothing to fight with: he runs.
    fn bare(&self) -> bool {
        self.weapon.is_empty() && self.gun.is_none()
    }
}
const MOUNTED: &str = "func_tank";

/// How often a second he pulls the trigger, and for what share of the time it stays down: a
/// pistol recovers its aim only while the trigger is up (0.2 s for every shot).
pub fn trigger(arms: &Arms) -> (f64, f64) {
    match arms.weapon.as_str() {
        MOUNTED => (1., 1.),
        "weapon_smg1" | "weapon_ar2" => (2.5, 0.5),
        _ if arms.rounds.is_none() => (5., 0.5),
        _ => (4., 0.18),
    }
}

/// What a fight makes him do this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Act {
    pub look: Vec3,
    pub shoots: bool,
    pub way: Option<Vec2>,
    /// With no `way` of the fight's own he goes on along his route.
    pub walks_on: bool,
}

#[derive(Default)]
pub struct Fight {
    /// Whom he deals with, and the seconds he has given to each.
    foe: Option<usize>,
    spent: BTreeMap<usize, f64>,
    time: f64,
    /// When and where he last saw one.
    last: Option<(f64, Vec3)>,
    tired: BTreeMap<usize, f64>,
    hid: BTreeSet<usize>,
    trail: Vec<Vec3>,
    /// The place in cover he goes to.
    back: Option<Vec3>,
}

fn towards(feet: Vec3, to: Vec3) -> Vec2 {
    (to - feet).truncate().normalize_or_zero()
}

impl Fight {
    /// `foes`: nearest first; `hidden`: whether nobody near sees somebody who stands there;
    /// `floor`: whether somebody can stand there. `None`: he goes on with his route.
    pub fn tick(
        &mut self,
        (time, feet): (f64, Vec3),
        foes: &[Foe],
        (hidden, floor): (&dyn Fn(Vec3) -> bool, &dyn Fn(Vec3) -> bool),
        arms: &Arms,
    ) -> Option<Act> {
        self.remember(feet);
        if arms.bare() {
            return None;
        }
        let passed = (time - self.time).min(0.1);
        self.time = time;
        if let Some(id) = self.foe {
            *self.spent.entry(id).or_default() += passed;
        }
        let rested = |foe: &Foe| self.tired.get(&foe.id).is_none_or(|&until| until < time);
        let ahead = |foe: &Foe| feet + (towards(feet, foe.at) * FLOOR_AHEAD).extend(0.);
        let near = |to: Vec3| to.truncate().length() < CHARGE && to.z.abs() < CHARGE_UP;
        let reach = |foe: &Foe| near(foe.at - feet) && floor(ahead(foe));
        let mut open =
            (foes.iter()).filter(|foe| rested(foe) && (arms.gun.is_some() || reach(foe)));
        let same = (self.foe).and_then(|id| open.clone().find(|foe| foe.id == id));
        let Some(&foe) = same.or_else(|| open.next()) else {
            return self.waits(time, feet, arms);
        };
        if self.spent.get(&foe.id).is_some_and(|&spent| spent > ENOUGH) {
            self.spent.remove(&foe.id);
            self.tired.insert(foe.id, time + ENOUGH);
            (self.foe, self.back, self.last) = (None, None, None);
            return None;
        }
        self.foe = Some(foe.id);
        self.last = Some((time, foe.at));
        if self.back.is_none() && arms.health < WEAK && self.hid.insert(foe.id) {
            self.back = self.cover(feet, hidden, BACK);
        } else if self.back.is_none() && arms.rounds == Some(0) && arms.gun.is_some() {
            self.back = self.cover(feet, hidden, NEAR_COVER);
        }
        let far = (foe.at - feet).truncate().length() > CLUB;
        let charge = (arms.gun.is_none() && far).then(|| towards(feet, foe.at));
        let long = self.spent.get(&foe.id).is_some_and(|&s| s > IN_PASSING);
        Some(Act {
            look: foe.at,
            shoots: true,
            way: self.retreat(feet).or(charge),
            walks_on: long && self.back.is_none() && arms.weapon != MOUNTED,
        })
    }

    /// Nobody is in sight: he keeps his eyes where the last one was for a moment.
    fn waits(&mut self, time: f64, feet: Vec3, arms: &Arms) -> Option<Act> {
        let ambush = self.back.is_some() && arms.health < WEAK;
        let patience = if ambush { AMBUSH } else { MEMORY };
        if let Some((_, look)) = self.last.filter(|(at, _)| time - at < patience) {
            return Some(Act {
                look,
                shoots: false,
                way: self.retreat(feet),
                walks_on: false,
            });
        }
        (self.foe, self.back) = (None, None);
        None
    }

    fn remember(&mut self, feet: Vec3) {
        let moved = (self.trail.last()).is_none_or(|last| last.distance(feet) > TRAIL_STEP);
        if self.back.is_none() && moved {
            self.trail.push(feet);
            let old = self.trail.len().saturating_sub(TRAIL);
            self.trail.drain(..old);
        }
    }

    /// The nearest place on the way he came that nobody sees.
    fn cover(&self, feet: Vec3, hidden: &dyn Fn(Vec3) -> bool, most: f32) -> Option<Vec3> {
        let (mut at, mut gone) = (feet, 0.);
        for &place in self.trail.iter().rev() {
            gone += at.distance(place);
            at = place;
            if gone > most {
                return None;
            }
            if hidden(place) {
                return Some(place);
            }
        }
        None
    }

    /// The way back into cover, place by place.
    fn retreat(&mut self, feet: Vec3) -> Option<Vec2> {
        let goal = self.back?;
        let off = |place: Vec3| (place - feet).truncate().length();
        while let [.., before, last] = self.trail[..] {
            // Past a place already when the one before it is nearer.
            if last == goal || off(last) >= 22. && off(before) >= off(last) {
                break;
            }
            self.trail.pop();
        }
        let next = *self.trail.last()?;
        (off(next) >= 14.).then(|| towards(feet, next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUN: fn(i32, f32) -> Arms = |rounds, health| Arms {
        weapon: "weapon_pistol".into(),
        rounds: Some(rounds),
        gun: Some("weapon_pistol".into()),
        health,
    };
    const COP: Foe = Foe {
        id: 7,
        at: Vec3::new(500., 0., 48.),
    };

    #[test]
    fn whoever_is_in_sight_is_shot_at_until_he_is_gone() {
        let mut fight = Fight::default();
        let open = |_: Vec3| false;
        let mut tick = |time, foes: &[Foe]| {
            fight.tick((time, Vec3::ZERO), foes, (&open, &|_| true), &GUN(9, 100.))
        };
        assert_eq!(tick(0., &[]), None);
        let act = tick(1., &[COP]).unwrap();
        assert_eq!((act.look, act.shoots, act.way), (COP.at, true, None));
        // Out of sight for a moment he waits for him, then he goes on.
        assert!(!tick(1.5, &[]).unwrap().shoots);
        assert_eq!(tick(2.5, &[]), None);
        // Whoever cannot be hit does not keep him for good.
        let ticks = |from: f64, to: f64| {
            let count = ((to - from) / 0.015) as u32;
            (0..count).map(move |tick| from + f64::from(tick) * 0.015)
        };
        for time in ticks(3., 12.5) {
            let walks_on = tick(time, &[COP]).unwrap().walks_on;
            assert!(
                (6.7..6.9).contains(&time) || walks_on == (time > 6.8),
                "{time}"
            );
        }
        assert!(ticks(12.5, 13.2).any(|time| tick(time, &[COP]).is_none()));
        assert!(ticks(13.2, 22.).all(|time| tick(time, &[COP]).is_none()));
    }

    #[test]
    fn with_an_empty_magazine_or_badly_hurt_he_goes_back_into_cover() {
        for arms in [GUN(0, 100.), GUN(9, 20.)] {
            let mut fight = Fight::default();
            let hidden = |place: Vec3| place.x < 70.;
            let places: (&dyn Fn(Vec3) -> bool, &dyn Fn(Vec3) -> bool) = (&hidden, &|_| true);
            for step in 0..5 {
                let feet = Vec3::X * (step * 30) as f32;
                assert_eq!(fight.tick((0., feet), &[], places, &arms), None);
            }
            let act = fight.tick((1., Vec3::X * 125.), &[COP], places, &arms);
            assert_eq!(act.unwrap().way, Some(Vec2::NEG_X));
            // There he waits with his eyes on the place where the other one was.
            let act = fight
                .tick((1.5, Vec3::X * 62.), &[], places, &arms)
                .unwrap();
            assert_eq!((act.look, act.way), (COP.at, None));
        }
    }

    #[test]
    fn at_a_mounted_gun_he_stays_and_keeps_the_trigger_down() {
        let mut fight = Fight::default();
        for step in 0..5 {
            let feet = Vec3::X * (step * 30) as f32;
            fight.tick((0., feet), &[], (&|_| true, &|_| true), &GUN(0, 9.));
        }
        for tick in 0..500 {
            let here = (1. + f64::from(tick) * 0.015, Vec3::X * 125.);
            let act = fight.tick(here, &[COP], (&|_| true, &|_| true), &Arms::mounted());
            let act = act.unwrap();
            assert_eq!((act.look, act.shoots), (COP.at, true));
            assert_eq!((act.way, act.walks_on), (None, false));
        }
        assert_eq!(trigger(&Arms::mounted()), (1., 1.));
    }

    #[test]
    fn with_a_club_he_goes_up_to_him() {
        let mut arms = Arms {
            weapon: "weapon_crowbar".into(),
            health: 90.,
            ..Default::default()
        };
        let act = |arms: &Arms, at: Vec3, floor: bool| {
            let foes = [Foe { at, ..COP }];
            Fight::default().tick((0., Vec3::ZERO), &foes, (&|_| true, &|_| floor), arms)
        };
        let tick = |at, floor| act(&arms, at, floor);
        let near = Vec3::new(200., 0., 48.);
        assert_eq!(tick(near, true).unwrap().way, Some(Vec2::X));
        // Whom he cannot reach he does not wait for: he walks on.
        assert_eq!(tick(near.with_z(170.), true), None);
        assert_eq!(tick(COP.at, true), None);
        assert_eq!(tick(near, false), None, "a ledge before his feet");
        arms.weapon.clear();
        assert_eq!(act(&arms, near, true), None, "with bare hands he runs");
    }
}
