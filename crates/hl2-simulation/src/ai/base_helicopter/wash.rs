//! The wash of a rotor on the ground (CBaseHelicopter::DoRotorPhysicsPush): it pushes the lightest
//! loose things under it outward, a few at a time, each for two seconds. The push lands where the
//! wash does and not in the middle of the thing, so that light things tumble and bounce away.

use glam::Vec3;
use serde::Serialize;

/// BASECHOPPER_WASH_ALTITUDE: how far down it reaches, and how far over the ground it blows.
pub const ALTITUDE: f32 = 1024.;
pub const OVER_GROUND: f32 = 64.;
/// BASECHOPPER_WASH_RADIUS, and how far off its height it still reaches.
pub const RADIUS: f32 = 256.;
const HEIGHT: f32 = 96.;
/// BASECHOPPER_WASH_PUSH_MIN and _MAX, reached after the first second.
const PUSH: (f32, f32) = (30., 40.);
/// The share of that a push gives (0.015 / 0.1), on no more than 30 kg of a thing's mass.
const PUSH_SHARE: f32 = 0.15;
const PUSHED_MASS: f32 = 30.;
/// Nothing heavier is pushed, and no more than so many things at once.
const HEAVIEST: f32 = 300.;
const MOST: usize = 6;
/// It lets go of a thing after this long, and looks for others this often.
const PUSHES_FOR: f64 = 2.;
const SEARCH_EVERY: f64 = 0.5;

/// Something it could push.
#[derive(Clone, Copy, Debug)]
pub struct Loose {
    pub entity: usize,
    /// BodyTarget.
    pub at: Vec3,
    pub mass: f32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Wash {
    pushed: Vec<(usize, f64)>,
    next_search: f64,
}

impl Wash {
    pub fn pushes(&self) -> bool {
        !self.pushed.is_empty()
    }

    /// One tick at `point`: the pushes (kg in/s) it gives there. `find` gives a thing it pushes,
    /// `around` all it could push.
    pub fn blow(
        &mut self,
        now: f64,
        point: Vec3,
        find: impl Fn(usize) -> Option<Loose>,
        around: impl Fn() -> Vec<Loose>,
    ) -> Vec<(usize, Vec3)> {
        let mut pushes = Vec::new();
        self.pushed.retain(|&(entity, since)| {
            let Some(thing) = find(entity) else {
                return false;
            };
            let away = (thing.at - point).with_z(0.);
            if away.length() > RADIUS {
                return false;
            }
            let time = (now - since) as f32;
            let push = PUSH.0 + (PUSH.1 - PUSH.0) * time.clamp(0., 1.);
            let push = PUSH_SHARE * push * thing.mass.min(PUSHED_MASS);
            pushes.push((entity, away.normalize_or_zero() * push));
            now - since <= PUSHES_FOR
        });
        if now >= self.next_search {
            self.next_search = now + SEARCH_EVERY;
            self.search(now, point, around());
        }
        pushes
    }

    /// Takes on each thing that is no heavier than the lightest found so far.
    fn search(&mut self, now: f64, point: Vec3, around: Vec<Loose>) {
        let mut lightest = f32::MAX;
        for thing in around {
            let off = thing.at - point;
            let reached = off.truncate().length() <= RADIUS && off.z.abs() <= HEIGHT;
            let known = self
                .pushed
                .iter()
                .any(|(entity, _)| *entity == thing.entity);
            if self.pushed.len() >= MOST || known || !reached {
                continue;
            }
            if thing.mass <= HEAVIEST && thing.mass <= lightest {
                lightest = thing.mass;
                self.pushed.push((thing.entity, now));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_pushes_light_things_outward_for_two_seconds() {
        let things = [
            (1, Vec3::new(100., 0., 10.), 2.),
            (2, Vec3::new(0., -50., 0.), 500.),
            (3, Vec3::new(0., 300., 0.), 1.),
            (4, Vec3::new(0., 60., 200.), 1.),
            (5, Vec3::new(0., 60., 0.), 60.),
        ]
        .map(|(entity, at, mass)| Loose { entity, at, mass });
        let find = |id: usize| things.iter().copied().find(|t| t.entity == id);
        let mut wash = Wash::default();
        assert!(wash
            .blow(0., Vec3::ZERO, find, || things.to_vec())
            .is_empty());
        // The heavy, the far and the high are left alone, and so is what weighs more than the
        // lightest it has found.
        let pushes = wash.blow(0.015, Vec3::ZERO, find, Vec::new);
        assert_eq!(pushes.len(), 1);
        assert_eq!(pushes[0].0, 1);
        assert!((pushes[0].1 - Vec3::X * 9.).length() < 0.2, "{pushes:?}");
        for tick in 2..=140 {
            wash.next_search = f64::MAX;
            wash.blow(f64::from(tick) * 0.015, Vec3::ZERO, find, Vec::new);
        }
        assert!(!wash.pushes());
        // 60 kg are pushed no harder than 30.
        wash.search(3., Vec3::ZERO, vec![things[4]]);
        let pushes = wash.blow(3., Vec3::ZERO, find, Vec::new);
        assert!((pushes[0].1.y - 135.).abs() < 0.1, "{pushes:?}");
    }
}
