//! What breaks: `func_breakable` and `func_physbox` (Source SDK `game/server/func_break.cpp`
//! CBreakable, `physobj.cpp` CPhysBox), and the props of `props.cpp` CBreakableProp ([`props`]).
//! Their health, what damage, contact ([`contact`]) and the `Break`, `SetHealth`, `AddHealth`,
//! `RemoveHealth`, `SetMass` and `physdamagescale` inputs do to it, and how they break.
//!
//! `State::value` is the health once something changed it; 0 until then, for the one the
//! entity spawns with.

use crate::entities::{number, Scene};
use crate::gameplay::{breakable_damage, hits, Inventory};
use crate::physics::Physics;
use crate::projectiles::{Attacker, Damage};
use modkit_core::{Entity, PropData, World};
use source_assets::models::{
    brush_material, brush_prop_data, has_prop_data, FUNC_BREAKABLE_DAMAGE,
};
use std::collections::BTreeMap;

pub mod contact;
mod props;

/// SF_BREAK_TRIGGER_ONLY: only inputs break it.
const TRIGGER_ONLY: u32 = 1;
const GLASS: i32 = 0;
const UNBREAKABLE_GLASS: i32 = 7;

/// The scene's breakables in the middle of something.
#[derive(Default)]
pub struct Breakables {
    /// What broke and is still to be taken out ([`finish`]).
    breaking: Vec<Breaking>,
    /// SetMass inputs the physics has not taken yet.
    mass_changes: Vec<(usize, f32)>,
    /// Mass set by inputs or glass impacts on fixed brushes. Only impacts read it.
    masses: BTreeMap<usize, f32>,
    contact: contact::Contact,
}

struct Breaking {
    id: usize,
    /// The activator of its outputs.
    breaker: usize,
    /// Whose explosion an explosive prop makes.
    attacker: Attacker,
}

pub fn is_breakable_brush(class: &str) -> bool {
    matches!(class, "func_breakable" | "func_physbox")
}

pub(crate) fn is_pane(entity: &Entity) -> bool {
    entity.class() == "func_breakable" && brush_material(entity) == GLASS
}

fn flags(entity: &Entity) -> u32 {
    number(entity, "spawnflags", 0.) as u32
}

fn trigger_only(entity: &Entity) -> bool {
    flags(entity) & TRIGGER_ONLY != 0
}

/// What an entity spawns with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spawned {
    health: f32,
    /// Damage takes health from the start (DAMAGE_YES).
    hurt: bool,
}

/// CBreakable::Spawn and CPhysBox::Spawn: prop data's health goes over the keyvalue. Without
/// health, or with the trigger-only flag, damage does nothing; such a `func_breakable` pane of
/// glass has one point. A prop without health has none for inputs either.
fn spawned(world: &World, id: usize) -> Spawned {
    let entity = &world.entities[id];
    if !is_breakable_brush(entity.class()) {
        return Spawned {
            health: hits::spawn_health(world, entity, id).unwrap_or(0.),
            hurt: hits::breaks(world, entity, id),
        };
    }
    let key = number(entity, "health", 0.).trunc();
    let data = brush_prop_data(world, entity).map(|data| data.health.trunc());
    let health = data.filter(|health| *health >= 0.).unwrap_or(key);
    let hurt = health != 0. && !trigger_only(entity);
    Spawned {
        health: if !hurt && is_pane(entity) { 1. } else { health },
        hurt,
    }
}

/// The health damage has left in a brush, `None` when damage does not take any.
pub(crate) fn damageable_health(world: &World, scene: &Scene, id: usize) -> Option<f32> {
    let entity = world.entities.get(id)?;
    let spawned = spawned(world, id);
    let changed = scene.states.get(id)?.value;
    let safe = brush_material(entity) == UNBREAKABLE_GLASS || scene.breakables.breaking(id);
    match changed > 0. {
        _ if safe => None,
        true => (!trigger_only(entity)).then_some(changed),
        false => spawned.hurt.then_some(spawned.health),
    }
}

/// CBreakable::OnTakeDamage, then CPhysBox's `OnDamaged`. Returns whether the damage counted
/// and whether it broke the entity.
fn take_damage(
    world: &World,
    scene: &mut Scene,
    physics: &mut Physics,
    id: usize,
    damage: &Damage,
) -> (bool, bool) {
    let entity = &world.entities[id];
    let activator = damage.attacker.activator();
    let enough = damage.dissolve || damage.amount >= number(entity, "minhealthdmg", 0.);
    let health = damageable_health(world, scene, id).filter(|_| enough);
    if let Some(health) = health {
        let data: &PropData = brush_prop_data(world, entity).unwrap_or(&FUNC_BREAKABLE_DAMAGE);
        let amount = match damage.dissolve {
            true => health,
            false => breakable_damage(damage.amount, damage.kind, Some(data)),
        };
        scene.set_breakable_health(world, id, (health - amount).trunc(), activator);
    }
    if entity.class() == "func_physbox" {
        scene.fire(id, "OnDamaged", activator);
    }
    let broke = scene.breakables.breaking(id);
    finish(world, scene, physics);
    (health.is_some(), broke)
}

