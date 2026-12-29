//! Triggers and touches: soundscapes, trigger_hurt, filters and player containment.

use super::{number, HurtState, Scene, PLAYER};
use crate::object_orders::Order;
use crate::trains::Teleport;
use glam::Vec3;
use modkit_core::{parse_vec3, BrushModel, Entity, World};

fn parse_bool_key(e: &Entity, key: &str) -> bool {
    e.get(key).is_some_and(|v| {
        let trimmed = v.trim();
        trimmed == "1"
            || trimmed.eq_ignore_ascii_case("yes")
            || trimmed.eq_ignore_ascii_case("true")
    })
}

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
        self.damage_from(id, target, amount, kind);
        self.fire(id, if player { "OnHurtPlayer" } else { "OnHurt" }, target);
        true
    }

    /// TakeDamage from a trigger_hurt or a point_hurt. It is the attacker itself, whom damage
    /// filters ask for: d3_c17_09's Barney can be hurt by `barney_pointhurt` and nothing else.
    pub(super) fn damage_from(&mut self, id: usize, target: usize, amount: f32, kind: u32) {
        let origin = self.states[id].origin;
        if target == PLAYER {
            let damage = crate::player_damage::DamageInfo::new(amount, kind, origin);
            self.player_damage.push(damage);
            return;
        }
        self.entity_damage.push(crate::projectiles::Damage {
            target: crate::projectiles::DamageTarget::Entity(target),
            amount,
            kind,
            dissolve: false,
            direction: Vec3::ZERO,
            origin,
            attacker: crate::projectiles::Attacker::Entity(id),
        });
    }

    pub(super) fn player_inside(&self, world: &World, id: usize, feet: Vec3) -> bool {
        self.touches(world, id, feet + Vec3::Z * 36., Vec3::new(16., 16., 36.))
    }

    pub(crate) fn brush_model<'a>(&self, world: &'a World, id: usize) -> Option<&'a BrushModel> {
        brush_model_of(world, self.ent(world, id))
    }

    /// `CTriggerHurt::RadiationThink`: notifies the player's Geiger counter of `CalcDistanceFromPoint * 3.0`.
    pub(super) fn trigger_radiation_range(&mut self, world: &World, id: usize) {
        let kind = number(self.ent(world, id), "damagetype", 0.) as u32;
        if kind & crate::player_damage::DMG_RADIATION == 0 {
            return;
        }
        let Some(model) = self.brush_model(world, id) else {
            return;
        };
        let state = &self.states[id];
        let center = self.player_feet + Vec3::Z * 36.;
        let local = state.rotation.inverse() * (center - state.origin);
        let dist = (local - local.clamp(model.mins, model.maxs)).length();
        self.geiger.notify(dist * 3.);
    }

    /// The player's feet from the latest tick.
    pub(crate) fn player_feet(&self) -> Vec3 {
        self.player_feet
    }

    /// A box (center, half extents) overlapping the entity's brush model.
    pub(crate) fn touches(&self, world: &World, id: usize, center: Vec3, half: Vec3) -> bool {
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

    pub(crate) fn named_alive_entity(&self, world: &World, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        world.entities.iter().enumerate().find_map(|(i, ent)| {
            (!self.states[i].killed
                && ent
                    .get("targetname")
                    .is_some_and(|n| n.eq_ignore_ascii_case(name)))
            .then_some(i)
        })
    }

    /// SDK CTriggerTeleport: moves touching entities to `target` (offset from `landmark` if set),
    /// applying destination angles unless landmark is present or SF_TELEPORT_PRESERVE_ANGLES (0x20).
    pub(super) fn trigger_teleport(&mut self, world: &World, id: usize) {
        let e = self.ent(world, id);
        let Some(dest_id) = e
            .get("target")
            .and_then(|t| self.named_alive_entity(world, t.trim()))
        else {
            return;
        };
        let landmark = e
            .get("landmark")
            .and_then(|l| self.named_alive_entity(world, l.trim()));
        let preserve_angles = number(e, "spawnflags", 1.) as u32 & 0x20 != 0;
        let dest_origin = self.states[dest_id].origin;
        let dest_angles = self.ent(world, dest_id).get("angles");
        let dest_angles = dest_angles.and_then(parse_vec3).unwrap_or_default();
        let angles = (landmark.is_none() && !preserve_angles).then_some(dest_angles);
        let landmark_origin = landmark.map(|lm| self.states[lm].origin);
        let touchers = self.states[id].touchers.clone();
        for other in touchers {
            let other_origin = if other == PLAYER {
                self.player_feet
            } else if !self.states[other].killed {
                self.states[other].origin
            } else {
                continue;
            };
            let dest = dest_origin + landmark_origin.map_or(Vec3::ZERO, |lm| other_origin - lm);
            if other == PLAYER {
                self.trains.teleport = Some(Teleport { feet: dest, angles });
            } else {
                let rotation = angles.map(crate::physics::angles);
                self.states[other].origin = dest;
                if let Some(rotation) = rotation {
                    self.states[other].rotation = rotation;
                }
                let origin = dest;
                let order = Order::Move { origin, rotation };
                self.trains.object_orders.push((other, order));
            }
        }
    }

    /// SDK CTriggerGravity: sets player gravity scale while overlapping (0 resets to 1.0).
    pub(super) fn trigger_gravity(&mut self, world: &World, id: usize) {
        if self.states[id].touchers.contains(&PLAYER) {
            let g = number(self.ent(world, id), "gravity", 1.);
            self.trains.player_gravity = Some(if g == 0. { 1. } else { g });
        }
    }

    /// SDK CTriggerWeaponStrip: strips player weapons on entry (keeping suit/ammo unless
    /// KillWeapons isn't involved—here both remove weapons) and blocks weapon pickup until exit.
    pub(super) fn trigger_weapon_strip(
        &mut self,
        world: &World,
        id: usize,
        entered: &[usize],
        left: &[usize],
    ) {
        let kill_weapons = parse_bool_key(self.ent(world, id), "KillWeapons");
        if entered.contains(&PLAYER) {
            if kill_weapons {
                self.strip_weapons = true;
            } else if !self.prevent_weapon_pickup() {
                self.strip_weapons = true;
                self.weapon_strip_holders.insert(id);
            }
        }
        if left.contains(&PLAYER) {
            self.weapon_strip_holders.remove(&id);
        }
    }

    pub(super) fn cleanup_hazard_trigger(&mut self, id: usize) {
        self.weapon_strip_holders.remove(&id);
        self.leeches_gone(id);
    }
}
