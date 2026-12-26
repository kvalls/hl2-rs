//! The APCs of a map, who sits in them and the rockets they fire.

use super::missile::{Hint, Laser, Launch};
use super::{is_apc, Apc, Driver, Hit, Order, DRIVER_CLASS, HINT_CLASS};
use crate::ai::base_helicopter::brush_box;
use crate::entities::named;
use crate::projectiles::Damage;
use crate::vehicles::driver;
use glam::Vec3;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A rocket that leaves an APC (`projectiles::missiles` flies it).
#[derive(Clone, Debug)]
pub struct Rocket {
    pub apc: usize,
    pub from: Vec3,
    pub launch: Launch,
}

#[derive(Clone, Debug, Default)]
pub struct Yard {
    pub cars: BTreeMap<usize, Apc>,
    /// Everybody who may sit at the wheel, by his own entity.
    pub gunners: BTreeMap<usize, Driver>,
    /// The laser dots of the APCs whose gunner has an enemy.
    pub lasers: BTreeMap<usize, Laser>,
    /// The rockets of this tick, for the projectiles.
    pub rockets: Vec<Rocket>,
    /// The fireballs of dying APCs that are still to come, and which of them sound.
    pub blasts: Vec<(f64, Vec3, bool)>,
    /// What hits and the map made them do since their last tick.
    orders: Vec<(usize, Order)>,
    /// How many of the world's entities it has looked at: more come at runtime.
    known: usize,
}

impl Yard {
    /// Takes in the world's APCs and drivers it does not know yet; true when there were gunners.
    pub fn scan(&mut self, world: &World, health: f32) -> bool {
        let mut gunners = false;
        for (id, entity) in world.entities.iter().enumerate().skip(self.known) {
            if is_apc(entity) {
                self.cars.insert(id, Apc::new(health, hints(world, entity)));
            } else if driver::CLASSES.contains(&entity.class()) {
                let armed = entity.class() == DRIVER_CLASS;
                gunners |= armed;
                let flags = crate::entities::number(entity, "spawnflags", 0.) as u32;
                let gunner = if armed {
                    Driver::new(flags)
                } else {
                    Driver::unarmed()
                };
                self.gunners.insert(id, gunner);
            }
        }
        self.known = world.entities.len();
        gunners
    }

    /// CPropAPC::OnTakeDamage; false for anything but an APC.
    pub fn struck(&mut self, id: usize, damage: &Damage, now: f64) -> bool {
        let hit = Hit {
            amount: damage.amount,
            kind: damage.kind,
            at: damage.origin,
            attacker: damage.attacker,
        };
        self.order(id, |apc, out| apc.hurt(&hit, now, out))
    }

    /// InputDestroy.
    pub fn destroy(&mut self, id: usize, now: f64) -> bool {
        self.order(id, |apc, out| apc.destroy(now, out))
    }

    fn order(&mut self, id: usize, act: impl FnOnce(&mut Apc, &mut Vec<Order>)) -> bool {
        let Some(apc) = self.cars.get_mut(&id) else {
            return false;
        };
        let mut out = Vec::new();
        act(apc, &mut out);
        self.orders.extend(out.into_iter().map(|order| (id, order)));
        true
    }

    /// What one of them has to do since its last tick, in order.
    pub fn take_orders(&mut self, id: usize) -> Vec<Order> {
        let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.orders)
            .into_iter()
            .partition(|(to, _)| *to == id);
        self.orders = others;
        mine.into_iter().map(|(_, order)| order).collect()
    }
}

/// The hints that an APC's `missilehint` names, in the map's order.
fn hints(world: &World, apc: &Entity) -> Arc<[Hint]> {
    let Some(name) = apc.get("missilehint").filter(|name| !name.is_empty()) else {
        return Arc::default();
    };
    let named_so = |e: &&Entity| e.class() == HINT_CLASS && e.is_named(name);
    let hints = world.entities.iter().filter(named_so);
    hints
        .filter_map(|hint| {
            let (mins, maxs) = brush_box(world, hint)?;
            let target = named(world, hint.get("target")?)?;
            Some(Hint { mins, maxs, target })
        })
        .collect()
}
