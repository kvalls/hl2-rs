//! `func_breakable` and `func_physbox` (Source SDK `game/server/func_break.cpp` CBreakable,
//! `physobj.cpp` CPhysBox): their health, what damage and the `Break`, `SetHealth`, `AddHealth`
//! and `RemoveHealth` inputs do to it, and how they break.
//!
//! `State::value` is the health once something changed it; 0 until then, for the one the
//! entity spawns with.

use crate::entities::{number, Scene};
use crate::gameplay::{breakable_damage, hits, Inventory};
use crate::physics::Physics;
use crate::projectiles::{Attacker, Damage};
use modkit_core::{Entity, PropData, World};
use source_assets::models::{brush_material, brush_prop_data, FUNC_BREAKABLE_DAMAGE};

/// SF_BREAK_TRIGGER_ONLY: only inputs break it.
const TRIGGER_ONLY: u32 = 1;
const GLASS: i32 = 0;
const UNBREAKABLE_GLASS: i32 = 7;

pub fn is_breakable_brush(class: &str) -> bool {
    matches!(class, "func_breakable" | "func_physbox")
}

fn trigger_only(entity: &Entity) -> bool {
    number(entity, "spawnflags", 0.) as u32 & TRIGGER_ONLY != 0
}

/// What an entity spawns with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spawned {
    health: i32,
    /// Damage takes health from the start (DAMAGE_YES).
    hurt: bool,
}

/// CBreakable::Spawn and CPhysBox::Spawn: prop data's health goes over the keyvalue. Without
/// health, or with the trigger-only flag, damage does nothing; such a `func_breakable` pane of
/// glass has one point.
fn spawned(world: &World, entity: &Entity) -> Spawned {
    let key = number(entity, "health", 0.) as i32;
    let data = brush_prop_data(world, entity).map(|data| data.health as i32);
    let health = data.filter(|health| *health >= 0).unwrap_or(key);
    let hurt = health != 0 && !trigger_only(entity);
    let pane = entity.class() == "func_breakable" && brush_material(entity) == GLASS;
    Spawned {
        health: if !hurt && pane { 1 } else { health },
        hurt,
    }
}

/// The health damage has left, `None` when damage does not take any.
pub(crate) fn damageable_health(world: &World, scene: &Scene, id: usize) -> Option<f32> {
    let entity = world.entities.get(id)?;
    let spawned = spawned(world, entity);
    let changed = scene.states.get(id)?.value;
    let safe = brush_material(entity) == UNBREAKABLE_GLASS || scene.breaking.contains(&id);
    match changed > 0. {
        _ if safe => None,
        true => (!trigger_only(entity)).then_some(changed),
        false => spawned.hurt.then_some(spawned.health as f32),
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
    let activator = match damage.attacker {
        Attacker::Entity(attacker) => attacker,
        _ => usize::MAX,
    };
    let enough = damage.dissolve || damage.amount >= number(entity, "minhealthdmg", 0.);
    let health = damageable_health(world, scene, id).filter(|_| enough);
    if let Some(health) = health {
        let data: &PropData = brush_prop_data(world, entity).unwrap_or(&FUNC_BREAKABLE_DAMAGE);
        let amount = match damage.dissolve {
            true => health,
            false => breakable_damage(damage.amount, damage.kind, Some(data)),
        };
        scene.set_breakable_health(world, id, (health - amount) as i32, activator);
    }
    if entity.class() == "func_physbox" {
        scene.fire(id, "OnDamaged", activator);
    }
    let broke = finish(world, scene, physics) > 0;
    (health.is_some(), broke)
}

/// Sound, pieces and removal of what broke since the last call; returns how many.
pub(crate) fn finish(world: &World, scene: &mut Scene, physics: &mut Physics) -> usize {
    let broken = std::mem::take(&mut scene.breaking);
    for &id in &broken {
        let (origin, rotation) = (scene.states[id].origin, scene.states[id].rotation);
        hits::flame_out(scene, id, origin, false);
        hits::break_sound(world, scene, physics, id);
        hits::record_prop_break(world, scene, physics, id);
        scene.remove_entity(id);
        physics.set_entity(id, origin, rotation, false);
    }
    broken.len()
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
    /// CBreakable's inputs. One that is breaking has lost its name, so it takes no more.
    pub(crate) fn breakable_input(
        &mut self,
        world: &World,
        id: usize,
        (input, value): (&str, f32),
        activator: usize,
    ) -> bool {
        if self.breaking.contains(&id) {
            return true;
        }
        let health = match self.states[id].value {
            changed if changed > 0. => changed as i32,
            _ => spawned(world, &world.entities[id]).health,
        };
        let value = value as i32;
        match input {
            "break" => self.break_brush(world, id, activator),
            "sethealth" => self.set_breakable_health(world, id, value, activator),
            "addhealth" => {
                self.set_breakable_health(world, id, health.saturating_add(value), activator);
            }
            "removehealth" => {
                self.set_breakable_health(world, id, health.saturating_sub(value), activator);
            }
            _ => return false,
        }
        true
    }

    /// CBreakable::UpdateHealth: `OnHealthChanged` with the share of the spawn health left, and
    /// the break at none.
    fn set_breakable_health(&mut self, world: &World, id: usize, health: i32, activator: usize) {
        let spawned = spawned(world, &world.entities[id]);
        let before = match self.states[id].value {
            changed if changed > 0. => changed as i32,
            _ => spawned.health,
        };
        if health == before {
            return;
        }
        self.states[id].value = health.max(0) as f32;
        let share = (health as f32 / spawned.health.max(1) as f32).clamp(0., 1.);
        self.fire_value(id, "OnHealthChanged", share, activator);
        if health <= 0 {
            self.break_brush(world, id, activator);
        }
    }

    /// CBreakable::Break: the outputs now; the rest (`finish`) with this tick's damage.
    fn break_brush(&mut self, world: &World, id: usize, activator: usize) {
        if brush_material(&world.entities[id]) == UNBREAKABLE_GLASS {
            return;
        }
        self.fire(id, "OnBreak", activator);
        self.breaking.push(id);
    }
}

#[cfg(test)]
mod tests;
