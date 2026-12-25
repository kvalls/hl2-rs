//! Triggers and touches: soundscapes, trigger_hurt, filters and player containment.

use super::{number, HurtState, Scene, PLAYER};
use crate::object_orders::Order;
use crate::trains::Teleport;
use glam::Vec3;
use modkit_core::{BrushModel, Entity, World};

/// SF_TELEPORT_PRESERVE_ANGLES.
const PRESERVE_ANGLES: u32 = 0x20;

/// The brush model `e` is made of.
pub(crate) fn brush_model_of<'a>(world: &'a World, e: &Entity) -> Option<&'a BrushModel> {
    let id = e.get("model")?.strip_prefix('*')?.parse::<usize>().ok()?;
    world.brush_models.iter().find(|m| m.id == id)
}

impl Scene {
    /// SDK FrameUpdatePostEntityThink soundscape pass for the player's ear (eye) position,
    /// after player movement; a newly active env_soundscape fires OnPlay.
    pub fn update_soundscape(&mut self, world: &World, ear: Vec3) {
        let states = &self.states;
        let enabled = |id: usize| states.get(id).is_some_and(|s| s.enabled && !s.killed);
        if let Some(id) = self.soundscape.update(world, ear, enabled) {
            self.fire(id, "OnPlay", id);
        }
    }

    /// SDK CTriggerHurt: Touch schedules HurtThink at once; HurtAllTouchers deals
    /// damage x 0.5 to every toucher that passes the filters every 0.5 s while it hurts
    /// anyone (damagemodel 1 doubles up to damagecap and forgives after 3 s without a
    /// hit); EndTouch deals damage x 0.5 to a toucher the last think did not hurt.
    pub(super) fn trigger_hurt(&mut self, world: &World, id: usize, touching: Vec<usize>) {
        let e = self.ent(world, id);
        let base = number(e, "damage", 0.);
        let cap = number(e, "damagecap", 20.);
        let doubling = number(e, "damagemodel", 0.) as u32 == 1;
        let time = self.time;
        let mut hurt = self.hurt.remove(&id).unwrap_or(HurtState {
            damage: base,
            next: None,
            reset_at: 0.,
            hurt: Vec::new(),
            touching: Vec::new(),
        });
        if !touching.is_empty() && hurt.next.is_none() {
            hurt.next = Some(time);
        }
        if hurt.next.is_some_and(|next| time >= next) {
            hurt.hurt.clear();
            let amount = hurt.damage * 0.5;
            let mut count = 0;
            for &target in &touching {
                if self.hurt_entity(world, id, target, amount) {
                    hurt.hurt.push(target);
                    count += 1;
                }
            }
            if doubling {
                if count == 0 {
                    if time > hurt.reset_at {
                        hurt.damage = base;
                    }
                } else {
                    hurt.damage = (hurt.damage * 2.).min(cap);
                    hurt.reset_at = time + 3.;
                }
            }
            hurt.next = (count > 0).then_some(time + 0.5);
        }
        for target in std::mem::take(&mut hurt.touching) {
            if !touching.contains(&target)
                && !hurt.hurt.contains(&target)
                && self.hurt_entity(world, id, target, hurt.damage * 0.5)
            {
                hurt.hurt.push(target);
            }
        }
        hurt.touching = touching;
        self.hurt.insert(id, hurt);
    }

    /// CTriggerHurt::HurtEntity: filters and m_takedamage, then TakeDamage (negative
    /// damage heals); the damage comes from the trigger's origin. OnHurtPlayer/OnHurt.
    fn hurt_entity(&mut self, world: &World, id: usize, target: usize, amount: f32) -> bool {
        let e = self.ent(world, id);
        let flags = number(e, "spawnflags", 0.) as u32;
        let kind = number(e, "damagetype", 0.) as u32;
        let player = target == PLAYER;
        let passes = flags & 0x40 != 0 || flags & if player { 1 } else { 2 } != 0;
        let alive = if player {
            !self.player_dead
        } else {
            self.states.get(target).is_some_and(|s| !s.killed)
        };
        if !passes || !alive {
            return false;
        }
        if player {
            self.player_damage.push(crate::player_damage::DamageInfo {
                amount,
                kind,
                inflictor: self.states[id].origin,
            });
            self.fire(id, "OnHurtPlayer", usize::MAX);
        } else {
            self.entity_damage.push(crate::projectiles::Damage {
                target: crate::projectiles::DamageTarget::Entity(target),
                amount,
                kind,
                dissolve: false,
                direction: Vec3::ZERO,
                origin: self.states[id].origin,
                attacker: crate::projectiles::Attacker::None,
            });
            self.fire(id, "OnHurt", target);
        }
        true
    }

