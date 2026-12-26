//! The dropships of a map with their containers and what they fly by.

use super::super::base_helicopter;
use super::super::track_pather::Paths;
use super::container::{Container, Hit, Order};
use super::{Dropship, Load};
use crate::entities::Scene;
use crate::physics::Physics;
use crate::player_damage::DMG_AIRBOAT;
use crate::projectiles::{Damage, DamageTarget};
use crate::vehicles::airboat::Motion;
use glam::{Quat, Vec3};
use modkit_core::animation::Rig;
use modkit_core::World;
use std::collections::BTreeMap;

/// Where a ship holds something that has a body of its own: an APC, or what it picked up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haul {
    pub ship: usize,
    pub load: usize,
    pub origin: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct Squadron {
    pub ships: BTreeMap<usize, Dropship>,
    pub containers: BTreeMap<usize, Container>,
    pub paths: Paths,
    /// What the map told them since their last tick: (dropship, input, parameter).
    pub inputs: Vec<(usize, String, String)>,
    /// What they hold in the next step of the physics.
    pub hauls: Vec<Haul>,
    /// What hits did to containers since the last tick.
    orders: Vec<(usize, Order)>,
    /// How many of the world's entities it has looked at: more come at runtime.
    known: usize,
}

impl Squadron {
    /// Takes in the world's dropships it does not know yet; true when there were any.
    pub fn scan(&mut self, world: &World) -> bool {
        let all = &world.entities;
        if self.known >= all.len() {
            return false;
        }
        let new = all.iter().enumerate().skip(self.known);
        let found: Vec<_> = new
            .filter_map(|(id, e)| Some((id, Dropship::for_entity(id, e)?)))
            .collect();
        if self.ships.is_empty() && !found.is_empty() {
            self.paths = Paths::new(world);
        }
        self.known = all.len();
        let any = !found.is_empty();
        self.ships.extend(found);
        any
    }

    /// What the map told one of them, in order.
    pub fn take_inputs(&mut self, id: usize) -> Vec<(String, String)> {
        base_helicopter::take_inputs(&mut self.inputs, id)
    }

    /// What hits did to one container, in order.
    pub fn take_orders(&mut self, id: usize) -> Vec<Order> {
        let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.orders)
            .into_iter()
            .partition(|(to, _)| *to == id);
        self.orders = others;
        mine.into_iter().map(|(_, order)| order).collect()
    }

    /// Who carries it.
    pub fn carrier(&self, load: usize) -> Option<usize> {
        let mut ships = self.ships.iter();
        ships
            .find(|(_, ship)| ship.carried == Some(load))
            .map(|(id, _)| *id)
    }

    /// OnTakeDamage_Alive of the ships: none is hurt, they pass hits on to their loads.
    pub fn passed_on(&self, mut hits: Vec<Damage>) -> Vec<Damage> {
        if self.ships.is_empty() {
            return hits;
        }
        hits.retain_mut(|damage| {
            let DamageTarget::Entity(id) = damage.target else {
                return true;
            };
            let Some(ship) = self.ships.get(&id) else {
                return true;
            };
            let passes = damage.kind & DMG_AIRBOAT != 0 || ship.load == Load::Soldiers;
            let load = ship.carried.filter(|_| passes && !ship.invulnerable);
            damage.target = DamageTarget::Entity(load.unwrap_or(id));
            load.is_some()
        });
        hits
    }

    /// OnTakeDamage of a container, and of whatever a ship that cannot be hurt carries: false for
    /// everything else.
    pub fn struck(&mut self, id: usize, damage: &Damage, now: f64) -> bool {
        let shielded = (self.carrier(id)).is_some_and(|ship| self.ships[&ship].invulnerable);
        let Some(container) = self.containers.get_mut(&id) else {
            return shielded;
        };
        let hit = Hit {
            amount: damage.amount,
            kind: damage.kind,
            at: damage.origin,
        };
        if !shielded {
            let order = container.hurt(&hit, now);
            self.orders.extend(order.map(|order| (id, order)));
        }
        true
    }

    /// Writes a ship's legs, or its gun, over its model's normalized pose parameters.
    pub fn pose(&self, id: usize, rig: &Rig, params: &mut [f32]) {
        if let Some(ship) = self.ships.get(&id) {
            ship.apply(rig, params);
        } else if self.containers.contains_key(&id) {
            if let Some(ship) = self.carrier(id) {
                self.ships[&ship].gun.apply(rig, params);
            }
        }
    }

    /// What `pose` depends on; none for anything else.
    pub fn pose_values(&self, id: usize) -> Option<[f32; 3]> {
        if let Some(ship) = self.ships.get(&id) {
            return Some(ship.flight.fins.values());
        }
        self.containers.get(&id)?;
        let ship = &self.ships[&self.carrier(id)?];
        Some([ship.gun.pitch, ship.gun.yaw, 1.])
    }
}

impl Scene {
    /// Puts what dropships hold where they hold it, before the physics moves on.
    pub fn haul_loads(&mut self, physics: &mut Physics) {
        for haul in std::mem::take(&mut self.parts.dropships.hauls) {
            let motion = Motion {
                origin: haul.origin,
                rotation: haul.rotation,
                velocity: haul.velocity,
                spin: Vec3::ZERO,
                center: haul.origin,
            };
            physics.keep_apart(haul.ship, haul.load);
            physics.place_vehicle(haul.load, &motion);
        }
    }
}
