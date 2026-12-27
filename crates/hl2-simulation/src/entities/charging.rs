//! A vortigaunt charges the player's suit when the map asks for it (Source SDK
//! `npc_vortigaunt_episodic.cpp`: SCHED_VORTIGAUNT_HEAL, MaintainHealSchedule and
//! CVortigauntChargeToken): he turns to the player, raises his hand, holds it up while the charges
//! fly over, and tells the map when he is done. Not done: charging on his own whenever
//! `EnableArmorRecharge` allows it, and walking up to a player who is far away.

use super::{angle_diff, clamp_yaw, Scene};
use crate::gameplay::Inventory;
use crate::gestures::GestureUpdate;
use crate::pcf_runtime::{Playing, CHARGE_TOKEN, HAND_GLOW};
use crate::sounds::{PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::World;
use source_assets::scenes::ChoreoScene;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The events of the installed gesture, as parts of it: AE_VORTIGAUNT_HEAL_STARTGLOW,
/// AE_VORTIGAUNT_HEAL_STARTSOUND, and AE_VORTIGAUNT_HEAL_PAUSE, where he holds it.
const GLOWS_AT: f32 = 0.153;
const SOUND_AT: f32 = 0.182;
const HOLDS_AT: f32 = 0.518;
const GESTURE: &str = "ACT_VORTIGAUNT_HEAL";
const LOOP: &str = "NPC_Vortigaunt.StartHealLoop";
const FILLS: &str = "NPC_Vortigaunt.SuitOn";
/// What is heard of it.
pub const SOUNDS: [&str; 2] = [LOOP, FILLS];
/// sk_vortigaunt_armor_charge and sk_vortigaunt_armor_charge_per_token.
const FULL: f32 = 30.;
const PER_CHARGE: f32 = 5.;
/// VTOKEN_MAX_SPEED, also what it gains in a second, and VORTIGAUNT_CURE_LIFESPAN.
const FLIES: f32 = 320.;
const LASTS: f64 = 8.;
/// VORTIGAUNT_RIGHT_CLAW: the charges start there, and its glow sits a little off it (StartHandGlow).
const CLAW: &str = "rightclaw";
const GLOW: Vec3 = Vec3::new(8., 4., 0.);
/// FadeAndDie of both: they emit no more, and are gone two seconds later.
const FADES: f64 = 2.;
/// Particle system keys above every entity's: a hand's by entity, a charge's by its number.
const HANDS: usize = 1 << 24;
const CHARGES: usize = 1 << 25;

/// Who charges, and what is in the air.
#[derive(Clone, Debug, Default)]
pub struct Charging {
    healers: BTreeMap<usize, Healer>,
    charges: Vec<Charge>,
    /// How many were ever sent; a charge's number.
    sent: usize,
    glows: BTreeMap<usize, Glow>,
    /// EnableArmorRecharge and DisableArmorRecharge, over the entity's own key.
    allowed: BTreeMap<usize, bool>,
}

#[derive(Clone, Debug)]
struct Healer {
    /// How far his gesture is, 0 to 1.
    cycle: f32,
    seconds: f32,
    gesture: Arc<ChoreoScene>,
    /// How many charges are still to come; `None` until he holds his hand up.
    left: Option<i32>,
    next: f64,
    done: bool,
}

#[derive(Clone, Debug)]
struct Charge {
    owner: usize,
    number: usize,
    at: Vec3,
    speed: f32,
    until: f64,
    /// It arrived: it goes out at this distance from the player's middle, and moves with him.
    arrived: Option<Vec3>,
}

/// The light of a hand, and when it is gone once it goes out.
#[derive(Clone, Debug)]
struct Glow {
    at: Vec3,
    gone: Option<f64>,
}

/// The player as far as a charge cares.
pub struct Suit<'a> {
    pub feet: Vec3,
    pub crouched: bool,
    pub inventory: &'a mut Inventory,
}

impl Suit<'_> {
    fn center(&self) -> Vec3 {
        self.feet + Vec3::Z * if self.crouched { 18. } else { 36. }
    }

    fn touches(&self, at: Vec3) -> bool {
        let half = Vec3::new(17., 17., self.center().z - self.feet.z + 1.);
        (at - self.center()).abs().cmple(half).all()
    }
}

