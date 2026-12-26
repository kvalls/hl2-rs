//! How a prop or a breakable brush loses its health and breaks: `CBreakableProp` (Source SDK
//! `game/server/props.cpp`) and `CBreakable` (`func_break.cpp`), by damage or by an input of the
//! map. The inputs, `OnHealthChanged` and the brushes that damage cannot break were first in
//! @OrbitalMan's PR #5.

use super::{hits, Attacker, Physics, Scene, World};
use crate::projectiles::Damage;
use modkit_core::Entity;
use std::collections::BTreeMap;

/// SF_BREAK_TRIGGER_ONLY: only an input breaks it.
const TRIGGER_ONLY: u32 = 1;

/// The scene's props and brushes that break.
#[derive(Default)]
pub struct Breakables {
    /// m_hLastAttacker: the character that last damaged a prop, whose explosion it is.
    pub(super) attackers: BTreeMap<usize, Attacker>,
    /// Broken by an input; they go with this tick's damage.
    breaking: Vec<usize>,
}

impl Breakables {
    pub(super) fn is_breaking(&self, id: usize) -> bool {
        self.breaking.contains(&id)
    }
}

/// CBreakable::Spawn and CPhysBox::Spawn: damage does nothing to a brush that only an input
/// breaks, or that has no health, neither its own nor from its `propdata`.
pub(super) fn brush_takes_damage(entity: &Entity) -> bool {
    let number = |key| entity.get(key).and_then(|v| v.trim().parse::<f32>().ok());
    let trigger_only = number("spawnflags").unwrap_or(0.) as u32 & TRIGGER_ONLY != 0;
    let health = number("health").is_some_and(|v| v > 0.) || number("propdata").unwrap_or(0.) != 0.;
    health && !trigger_only
}

/// The health it was made with, and the health it has now (`State::value` once anything changed it).
fn health(world: &World, scene: &Scene, id: usize) -> (f32, f32) {
    let full = hits::spawn_health(world, &world.entities[id], id).unwrap_or(0.);
    let now = scene.states[id].value;
    (full, if now > 0. { now } else { full })
}

impl Scene {
    /// The inputs of both classes; `false` for any other. One that is breaking takes no more.
    pub(crate) fn breakable_input(
        &mut self,
        world: &World,
        id: usize,
        (input, value): (&str, f32),
        activator: usize,
    ) -> bool {
        let points = value.trunc();
        let now = health(world, self, id).1;
        let wanted = match input {
            "break" => None,
            "sethealth" => Some(points),
            "addhealth" => Some(now + points),
            "removehealth" => Some(now - points),
            _ => return false,
        };
        if self.breakables.is_breaking(id) || wanted == Some(now) {
            return true;
        }
        if let Some(wanted) = wanted {
            self.states[id].value = wanted.max(0.);
            self.tell_health(world, id, wanted, activator);
        }
        if wanted.is_none_or(|wanted| wanted <= 0.) {
            self.fire(id, "OnBreak", activator);
            self.breakables.breaking.push(id);
        }
        true
    }

    /// OnTakeDamage of what does without our health: a button is pushed, a window breaks, the
    /// player's crowbar opens an ammo crate, an APC and a dropship's container keep their own.
    /// False for everything else.
    pub(super) fn answers_hit(&mut self, world: &World, id: usize, damage: &Damage) -> bool {
        let by = damage.attacker.activator();
        let (parts, now) = (&mut self.parts, self.time);
        if parts.dropships.struck(id, damage, now) || parts.apcs.struck(id, damage, now) {
            return true;
        }
        if !self.is_ammo_crate(id) {
            return self.hit_button(world, id, by) || self.hit_window(world, id, damage.kind, by);
        }
        if damage.kind & crate::player_damage::DMG_CLUB != 0 && damage.attacker == Attacker::Player
        {
            self.sounds.push(crate::player_use::SOUNDS[0].into());
            self.use_ammo_crate(world, id);
        }
        true
    }

    /// `OnHealthChanged` with the share of its health that is left.
    pub(super) fn tell_health(&mut self, world: &World, id: usize, left: f32, activator: usize) {
        let full = health(world, self, id).0.max(1.);
        self.fire_value(
            id,
            "OnHealthChanged",
            (left / full).clamp(0., 1.),
            activator,
        );
    }
}

/// CBreakable::Die's sound of a brush, by its `material`: one out of range is wood (KeyValue). From
/// @OrbitalMan's PR #5.
pub fn brush_break_sound(brush: &Entity) -> Option<&'static str> {
    if !matches!(brush.class(), "func_breakable" | "func_physbox") {
        return None;
    }
    let material = brush.get("material").map(|v| v.trim().parse());
    Some(match material.map_or(0, |number| number.unwrap_or(0)) {
        0 => "Breakable.Glass",
        2 => "Breakable.Metal",
        3 | 9 => "Breakable.Flesh",
        4 | 8 => "Breakable.Concrete",
        5 => "Breakable.Ceiling",
        6 => "Breakable.Computer",
        // Unbreakable glass and web have none.
        7 | 10 => return None,
        _ => "Breakable.Crate",
    })
}

/// Break: the sound of its surface, an explosive prop's blast and the pieces.
pub(super) fn fall_apart(
    world: &World,
    scene: &mut Scene,
    physics: &Physics,
    id: usize,
    attacker: Attacker,
) {
    // PhysBreakSound: the surfaceprop's break cue from the world at the prop, which is about to go.
    let material =
        (physics.prop_materials.get(&id)).and_then(|prop| world.surface_materials.get(prop));
    if let Some(name) = material.and_then(|material| material.break_sound.clone()) {
        let origin = (physics.entity_pose(id)).map_or(scene.states[id].origin, |(at, _)| at);
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(origin),
            ..name.as_str().into()
        });
    } else if let Some(name) = brush_break_sound(&world.entities[id]) {
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(scene.brush_center(world, id)),
            ..name.into()
        });
    }
    // An explosive prop (prop_data explosive_damage/radius over the ExplodeDamage/ExplodeRadius
    // keyvalues, not on *_override props) calls ExplosionCreate at its center with both scaled by
    // the model scale; env_explosion takes integers and a zero radius means magnitude x 2.5.
    let entity = &world.entities[id];
    if crate::brush_solidity::is_breakable_prop(entity.class()) {
        let data = hits::prop_data_of(world, id);
        hits::prop_explosion(scene, physics, entity, id, data, attacker);
    }
    hits::record_prop_break(world, scene, physics, id);
    scene.on_item_crate_break(world, id, attacker.activator());
}

/// The end of what an input broke since the last call.
pub(super) fn finish(world: &World, scene: &mut Scene, physics: &mut Physics) {
    for id in std::mem::take(&mut scene.breakables.breaking) {
        let (origin, rotation) = (scene.states[id].origin, scene.states[id].rotation);
        if scene.states[id].killed {
            continue;
        }
        hits::flame_out(scene, id, origin, false);
        fall_apart(world, scene, physics, id, Attacker::Entity(id));
        hits::remove_killed(scene, &world.entities[id], id);
        physics.set_entity(id, origin, rotation, false);
    }
}

#[cfg(test)]
mod tests;
