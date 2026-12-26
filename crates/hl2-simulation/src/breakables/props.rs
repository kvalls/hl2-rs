//! Damage to the props of `game/server/props.cpp` CBreakableProp that damage can reach.
//! `prop_dynamic` only takes the inputs: nothing here hits it yet.

use super::{finish, Attacker, Damage, Inventory, Physics, Scene, World};
use crate::entities::number;
use crate::gameplay::{breakable_damage, hits};

impl Inventory {
    /// CBreakableProp::OnTakeDamage. `SetHealth` does not make a prop without health breakable:
    /// what damage does to it is settled when it spawns.
    pub(crate) fn damage_prop(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        (id, damage): (usize, &Damage),
    ) {
        let entity = &world.entities[id];
        if scene.answers_hit(world, id, damage) {
            return;
        }
        let enough = damage.dissolve || damage.amount >= number(entity, "minhealthdmg", 0.);
        if !crate::brush_solidity::is_breakable_prop(entity.class()) || !enough {
            return;
        }
        let activator = damage.attacker.activator();
        let mut health = scene.breakable_health(world, id);
        if hits::breaks(world, entity, id) {
            self.hits += 1;
            // m_hLastAttacker (combat characters only).
            if hits::is_character(world, scene, damage.attacker) {
                scene.prop_attackers.insert(id, damage.attacker);
            }
            let Some(amount) = prop_damage(world, scene, physics, (id, damage), &mut health) else {
                return;
            };
            health -= amount;
            scene.states[id].value = health;
            if health <= 0. {
                self.kills += 1;
                scene.break_entity(world, id, activator, damage.attacker);
                finish(world, scene, physics);
            }
        }
        // Also from damage that takes nothing (DAMAGE_EVENTS_ONLY).
        scene.report_health(world, id, health, activator);
        scene.fire(id, "OnTakeDamage", activator);
    }
}

impl Scene {
    /// OnTakeDamage of what does without our health: a button is pushed, the player's crowbar
    /// opens an ammo crate, an APC and a dropship's container keep their own. False for everything
    /// else.
    fn answers_hit(&mut self, world: &World, id: usize, damage: &Damage) -> bool {
        let (parts, now) = (&mut self.parts, self.time);
        if parts.dropships.struck(id, damage, now) || parts.apcs.struck(id, damage, now) {
            return true;
        }
        if !self.is_ammo_crate(id) {
            return self.hit_button(world, id, damage.attacker.activator());
        }
        let club = damage.kind & crate::player_damage::DMG_CLUB != 0;
        if club && damage.attacker == Attacker::Player {
            self.sounds.push(crate::player_use::SOUNDS[0].into());
            self.use_ammo_crate(world, id);
        }
        true
    }
}

/// What the damage takes after the prop's modifiers and fire rules (prop_data
/// fire_interactions; *_override props keep their own data out), which can refill `health`.
/// `None` when a burning prop ignores it.
fn prop_damage(
    world: &World,
    scene: &mut Scene,
    physics: &Physics,
    (id, damage): (usize, &Damage),
    health: &mut f32,
) -> Option<f32> {
    if damage.dissolve {
        return Some(*health);
    }
    let entity = &world.entities[id];
    let data = hits::prop_data_of(world, id);
    let amount = breakable_damage(damage.amount, damage.kind, data);
    let Some(own) = data.filter(|_| !entity.class().ends_with("_override")) else {
        return Some(amount);
    };
    let center = physics
        .entity_body(id)
        .and_then(|b| physics.center_of_mass(b))
        .unwrap_or(scene.states[id].origin);
    let size = physics
        .entity_extents(id)
        .map_or(16., |e| (e.x + e.y) * 0.5);
    let max = super::spawned(world, id).health;
    scene.fires.prop_damage(
        id,
        own.into(),
        health,
        max,
        amount,
        damage.kind,
        damage.origin,
        center,
        size,
        scene.time,
    )
}

#[cfg(test)]
mod tests;