impl Scene {
    /// The charges in the air and the glowing hands, as particle systems.
    pub fn charging_looks(&self) -> impl Iterator<Item = Playing<'_>> + '_ {
        let Charging { charges, glows, .. } = &self.parts.charging;
        let flying = charges.iter().map(|c| {
            let out = c.arrived.is_some() || self.time >= c.until;
            Playing::at(CHARGES + c.number, CHARGE_TOKEN, c.at, out)
        });
        flying.chain(
            (glows.iter()).map(|(&id, glow)| {
                Playing::at(HANDS + id, HAND_GLOW, glow.at, glow.gone.is_some())
            }),
        )
    }

    /// Where his claw is, `off` it; before his model is there, in front of him.
    fn claw(&self, world: &World, id: usize, off: Vec3) -> Vec3 {
        let state = &self.states[id];
        let guess = || state.origin + state.rotation * Vec3::new(20., -10., 50.);
        self.attachment_frames(world, id, &[CLAW])[0]
            .map_or_else(guess, |f| f.transform_point3(off))
    }

    /// StartHandGlow and EndHandGlow; the light stays on his hand while it goes out.
    fn glow(&mut self, world: &World, glows: &mut BTreeMap<usize, Glow>, lit: &[usize]) {
        for &id in lit {
            let at = Vec3::ZERO;
            glows.entry(id).or_insert(Glow { at, gone: None }).gone = None;
        }
        let now = self.time;
        glows.retain(|id, glow| {
            if !lit.contains(id) {
                glow.gone.get_or_insert(now + FADES);
            }
            if !self.states[*id].killed {
                glow.at = self.claw(world, *id, GLOW);
            }
            glow.gone.is_none_or(|gone| now < gone)
        });
    }

    /// ChargeTarget. Whoever is no player has no suit to fill; he is done at once then.
    pub(super) fn charge_target(&mut self, world: &World, id: usize, target: &str) {
        let Some(gesture) = self.healing_gesture(world, id) else {
            self.unsupported_input("npc_vortigaunt", "ChargeTarget:no gesture");
            return;
        };
        if target.eq_ignore_ascii_case("!player") {
            self.parts.charging.healers.insert(id, gesture);
        } else {
            self.fire(id, "OnFinishedChargingTarget", id);
        }
    }

    pub(super) fn allow_recharge(&mut self, id: usize, allowed: bool) {
        self.parts.charging.allowed.insert(id, allowed);
    }