    /// CTriggerTeleport::Touch: whoever touches it goes to its `target`, or as far from there as
    /// they were from its `landmark`. They keep their speed, and without a landmark they face
    /// the way the target does (@OrbitalMan built this trigger in PR #5 first).
    pub(super) fn trigger_teleport(&mut self, world: &World, id: usize) {
        let e = self.ent(world, id);
        let named = |key: &str| {
            let name = e.get(key).map(str::trim).filter(|n| !n.is_empty())?;
            (0..self.states.len()).find(|&n| {
                let other = self.ent(world, n).get("targetname");
                !self.states[n].killed && other.is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
        };
        let Some(target) = named("target") else {
            return;
        };
        let to = self.states[target].origin;
        let landmark = named("landmark").map(|n| self.states[n].origin);
        let turns = landmark.is_none() && number(e, "spawnflags", 1.) as u32 & PRESERVE_ANGLES == 0;
        let rotation = turns.then_some(self.states[target].rotation);
        let angles = self.ent(world, target).get("angles");
        let angles = angles.and_then(modkit_core::parse_vec3).unwrap_or_default();
        for other in self.states[id].touchers.clone() {
            let from = match other {
                PLAYER => self.player_feet,
                _ => self.states[other].origin,
            };
            let origin = to + landmark.map_or(Vec3::ZERO, |landmark| from - landmark);
            if other == PLAYER {
                self.trains.teleport = Some(Teleport {
                    feet: origin,
                    angles: turns.then_some(angles),
                });
                continue;
            }
            self.states[other].origin = origin;
            if let Some(rotation) = rotation {
                self.states[other].rotation = rotation;
            }
            let order = Order::Move { origin, rotation };
            self.trains.object_orders.push((other, order));
        }
    }

    /// CBaseFilter::PassesFilter for a trigger's filter entity: filter_activator_name
    /// (targetname) and filter_activator_class (classname), with Negated; other filter
    /// classes (filter_multi, ...) pass, not modeled. `other` usize::MAX is the player.
    pub(super) fn passes_filter(&self, world: &World, filter: &str, other: usize) -> bool {
        let Some((_, f)) = world.entities.iter().enumerate().find(|(i, x)| {
            !self.states[*i].killed
                && x.class().starts_with("filter_")
                && x.get("targetname")
                    .is_some_and(|n| n.eq_ignore_ascii_case(filter))
        }) else {
            return true;
        };
        // FIELD_BOOLEAN: atoi, so Hammer's "Allow entities that match criteria" is 0.
        let negated = f
            .get("Negated")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .unwrap_or(0)
            != 0;
        let (name, class) = if other == usize::MAX {
            ("", "player")
        } else {
            let o = self.ent(world, other);
            (o.get("targetname").unwrap_or(""), o.class())
        };
        let matched = match f.class() {
            "filter_activator_name" => f
                .get("filtername")
                .is_some_and(|n| !n.is_empty() && n.eq_ignore_ascii_case(name)),
            "filter_activator_class" => {
                let wanted = f.get("filterclass").unwrap_or("");
                // The sensor under a chopper is no entity of its own here: the chopper sets off
                // the triggers that tell it where to drop its bombs.
                wanted.eq_ignore_ascii_case(class)
                    || wanted == "npc_helicoptersensor" && class == "npc_helicopter"
            }
            _ => return true,
        };
        matched != negated
    }

    pub(super) fn player_inside(&self, world: &World, id: usize, feet: Vec3) -> bool {
        self.touches(world, id, feet + Vec3::Z * 36., Vec3::new(16., 16., 36.))
    }

    pub(crate) fn brush_model<'a>(&self, world: &'a World, id: usize) -> Option<&'a BrushModel> {
        brush_model_of(world, self.ent(world, id))
    }

    /// A box (center, half extents) overlapping the entity's brush model.
    pub(super) fn touches(&self, world: &World, id: usize, center: Vec3, half: Vec3) -> bool {
        let Some(model) = self.brush_model(world, id) else {
            return false;
        };
        let state = &self.states[id];
        model.brushes.iter().any(|b| {
            !b.planes.is_empty()
                && b.planes.iter().all(|p| {
                    let normal = state.rotation * p.normal;
                    normal.dot(center - state.origin) <= p.distance + normal.abs().dot(half)
                })
        })
    }
}