/// The end of everything that broke since the last call, by damage, input or contact: sound,
/// explosion, pieces, a crate's contents and removal. Also hands SetMass to the physics.
pub(crate) fn finish(world: &World, scene: &mut Scene, physics: &mut Physics) {
    for (id, mass) in std::mem::take(&mut scene.breakables.mass_changes) {
        if !physics.set_entity_mass(id, mass) {
            scene.breakables.masses.insert(id, mass);
        }
    }
    for Breaking {
        id,
        breaker,
        attacker,
    } in std::mem::take(&mut scene.breakables.breaking)
    {
        let (origin, rotation) = (scene.states[id].origin, scene.states[id].rotation);
        let entity = &world.entities[id];
        hits::flame_out(scene, id, origin, false);
        hits::break_sound(world, scene, physics, id);
        if has_prop_data(entity.class()) {
            // CBreakableProp::Break: an explosive prop (prop_data explosive_damage/radius over
            // the ExplodeDamage/ExplodeRadius keyvalues, not on *_override props) calls
            // ExplosionCreate at its center with both scaled by the model scale; env_explosion
            // takes integers and a zero radius means magnitude x 2.5.
            let data = hits::prop_data_of(world, id);
            hits::prop_explosion(scene, physics, entity, id, data, attacker);
        }
        hits::record_prop_break(world, scene, physics, id);
        scene.on_item_crate_break(world, id, breaker);
        scene.breakables.masses.remove(&id);
        scene.remove_entity(id);
        physics.set_entity(id, origin, rotation, false);
        contact::pass_through(scene, physics, id);
    }
}

impl Breakables {
    fn breaking(&self, id: usize) -> bool {
        self.breaking.iter().any(|broken| broken.id == id)
    }
}

impl Inventory {
    /// Damage to a breakable brush; false for any other entity.
    pub(crate) fn damage_breakable(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        (id, damage): (usize, &Damage),
    ) -> bool {
        if !is_breakable_brush(world.entities[id].class()) {
            return false;
        }
        if scene.states.get(id).is_none_or(|state| state.killed) {
            return true;
        }
        let (hit, broke) = take_damage(world, scene, physics, id, damage);
        self.hits += u64::from(hit);
        self.kills += u64::from(broke);
        true
    }
}

impl Scene {
    /// The inputs of CBreakable and CBreakableProp. They ignore what damage cannot do (no
    /// health, trigger-only). One that is breaking has lost its name, so it takes no more.
    pub(crate) fn breakable_input(
        &mut self,
        world: &World,
        id: usize,
        (input, value): (&str, f32),
        activator: usize,
    ) -> bool {
        if self.breakables.breaking(id) {
            return true;
        }
        let brush = is_breakable_brush(world.entities[id].class());
        let points = value.trunc();
        let health = self.breakable_health(world, id);
        match input {
            // The attacker of a prop's explosion is the prop.
            "break" => self.break_entity(world, id, activator, Attacker::Entity(id)),
            "sethealth" => self.set_breakable_health(world, id, points, activator),
            "addhealth" => self.set_breakable_health(world, id, health + points, activator),
            "removehealth" => self.set_breakable_health(world, id, health - points, activator),
            "setmass" if brush && value.is_finite() && value > 0. => {
                self.breakables.mass_changes.push((id, value));
            }
            "physdamagescale" => {
                let key = (id, "physdamagescale".to_string());
                self.keyvalue_overrides.insert(key, value.to_string());
            }
            _ => return false,
        }
        true
    }

    /// The health now, whether damage can take it or not.
    fn breakable_health(&self, world: &World, id: usize) -> f32 {
        match self.states[id].value {
            changed if changed > 0. => changed,
            _ => spawned(world, id).health,
        }
    }

    /// UpdateHealth of both: `OnHealthChanged`, and the break at none.
    fn set_breakable_health(&mut self, world: &World, id: usize, health: f32, activator: usize) {
        if health == self.breakable_health(world, id) {
            return;
        }
        self.states[id].value = health.max(0.);
        self.report_health(world, id, health, activator);
        if health <= 0. {
            self.break_entity(world, id, activator, Attacker::Entity(id));
        }
    }

    /// `OnHealthChanged` with the share of the spawn health left (one point without any).
    fn report_health(&mut self, world: &World, id: usize, health: f32, activator: usize) {
        let max = spawned(world, id).health.max(1.);
        self.fire_value(
            id,
            "OnHealthChanged",
            (health / max).clamp(0., 1.),
            activator,
        );
    }

    /// CBreakable::Break and CBreakableProp::Break: the output now; the rest ([`finish`]) with
    /// this tick's damage.
    fn break_entity(&mut self, world: &World, id: usize, breaker: usize, attacker: Attacker) {
        let entity = &world.entities[id];
        let safe =
            is_breakable_brush(entity.class()) && brush_material(entity) == UNBREAKABLE_GLASS;
        if safe || self.breakables.breaking(id) {
            return;
        }
        self.fire(id, "OnBreak", breaker);
        self.breakables.breaking.push(Breaking {
            id,
            breaker,
            attacker,
        });
    }
}

#[cfg(test)]
mod tests;
