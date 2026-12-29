//! point_hurt (SDK pointhurt.cpp CPointHurt): hurts whom its `DamageTarget` names, once or every
//! `DamageDelay` seconds. (Every one of the campaign names a target; the blast around a hurt
//! point without one is not modeled.)

use super::{glob, inputs::Delivery, number, Scene, PLAYER};
use modkit_core::World;
use std::collections::BTreeMap;

/// SF_PHURT_START_ON.
const START_ON: u32 = 1;

/// The points that are on, and when each one hurts next.
#[derive(Clone, Debug, Default)]
pub struct HurtPoints {
    read: bool,
    next: BTreeMap<usize, f64>,
}

/// TurnOn, TurnOff, Toggle and Hurt.
pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    let (id, now) = (d.id, scene.time);
    let points = &mut scene.parts.hurt_points.next;
    match d.input {
        "turnon" => _ = points.insert(id, now + 0.1),
        "turnoff" => _ = points.remove(&id),
        "toggle" => {
            if points.remove(&id).is_none() {
                points.insert(id, now);
            }
        }
        "hurt" => scene.hurt_from_point(d.world, id),
        _ => return false,
    }
    true
}

impl Scene {
    /// CPointHurt::HurtThink of the points that are due.
    pub(super) fn think_hurt_points(&mut self, world: &World) {
        let points = &mut self.parts.hurt_points;
        if !std::mem::replace(&mut points.read, true) {
            let on = |e: &modkit_core::Entity| {
                e.class() == "point_hurt" && number(e, "spawnflags", 0.) as u32 & START_ON != 0
            };
            points.next = (world.entities.iter().enumerate())
                .filter(|(_, e)| on(e))
                .map(|(id, _)| (id, self.time + 0.1))
                .collect();
        }
        if points.next.is_empty() {
            return;
        }
        let killed = |id: usize| self.states[id].killed;
        points.next.retain(|&id, _| !killed(id));
        let due = points.next.iter().filter(|(_, &at)| at <= self.time);
        for id in due.map(|(&id, _)| id).collect::<Vec<_>>() {
            let delay = number(self.ent(world, id), "DamageDelay", 0.);
            let delay = if delay > 0. { delay } else { 0.1 };
            (self.parts.hurt_points.next).insert(id, self.time + f64::from(delay));
            self.hurt_from_point(world, id);
        }
    }

    fn hurt_from_point(&mut self, world: &World, id: usize) {
        let e = self.ent(world, id);
        let amount = number(e, "Damage", 0.);
        let amount = if amount > 0. { amount } else { 2. };
        let kind = number(e, "DamageType", 0.) as u32;
        let name = e.get("DamageTarget").unwrap_or("").trim().to_lowercase();
        if name == "!player" {
            self.damage_from(id, PLAYER, amount, kind);
            return;
        }
        let named = |n: &usize| {
            let own = self.ent(world, *n).get("targetname").unwrap_or("");
            !self.states[*n].killed && !own.is_empty() && glob(&name, &own.to_lowercase())
        };
        for target in (0..self.states.len()).filter(named).collect::<Vec<_>>() {
            self.damage_from(id, target, amount, kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectiles::DamageTarget;
    use glam::Vec3;
    use modkit_core::Entity;

    #[test]
    fn a_hurt_point_strikes_whom_it_names_once_or_again_and_again() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "point_hurt"),
                    ("targetname", "killplayer"),
                    ("DamageTarget", "!player"),
                    ("Damage", "200"),
                    ("DamageType", "32"),
                ]),
                entity(&[
                    ("classname", "point_hurt"),
                    ("targetname", "wound"),
                    ("DamageTarget", "barney*"),
                    ("Damage", "5"),
                    ("DamageDelay", "1"),
                ]),
                entity(&[
                    ("classname", "npc_barney"),
                    ("targetname", "barney_1"),
                    ("damagefilter", "wounds_only"),
                ]),
                entity(&[
                    ("classname", "filter_activator_name"),
                    ("targetname", "wounds_only"),
                    ("filtername", "wound"),
                ]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let mut ran = 0.;
        let mut run = |scene: &mut Scene, seconds: f32| {
            for _ in 0..(seconds / 0.015).round() as usize {
                scene.tick(&world, Vec3::ZERO, 0.015);
            }
            ran += seconds;
        };
        run(&mut scene, 1.);
        assert!(scene.player_damage.is_empty() && scene.entity_damage.is_empty());
        scene.send_named("killplayer", "Hurt", "", 0.);
        scene.send_named("wound", "TurnOn", "", 0.);
        run(&mut scene, 2.5);
        let hit = &scene.player_damage[0];
        assert_eq!((hit.amount, hit.kind), (200., 32));
        assert_eq!(scene.player_damage.len(), 1);
        let wounds = &scene.entity_damage;
        assert_eq!(wounds.len(), 3, "after 0.1, 1.1 and 2.1 s");
        assert!(matches!(wounds[0].target, DamageTarget::Entity(2)));
        let by = wounds[0].attacker;
        assert!(scene.passes_damage_filter(&world, 2, by, 0));
        scene.send_named("wound", "TurnOff", "", 0.);
        run(&mut scene, 2.);
        assert_eq!(scene.entity_damage.len(), 3);
    }
}
