//! Triggers and touches: soundscapes, trigger_hurt, filters and player containment.

use super::{number, HurtState, Scene, PLAYER};
use crate::object_orders::Order;
use crate::trains::{BodyPush, Teleport};
use glam::Vec3;
use modkit_core::{parse_vec3, BrushModel, Entity, World};
use std::collections::BTreeMap;

/// Repeating looping soundscript cues played on the player inside `trigger_waterydeath`.
pub const WATERY_DEATH_SOUNDS: [&str; 2] =
    ["coast.leech_bites_loop", "coast.leech_water_churn_loop"];

const WD_KILLTIME_NEXT_BITE: f64 = 0.3;
const WD_PAINVALUE_STEP: f32 = 2.0;
const WD_MAX_DAMAGE: f32 = 15.0;

#[derive(Clone, Debug, Default)]
pub(super) struct WateryDeathState {
    kill_times: BTreeMap<usize, f64>,
    pain_value: f32,
    player_sounds_active: bool,
}

fn parse_bool_key(e: &Entity, key: &str) -> bool {
    e.get(key).is_some_and(|v| {
        let trimmed = v.trim();
        trimmed == "1"
            || trimmed.eq_ignore_ascii_case("yes")
            || trimmed.eq_ignore_ascii_case("true")
    })
}

fn parse_angles(e: &Entity, key: &str) -> Vec3 {
    parse_vec3(e.get(key).unwrap_or("0 0 0")).unwrap_or(Vec3::ZERO)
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
        if player {
            self.player_damage
                .push(crate::player_damage::DamageInfo::new(
                    amount,
                    kind,
                    self.states[id].origin,
                ));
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

    /// SDK CTriggerPush: pushes overlapping player/VPhysics objects along `pushdir` rotated by
    /// entity orientation; SF_TRIG_PUSH_ONCE (0x80) applies an instant impulse and removes itself.
    pub(super) fn trigger_push(&mut self, world: &World, id: usize) {
        let e = self.ent(world, id);
        let flags = number(e, "spawnflags", 1.) as u32;
        let raw_speed = number(e, "speed", 100.);
        let speed = if raw_speed == 0. { 100. } else { raw_speed };
        let spawn_dir = crate::physics::angles(parse_angles(e, "pushdir")) * Vec3::X;
        let spawn_rot = crate::physics::angles(parse_angles(e, "angles"));
        let dir =
            (self.states[id].rotation * spawn_rot.conjugate() * spawn_dir).normalize_or_zero();
        let push = dir * speed;
        let once = flags & 0x80 != 0;
        let affect_ladder = flags & 0x100 != 0;
        let touchers = self.states[id].touchers.clone();
        for other in touchers {
            if other == PLAYER {
                if once {
                    self.trains.player_push_impulse += push;
                } else {
                    self.trains.player_push_base += push;
                    if affect_ladder {
                        self.trains.player_push_ladder = true;
                    }
                }
            } else if !self.states[other].killed && self.states[other].parent.is_none() {
                self.trains.body_impulses.push(BodyPush {
                    id: other,
                    velocity: push,
                    impulse: once,
                });
            }
        }
        if once {
            self.remove_entity(id);
            self.states[id].touchers.clear();
        }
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
        let dest_angles = parse_angles(self.ent(world, dest_id), "angles");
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

    /// SDK CTriggerRemove: removes touching non-player entities and fires OnRemove.
    pub(super) fn trigger_remove(&mut self, _world: &World, id: usize) {
        let touchers = self.states[id].touchers.clone();
        for other in touchers {
            if other != PLAYER && !self.states[other].killed {
                self.remove_entity(other);
                self.fire(id, "OnRemove", other);
            }
        }
        let mut touchers = std::mem::take(&mut self.states[id].touchers);
        touchers
            .retain(|&other| other == PLAYER || self.states.get(other).is_some_and(|s| !s.killed));
        self.states[id].touchers = touchers;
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

    fn emit_watery_death_sounds(&mut self, id: usize, op: crate::sounds::PatchOp) {
        for cue in WATERY_DEATH_SOUNDS {
            self.sounds
                .push(crate::sounds::SoundRequest::patch(cue, id as u64, op));
        }
    }

    /// SDK CTriggerWateryDeath: plays leech loops on player entry/exit and deals escalating
    /// self-inflicted DMG_GENERIC bites every 0.3 s (2 -> 15 for player, 15 for others).
    pub(super) fn trigger_waterydeath(
        &mut self,
        _world: &World,
        id: usize,
        enabled: bool,
        entered: &[usize],
        left: &[usize],
    ) {
        let mut state = self.watery_death.remove(&id).unwrap_or_default();
        for &other in left {
            state.kill_times.remove(&other);
            if other == PLAYER && state.player_sounds_active {
                state.player_sounds_active = false;
                self.emit_watery_death_sounds(id, crate::sounds::PatchOp::FadeOut { seconds: 0.5 });
            }
        }
        if self.player_dead && state.player_sounds_active {
            state.player_sounds_active = false;
            state.kill_times.remove(&PLAYER);
            self.emit_watery_death_sounds(id, crate::sounds::PatchOp::FadeOut { seconds: 0.5 });
        }
        if enabled {
            for &other in entered {
                state.pain_value = 0.;
                state
                    .kill_times
                    .insert(other, self.time + WD_KILLTIME_NEXT_BITE);
                if other == PLAYER && !self.player_dead && !state.player_sounds_active {
                    state.player_sounds_active = true;
                    self.emit_watery_death_sounds(
                        id,
                        crate::sounds::PatchOp::Play {
                            volume: 1.0,
                            pitch: 100.0,
                        },
                    );
                }
            }
            let touchers = self.states[id].touchers.clone();
            for other in touchers {
                let alive = if other == PLAYER {
                    !self.player_dead
                } else {
                    self.states.get(other).is_some_and(|s| !s.killed)
                };
                if !alive {
                    continue;
                }
                if state
                    .kill_times
                    .get(&other)
                    .is_some_and(|&kill_time| self.time >= kill_time - 1e-6)
                {
                    if other == PLAYER {
                        state.pain_value =
                            (state.pain_value + WD_PAINVALUE_STEP).min(WD_MAX_DAMAGE);
                        self.player_damage
                            .push(crate::player_damage::DamageInfo::self_generic(
                                state.pain_value,
                                self.player_feet,
                            ));
                    } else {
                        let direction = (self.states[other].origin - self.states[id].origin)
                            .normalize_or_zero();
                        self.entity_damage.push(crate::projectiles::Damage {
                            target: crate::projectiles::DamageTarget::Entity(other),
                            amount: WD_MAX_DAMAGE,
                            kind: crate::player_damage::DMG_GENERIC,
                            dissolve: false,
                            direction,
                            origin: self.states[other].origin,
                            attacker: crate::projectiles::Attacker::None,
                        });
                    }
                    state
                        .kill_times
                        .insert(other, self.time + WD_KILLTIME_NEXT_BITE);
                }
            }
        }
        if !state.kill_times.is_empty() || state.player_sounds_active {
            self.watery_death.insert(id, state);
        }
    }

    pub(super) fn cleanup_hazard_trigger(&mut self, id: usize) {
        self.weapon_strip_holders.remove(&id);
        if let Some(state) = self.watery_death.remove(&id) {
            if state.player_sounds_active {
                self.emit_watery_death_sounds(id, crate::sounds::PatchOp::FadeOut { seconds: 0.5 });
            }
        }
    }
}