    fn healing_gesture(&mut self, world: &World, id: usize) -> Option<Healer> {
        let instance = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))?;
        let rig = world.rigs.get(&instance.asset_key())?;
        let sequence = rig.lookup_sequence(GESTURE, None, |_| 0)?;
        Some(Healer {
            cycle: 0.,
            seconds: rig.clips.get(sequence)?.duration().max(0.1),
            gesture: Arc::new(ChoreoScene::of_gesture(sequence)),
            left: None,
            next: 0.,
            done: false,
        })
    }

    /// One tick of everybody who charges, and of what they sent.
    pub fn charge_suits(&mut self, world: &World, mut suit: Suit, dt: f32) {
        let mut charging = std::mem::take(&mut self.parts.charging);
        let allowed = std::mem::take(&mut charging.allowed);
        let may = |id: usize| {
            let own = || world.entities[id].get("ArmorRechargeEnabled") != Some("0");
            allowed.get(&id).copied().unwrap_or_else(own)
        };
        let mut lit = Vec::new();
        charging.healers.retain(|&id, healer| {
            if self.states[id].killed {
                self.stop_healing(id);
                return false;
            }
            // Without the leave he waits; his gesture starts once he faces the player.
            if healer.cycle == 0. && !(may(id) && self.turn_to(id, suit.feet, dt)) {
                return true;
            }
            if self.heal(id, healer, suit.inventory.armor, dt) {
                charging.sent += 1;
                // From his right claw, held out in front of him.
                charging.charges.push(Charge {
                    owner: id,
                    number: charging.sent,
                    at: self.claw(world, id, Vec3::ZERO),
                    speed: 0.,
                    until: self.time + LASTS,
                    arrived: None,
                });
            }
            if healer.cycle >= GLOWS_AT && !healer.done {
                lit.push(id);
            }
            if healer.cycle >= 1. {
                self.gestures.release(id, None, false);
            }
            healer.cycle < 1.
        });
        charging.allowed = allowed;
        charging
            .charges
            .retain_mut(|charge| self.fly(charge, &mut suit, dt));
        self.glow(world, &mut charging.glows, &lit);
        self.parts.charging = charging;
    }

    /// TASK_FACE_PLAYER; true once he does.
    fn turn_to(&mut self, id: usize, feet: Vec3, dt: f32) -> bool {
        let to = feet - self.states[id].origin;
        let forward = self.states[id].rotation * Vec3::X;
        let now = forward.y.atan2(forward.x).to_degrees();
        let wanted = to.y.atan2(to.x).to_degrees();
        let yaw = clamp_yaw(450. * dt.min(0.2), now, wanted);
        self.states[id].rotation = crate::physics::angles(Vec3::new(0., yaw, 0.));
        angle_diff(wanted, yaw).abs() < 1.
    }

    /// The gesture goes on, or waits while charges leave his hand every half to whole second; true
    /// when one does.
    fn heal(&mut self, id: usize, healer: &mut Healer, armor: f32, dt: f32) -> bool {
        let before = healer.cycle;
        let holds = !healer.done && before + dt / healer.seconds >= HOLDS_AT;
        healer.cycle = if holds {
            HOLDS_AT
        } else {
            before + dt / healer.seconds
        };
        self.gestures.update(GestureUpdate {
            actor: id,
            scene: id,
            event: 0,
            data: &healer.gesture,
            playback: healer.cycle.min(1.),
            weight: 1.,
            priority: 1,
            moving: false,
        });
        if before < SOUND_AT && healer.cycle >= SOUND_AT {
            let (volume, pitch) = (1., 150.);
            self.healing_sound(id, PatchOp::Play { volume, pitch });
        }
        if !holds || self.time < healer.next {
            return false;
        }
        // Even a full suit gets one when the map wants it.
        let left = (healer.left).get_or_insert(((FULL - armor) / PER_CHARGE).ceil().max(1.) as i32);
        if *left <= 0 {
            healer.done = true;
            self.stop_healing(id);
            self.fire(id, "OnFinishedChargingTarget", id);
            return false;
        }
        *left -= 1;
        let pause = 0.5 + 0.5 * f64::from(crate::fire::roll(id, self.time, 3));
        healer.next = self.time + if *left == 0 { 1. } else { pause };
        true
    }

    fn healing_sound(&mut self, id: usize, patch: PatchOp) {
        self.sounds.push(SoundRequest {
            origin: Some(self.states[id].origin + Vec3::Z * 36.),
            emitter: Some(id as u64),
            patch: Some(patch),
            ..LOOP.into()
        });
    }

    fn stop_healing(&mut self, id: usize) {
        self.healing_sound(id, PatchOp::Destroy);
    }

    /// SeekThink and SeekTouch: straight at the player's middle, faster and faster. False once it
    /// went out, two seconds after it arrived or its time was up.
    fn fly(&mut self, charge: &mut Charge, suit: &mut Suit, dt: f32) -> bool {
        if let Some(off) = charge.arrived {
            charge.at = suit.center() + off;
        }
        if charge.arrived.is_some() || self.time >= charge.until {
            return self.time < charge.until + FADES;
        }
        charge.speed = (charge.speed + FLIES * dt).min(FLIES);
        let way = suit.center() - charge.at;
        charge.at += way.normalize_or_zero() * (charge.speed * dt).min(way.length());
        if !suit.touches(charge.at) {
            return true;
        }
        charge.arrived = Some(charge.at - suit.center());
        charge.until = self.time;
        self.sounds.push(SoundRequest {
            origin: Some(charge.at),
            ..FILLS.into()
        });
        let armor = &mut suit.inventory.armor;
        if *armor < FULL {
            let more = (crate::fire::roll(charge.owner, self.time, 5) * 3.).floor() - 1.;
            *armor = (*armor + PER_CHARGE + more).min(FULL);
        }
        true
    }
}

#[cfg(test)]
mod tests;
