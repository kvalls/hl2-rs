//! What breaks by contact: the player running into it or standing on it (CBreakable::BreakTouch,
//! CBreakableProp::BreakablePropTouch), and physics objects hitting a breakable brush
//! (CBreakable::VPhysicsCollision). Not modeled: NPCs' touch, the shadows of the player and NPCs
//! as hitting objects, and the creak of a brush under pressure.

use super::{damageable_health, flags, is_breakable_brush, trigger_only, Attacker, Scene, World};
use crate::entities::number;
use crate::impact_damage::{prop_damage, table_named, Impactor, Inflictor};
use crate::physics::{Physics, PhysicsCollision};
use crate::player_damage::{DamageInfo, DMG_CRUSH, DMG_SLASH};
use crate::projectiles::{Damage, DamageTarget};
use glam::Vec3;
use modkit_core::{movement::Player, Entity};
use rapier3d::prelude::RigidBodyHandle;
use source_assets::models::{brush_material, brush_prop_data};
use std::collections::BTreeSet;

/// func_break.h: crashed through by a running player, broken under a standing one, broken by the
/// first physics hit, not hurt by physics hits.
const BRUSH_TOUCH: u32 = 0x2;
const BRUSH_PRESSURE: u32 = 0x4;
const BRUSH_FIRST_HIT: u32 = 0x200;
const BRUSH_NO_IMPACTS: u32 = 0x400;
/// props_shared.h: the same two for props.
const PROP_TOUCH: u32 = 0x10;
const PROP_PRESSURE: u32 = 0x20;
/// How near the player's hull counts as touching (units).
const REACH: f32 = 0.25;
/// The share of the last tick's speed in GetSmoothedVelocity (player.cpp SMOOTHING_FACTOR).
const SMOOTHING: f32 = 0.9;

#[derive(Default)]
pub(super) struct Contact {
    /// What touch or pressure breaks, for a world of this many entities.
    listed: (usize, Vec<Listed>),
    /// Brushes and props that react to no more contact (SetTouch(NULL)).
    done: BTreeSet<usize>,
    smoothed_velocity: Vec3,
    /// What hit breakable brushes in the last physics step.
    knocks: Vec<Knock>,
}

#[derive(Clone, Copy)]
struct Listed {
    id: usize,
    touch: bool,
    pressure: bool,
}

struct Knock {
    body: RigidBodyHandle,
    hit: Inflictor,
}

fn listed(id: usize, entity: &Entity) -> Option<Listed> {
    let (touch, pressure) = match entity.class() {
        class if is_breakable_brush(class) && !trigger_only(entity) => {
            (BRUSH_TOUCH, BRUSH_PRESSURE)
        }
        class if crate::brush_solidity::is_breakable_prop(class) => (PROP_TOUCH, PROP_PRESSURE),
        _ => return None,
    };
    let has = |flag| flags(entity) & flag != 0;
    (has(touch) || has(pressure)).then(|| Listed {
        id,
        touch: has(touch),
        pressure: has(pressure),
    })
}

impl Scene {
    /// Breaks what the player ran into or stands on.
    pub fn touch_breakables(&mut self, world: &World, physics: &Physics, player: &Player) {
        let contact = &mut self.breakables.contact;
        contact.smoothed_velocity =
            contact.smoothed_velocity * SMOOTHING + player.velocity * (1. - SMOOTHING);
        if contact.listed.0 != world.entities.len() {
            let entities = world.entities.iter().enumerate();
            let list = entities.filter_map(|(id, e)| listed(id, e)).collect();
            contact.listed = (world.entities.len(), list);
        }
        if player.dead || contact.listed.1.is_empty() {
            return;
        }
        let damage = contact.smoothed_velocity.length() * 0.01;
        let height = if player.crouched { 36. } else { 72. };
        let feet = player.feet;
        for i in 0..self.breakables.contact.listed.1.len() {
            let Listed {
                id,
                touch,
                pressure,
            } = self.breakables.contact.listed.1[i];
            let there = self.states.get(id).is_some_and(|s| s.collides());
            if !there || self.breakables.contact.done.contains(&id) || self.breakables.breaking(id)
            {
                continue;
            }
            let around = Vec3::new(16. + REACH, 16. + REACH, REACH);
            let hull = (feet - around, feet + around + Vec3::Z * height);
            if touch && physics.entity_overlaps(id, hull) {
                self.run_into(world, id, damage, feet);
            }
            let side = 16. - REACH;
            let under = (
                feet - Vec3::new(side, side, 2.),
                feet + Vec3::new(side, side, 0.),
            );
            if pressure && player.grounded && physics.entity_overlaps(id, under) {
                // Die / BreakThink after PressureDelay, the player its breaker.
                let delay = f64::from(number(&world.entities[id], "PressureDelay", 0.).max(0.));
                self.send_delayed(id, "Break", "", delay);
                self.breakables.contact.done.insert(id);
            }
        }
    }

    /// The speed's hundredth breaks what has no more health than that, even what other damage
    /// cannot hurt, and a quarter of it hurts the player.
    fn run_into(&mut self, world: &World, id: usize, damage: f32, feet: Vec3) {
        let (health, player) = (self.breakable_health(world, id), usize::MAX);
        if damage < health {
            return;
        }
        if is_breakable_brush(world.entities[id].class()) {
            self.breakables.contact.done.insert(id);
            self.set_breakable_health(world, id, (health - damage).trunc(), player);
        } else {
            self.break_entity(world, id, player, Attacker::Player);
            self.report_health(world, id, 0., player);
        }
        let hurt = DamageInfo::new(damage / 4., DMG_SLASH, feet);
        self.player_damage.push(hurt);
    }

