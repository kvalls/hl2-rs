//! point_playermoveconstraint (Source SDK server/point_playermoveconstraint.cpp and shared
//! gamemovement.cpp): a leash that slows a player who walks out of its ring and lets go of one
//! who got beyond it. Kleiner's lab holds the player near the power cord with one.

use crate::entities::Scene;
use glam::Vec3;
use modkit_core::movement::Leash;
use modkit_core::Entity;

/// How often the constraint looks where the player is (seconds).
const LOOK_EVERY: f64 = 0.1;

/// The constraint that holds the player now.
#[derive(Clone, Copy, Debug)]
pub struct MoveConstraint {
    entity: usize,
    leash: Leash,
    look_at: f64,
}

impl MoveConstraint {
    fn new(entity: usize, e: &Entity, center: Vec3, time: f64) -> Self {
        let number = |key: &str| {
            let value = e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
            value.unwrap_or(0.)
        };
        Self {
            entity,
            leash: Leash {
                center,
                radius: number("radius"),
                width: number("width"),
                factor: number("speedfactor"),
            },
            look_at: time + LOOK_EVERY,
        }
    }
}

impl Scene {
    /// TurnOn and TurnOff. A second TurnOn of the one that holds the player changes nothing.
    pub(crate) fn turn_constraint(&mut self, entity: usize, e: &Entity, on: bool) {
        let holds = self
            .trains
            .move_constraint
            .is_some_and(|c| c.entity == entity);
        if on && !holds {
            let center = self.states[entity].origin;
            self.trains.move_constraint = Some(MoveConstraint::new(entity, e, center, self.time));
        } else if !on && holds {
            self.trains.move_constraint = None;
        }
    }

    /// The leash of the player's next move, after a look at whether they broke it.
    pub fn leash(&mut self, feet: Vec3) -> Option<Leash> {
        let held = self.trains.move_constraint.as_mut()?;
        if self.time >= held.look_at {
            held.look_at = self.time + LOOK_EVERY;
            if feet.distance(held.leash.center) > held.leash.radius {
                let entity = held.entity;
                self.trains.move_constraint = None;
                self.fire(entity, "OnConstraintBroken", usize::MAX);
                return None;
            }
        }
        Some(held.leash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::World;

    #[test]
    fn a_player_who_gets_beyond_the_ring_is_let_go() {
        let keys = [
            ("classname", "point_playermoveconstraint"),
            ("origin", "0 0 64"),
            ("radius", "260"),
            ("width", "64"),
            ("speedfactor", "0.1"),
            ("OnConstraintBroken", "!self,Kill,,0,-1"),
        ];
        let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
        let world = World {
            entities: vec![Entity {
                properties: keys.iter().map(own).collect(),
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.leash(Vec3::ZERO).is_none());
        scene.send(0, "TurnOn", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        let leash = scene.leash(Vec3::ZERO).unwrap();
        assert_eq!((leash.radius, leash.width, leash.factor), (260., 64., 0.1));
        // It looks ten times a second.
        let beyond = Vec3::new(255., 0., 0.);
        assert!(scene.leash(beyond).is_some());
        for _ in 0..8 {
            scene.tick(&world, beyond, 0.015);
        }
        assert!(scene.leash(beyond).is_none());
        scene.tick(&world, beyond, 0.015);
        assert!(scene.states[0].killed, "OnConstraintBroken");
        assert!(scene.trains.move_constraint.is_none());
    }
}