    /// m_impactEnergyScale of a brush: 0 or no key is 1; an input or AddOutput sets it as it is.
    fn brush_energy_scale(&self, id: usize, entity: &Entity) -> f32 {
        let key = (id, "physdamagescale".to_string());
        match self.keyvalue_overrides.get(&key) {
            Some(set) => set.trim().parse().unwrap_or(0.),
            None => match number(entity, "physdamagescale", 0.) {
                0. => 1.,
                scale => scale,
            },
        }
    }

    /// The mass of a fixed brush after any SetMass inputs or damaging glass impacts.
    fn brush_mass(&self, world: &World, id: usize) -> Option<f32> {
        let set = self.breakables.masses.get(&id).copied();
        set.or_else(|| {
            let model = world.entities[id].get("model")?.strip_prefix('*')?;
            let solid = world.brush_model_physics.get(&model.parse().ok()?)?;
            Some(solid.mass)
        })
    }
}

/// Queues the damage of the last step's physics hits on breakable brushes, for the next tick
/// like all impact damage. An object the player holds does none, except to a brush that breaks
/// at the first hit.
pub fn queue_brush_damage(
    physics: &Physics,
    world: &World,
    scene: &mut Scene,
    held: &dyn Fn(usize) -> bool,
) {
    let knocks = &mut scene.breakables.contact.knocks;
    let mut prior = if physics.pane_strikes().is_empty() {
        knocks.clear();
        Vec::new()
    } else {
        std::mem::take(knocks)
    };
    let fresh = physics
        .resolved_collisions
        .iter()
        .map(|event| (event, false));
    let continued = physics.pane_strikes().iter().map(|event| (event, true));
    for (event, continued) in fresh.chain(continued) {
        for side in 0..2 {
            let id = event.entities[side];
            let brush = id.filter(|&id| {
                let class = world.entities.get(id).map_or("", |e| e.class());
                is_breakable_brush(class) && scene.states.get(id).is_some_and(|s| !s.killed)
            });
            if let Some(id) = brush.filter(|_| event.entities[1 - side] != id) {
                hit_brush(
                    physics,
                    world,
                    scene,
                    (id, event, side),
                    held,
                    continued.then_some(&mut prior),
                );
            }
        }
    }
}

fn hit_brush(
    physics: &Physics,
    world: &World,
    scene: &mut Scene,
    (id, event, side): (usize, &PhysicsCollision, usize),
    held: &dyn Fn(usize) -> bool,
    prior: Option<&mut Vec<Knock>>,
) {
    let (entity, other) = (&world.entities[id], 1 - side);
    let Some(health) = damageable_health(world, scene, id) else {
        return;
    };
    let own = event.masses[side];
    let mass = match own > 0. {
        true => own,
        false => scene.brush_mass(world, id).unwrap_or(0.),
    };
    let held = |side: usize| event.entities[side].is_some_and(held);
    let amount = if flags(entity) & BRUSH_FIRST_HIT != 0 {
        health + 1.
    } else if flags(entity) & BRUSH_NO_IMPACTS != 0
        || held(other)
        || (held(side) && event.masses[other] <= 0.)
    {
        0.
    } else {
        let data = brush_prop_data(world, entity);
        let table = table_named(data.and_then(|d| d.damage_table.as_deref()));
        let impactor = |side: usize, mass: f32| Impactor {
            mass,
            pre: event.pre_velocities[side],
            post: event.post_velocities[side],
            angular: None,
        };
        let scale = scene.brush_energy_scale(id, entity);
        let hitting = impactor(other, event.masses[other]);
        prop_damage(table, mass, scale, impactor(side, mass), hitting)
    };
    if amount <= 0. {
        return;
    }
    // Glass changes mass after calculating the damage, even if the pane survives.
    // A fixed brush has no body to remember that change for the next impact.
    let glass = brush_material(entity) == super::GLASS;
    let brush_mass = if glass { 2. } else { mass.max(1.) };
    if glass && own <= 0. && mass != brush_mass && physics.object_body(id).is_none() {
        scene.breakables.masses.insert(id, brush_mass);
    }
    let body = physics
        .colliders
        .get(event.colliders[other])
        .and_then(|c| c.parent());
    if let (Some(body), Some(hit)) = (body, Inflictor::of(world, event, side, brush_mass)) {
        // Retail queues the corners' damage before restoring the throw. Retain the
        // first damaging hit's motion only for a second strike on the same pane.
        let first = prior.and_then(|knocks| {
            let i = knocks
                .iter()
                .position(|k| k.body == body && k.hit.target == id)?;
            Some(knocks.swap_remove(i))
        });
        scene
            .breakables
            .contact
            .knocks
            .push(first.unwrap_or(Knock { body, hit }));
    }
    scene.entity_damage.push(Damage {
        target: DamageTarget::Entity(id),
        amount,
        kind: DMG_CRUSH,
        dissolve: false,
        direction: event.pre_velocities[other].normalize_or_zero(),
        origin: event.origins[other],
        attacker: event.entities[other].map_or(Attacker::None, Attacker::Entity),
    });
}

/// CCollisionEvent::RestoreDamageInflictorState (physics.cpp): what broke the brush gets back
/// a share of its incoming velocity and spin, based on the heaviest brush it damaged.
pub(super) fn pass_through(scene: &mut Scene, physics: &mut Physics, brush: usize) {
    let knocks = &mut scene.breakables.contact.knocks;
    while let Some(i) = knocks.iter().position(|k| k.hit.target == brush) {
        let body = knocks[i].body;
        let of_body = knocks.iter().filter(|k| k.body == body);
        let brush_mass = of_body.map(|k| k.hit.target_mass).fold(0., f32::max);
        knocks[i].hit.restore(physics, brush_mass);
        knocks.retain(|k| k.body != body);
    }
}

#[cfg(test)]
mod tests;
