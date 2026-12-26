//! prop_vehicle_apc and the npc_apcdriver in it (SDK vehicle_apc.cpp, npc_apcdriver.cpp): the
//! Combine's armored car that stands and shoots. The rules are here; `ai::runtime::apcs` gives
//! them the world's facts and carries out what they order. `missile` flies the rockets.

pub mod missile;
pub mod yard;

use crate::player_damage::{DMG_AIRBOAT, DMG_BLAST};
use crate::projectiles::Attacker;
use glam::{Mat4, Vec3};
use missile::{Hint, Launch, Plan};
use modkit_core::Entity;
use serde::Serialize;
use std::sync::Arc;

pub const CLASS: &str = "prop_vehicle_apc";
pub const DRIVER_CLASS: &str = "npc_apcdriver";
pub const HINT_CLASS: &str = "info_apc_missile_hint";
/// The attachments of its model: where rockets leave, the gun's muzzle, its pivot, and the
/// pivot's frame that turns with the gun.
pub const ATTACHMENTS: [&str; 4] = ["cannon_muzzle", "muzzle", "gun_base", "gun_def"];
pub const FIRE_ROCKET: &str = "PropAPC.FireRocket";
pub const FIRE_GUN: &str = "Weapon_AR2.Single";
pub const LOCKED: &str = "combine.door_lock";
pub const SOUNDS: &[&str] = &[FIRE_ROCKET, FIRE_GUN, LOCKED];
/// s_pChunkModelName: the pieces it throws, each a list of one in `World::model_breaks`.
pub use source_assets::npc_models::APC_CHUNKS as CHUNKS;
/// sk_apc_health without a skill.cfg.
pub const HEALTH: f32 = 750.;

/// AddSmokeTrail: how often and how long each of its trails puffs, and how fast a puff rises.
const PUFF_EVERY: f64 = 0.25;
const SMOKES_FOR: f64 = 5.;
pub const SMOKE_RISES: f32 = 16.;

/// ROCKET_ATTACK_RANGE_MIN and MAX; the far end is also how far the driver looks.
pub const ROCKET_RANGE: (f32, f32) = (1250., 5500.);
/// MACHINE_GUN_ATTACK_RANGE_MIN and MAX.
pub const GUN_RANGE: (f32, f32) = (0., 1250.);
/// MACHINE_GUN_BURST_SIZE, _TIME and _PAUSE_TIME.
const BURST: u32 = 10;
const ROUND_EVERY: f64 = 0.075;
const BURST_PAUSE: f64 = 2.;
/// ROCKET_SALVO_SIZE, ROCKET_DELAY_TIME and ROCKET_*_BURST_PAUSE_TIME.
const SALVO: u32 = 5;
const ROCKET_EVERY: f64 = 1.5;
const SALVO_PAUSE: (f64, f64) = (3., 4.);
/// ROCKET_SPEED.
pub const ROCKET_SPEED: f32 = 800.;
/// s_pSide: how far to its left each rocket of a round leans, beside 1 upward.
const SIDES: [f32; 6] = [0.966, 0.866, 0.5, -0.5, -0.866, -0.966];
/// DEATH_VOLLEY_ROCKET_COUNT and DEATH_VOLLEY_*_FIRE_TIME.
const LAST_ROCKETS: u32 = 4;
const LAST_ROCKET_EVERY: (f64, f64) = (0.166, 0.333);
/// MAX_SMOKE_TRAILS and MAX_EXPLOSIONS: it shows every lost quarter of its health.
const QUARTERS: f32 = 4.;
/// SF_APCDRIVER_NO_ROCKET_ATTACK and SF_APCDRIVER_NO_GUN_ATTACK.
const NO_ROCKETS: u32 = 0x10000;
const NO_GUN: u32 = 0x20000;
/// NPC_APCDRIVER_REMEMBER_TIME: it goes on shooting at a player or bullseye it lost.
const REMEMBERS: f64 = 4.;
/// It may order a shot this long before the weapon is ready.
const READY_AHEAD: f64 = 0.1;
/// CAI_BaseNPC thinks every 0.1 s: 7 ticks.
pub const THINK: f64 = 0.105;
/// A falling or lifted APC keeps its peace (IsBeingCarried).
pub const CARRIED_SPEED: f32 = 15.;

/// An NPC forgets an enemy he has not seen for this long (AI_DEF_ENEMY_DISCARD_TIME).
const FORGETS: f64 = 60.;

/// Whether `entity` is an APC.
pub fn is_apc(entity: &Entity) -> bool {
    entity.class() == CLASS
}

/// Where its gun is turned: the model's vehicle_weapon_yaw and vehicle_weapon_pitch, degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GunAim {
    pub yaw: f32,
    pub pitch: f32,
}
impl Default for GunAim {
    /// CPropAPC::Spawn's pose: straight ahead.
    fn default() -> Self {
        Self {
            yaw: 90.,
            pitch: 0.,
        }
    }
}
impl GunAim {
    /// CPropAPC::AimPrimaryWeapon: the barrel lies beside the gun's pivot (`muzzle`, in the frame
    /// that turns with the gun), so it turns past the target by the angle this covers at that
    /// distance. None when the target is nearer than the muzzle.
    pub fn at(base: Mat4, muzzle: Vec3, target: Vec3) -> Option<Self> {
        let local = base.inverse().transform_point3(target);
        let far = local.length_squared();
        if far <= muzzle.length_squared() {
            return None;
        }
        let beside = |offset: f32| offset.atan2((far - offset * offset).sqrt());
        let yaw = local.y.atan2(local.x) + beside(muzzle.y);
        let up = local.z.atan2(local.truncate().length()) + beside(-muzzle.z);
        Some(Self {
            yaw: yaw.to_degrees(),
            pitch: -up.to_degrees(),
        })
    }
    /// Its values as far as the gun turns, and whether it gets all the way
    /// (IsInPrimaryFiringCone).
    pub fn within(self, limits: &GunLimits) -> (Self, bool) {
        let aim = Self {
            yaw: limits.yaw.reach(self.yaw),
            pitch: limits.pitch.reach(self.pitch),
        };
        let off = |a: f32, b: f32| (a - b).abs() >= 1e-3;
        (aim, !off(aim.yaw, self.yaw) && !off(aim.pitch, self.pitch))
    }
}
pub const YAW: &str = "vehicle_weapon_yaw";
pub const PITCH: &str = "vehicle_weapon_pitch";

/// How far one of the gun's joints turns, degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Reach {
    pub low: f32,
    pub high: f32,
}
impl Reach {
    fn reach(&self, value: f32) -> f32 {
        value.clamp(self.low.min(self.high), self.high.max(self.low))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GunLimits {
    pub yaw: Reach,
    pub pitch: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Life {
    Alive,
    /// LIFE_DYING: it burns and fires its last rockets, if a driver sits in it.
    Dying,
    /// CreateCorpse: its parts lie there instead of it.
    Dead,
}

/// Something that hit it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub amount: f32,
    /// DMG_* bits.
    pub kind: u32,
    pub at: Vec3,
    pub attacker: Attacker,
}

/// What the world has to do for it.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Sound(&'static str),
    /// One AR2 round along the gun's muzzle, within 8 degrees, with its flash and tracer.
    Round,
    Rocket(Launch),
    /// An output, and who caused it.
    Output(&'static str, Attacker),
    /// It lost another quarter: a blast without damage there, a shake and a burning chunk
    /// (ExplodeAndThrowChunk), and smoke from the next damage attachment (AddSmokeTrail).
    Chunk(Vec3),
    /// Event_Killed: fireballs all over it, a shake, chunks, and it burns for 60 s.
    BlowUp,
    /// CreateCorpse: its six parts take its place.
    Wreck,
}

#[derive(Clone, Debug, Serialize)]
pub struct Apc {
    pub health: f32,
    max_health: f32,
    pub life: Life,
    pub aim: GunAim,
    /// m_bInFiringCone: the gun reached its last target.
    on_target: bool,
    gun_at: f64,
    burst: u32,
    rocket_at: f64,
    salvo: u32,
    side: usize,
    /// FireMissileAt: whom the next rocket flies to.
    pub next_target: Option<usize>,
    /// The hints its `missilehint` names.
    #[serde(skip)]
    pub hints: Arc<[Hint]>,
    pub trails: Trails,
}

/// SmokeTrails (AddSmokeTrail) of a hurt machine, each out of the damage attachment of its number.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Trails(Vec<Trail>);

#[derive(Clone, Copy, Debug, Serialize)]
struct Trail {
    next: f64,
    until: f64,
}

impl Trails {
    pub fn start(&mut self, now: f64) {
        self.0.push(Trail {
            next: now,
            until: now + SMOKES_FOR,
        });
    }

    /// The damage attachments that a puff of smoke leaves now.
    pub fn puffs(&mut self, now: f64) -> Vec<usize> {
        let mut puffs = Vec::new();
        for (at, trail) in self.0.iter_mut().enumerate() {
            if now + 1e-6 >= trail.next && trail.next < trail.until {
                trail.next += PUFF_EVERY;
                puffs.push(at);
            }
        }
        puffs
    }
}

/// What the driver knows at one of its thinks.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub now: f64,
    /// The way the car faces (CPropVehicle::GetVectors: its Y axis).
    pub forward: Vec3,
    pub gun_base: Mat4,
    /// The muzzle in the frame that turns with the gun.
    pub muzzle: Vec3,
    pub limits: GunLimits,
    /// EnemyDistance to its enemy, and the point on them it aims at (BodyTarget).
    pub enemy: Option<(f32, Vec3)>,
    /// The enemy is in sight now.
    pub visible: bool,
    /// The enemy is a player or a bullseye, whom it does not forget at once.
    pub remembered: bool,
    /// It hangs from something, or falls.
    pub carried: bool,
}

/// A value between the two of `range`.
fn between((low, high): (f64, f64), roll: f32) -> f64 {
    low + (high - low) * f64::from(roll)
}

impl Apc {
    pub fn new(health: f32, hints: Arc<[Hint]>) -> Self {
        Self {
            health,
            max_health: health,
            life: Life::Alive,
            aim: GunAim::default(),
            on_target: false,
            gun_at: 0.,
            burst: BURST,
            rocket_at: 0.,
            salvo: SALVO,
            side: 0,
            next_target: None,
            hints,
            trails: Trails::default(),
        }
    }

    /// CPropAPC::OnTakeDamage: everything tells, only blasts and the airboat's gun hurt.
    pub fn hurt(&mut self, hit: &Hit, now: f64, out: &mut Vec<Order>) {
        if self.health <= 0. {
            return;
        }
        out.push(Order::Output("OnDamaged", hit.attacker));
        if hit.attacker == Attacker::Player {
            out.push(Order::Output("OnDamagedByPlayer", hit.attacker));
        }
        if hit.kind & (DMG_BLAST | DMG_AIRBOAT) == 0 {
            return;
        }
        let quarter = |health: f32| (health / self.max_health * QUARTERS) as i32;
        let before = quarter(self.health);
        // m_iHealth is whole.
        let left = (self.health - hit.amount).trunc();
        if left <= 0. {
            self.die(hit.attacker, now, out);
            return;
        }
        let lost = quarter(left) != before;
        self.health = left;
        if lost {
            out.push(Order::Chunk(hit.at));
            self.trails.start(now);
        }
    }

    /// InputDestroy: a blast of all the health it has left.
    pub fn destroy(&mut self, now: f64, out: &mut Vec<Order>) {
        let hit = Hit {
            amount: self.health,
            kind: DMG_BLAST,
            at: Vec3::ZERO,
            attacker: Attacker::None,
        };
        self.hurt(&hit, now, out);
    }

    /// Event_Killed.
    fn die(&mut self, by: Attacker, now: f64, out: &mut Vec<Order>) {
        self.health = 0.;
        self.life = Life::Dying;
        self.salvo = LAST_ROCKETS;
        self.rocket_at = now;
        out.push(Order::Output("OnDeath", by));
        out.push(Order::BlowUp);
    }

    /// AimPrimaryWeapon.
    fn turn_gun(&mut self, target: Vec3, f: &Facts) {
        self.on_target = false;
        if let Some(wanted) = GunAim::at(f.gun_base, f.muzzle, target) {
            (self.aim, self.on_target) = wanted.within(&f.limits);
        }
    }

    /// FireMachineGun: ten rounds, then a pause of 2 s.
    fn fire_gun(&mut self, now: f64, out: &mut Vec<Order>) {
        if self.gun_at > now {
            return;
        }
        self.burst -= 1;
        self.gun_at = now + ROUND_EVERY;
        if self.burst == 0 {
            self.burst = BURST;
            self.gun_at = now + BURST_PAUSE;
        }
        out.extend([Order::Round, Order::Sound(FIRE_GUN)]);
    }

    /// FireRocket: five of them 1.5 s apart, then a pause of 3 to 4 s. Each leaves upward, leaning
    /// to another side.
    fn fire_rocket(&mut self, f: &Facts, roll: f32, out: &mut Vec<Order>) {
        if self.rocket_at > f.now {
            return;
        }
        self.salvo -= 1;
        self.rocket_at = f.now + ROCKET_EVERY;
        if self.salvo == 0 {
            self.salvo = SALVO;
            self.rocket_at = f.now + between(SALVO_PAUSE, roll);
        }
        let side = SIDES[self.side];
        self.side = (self.side + 1) % SIDES.len();
        let left = Vec3::Z.cross(f.forward) * side;
        let target = self.next_target.take();
        let hints = match target {
            None => self.hints.clone(),
            Some(_) => Arc::default(),
        };
        out.push(Order::Rocket(Launch {
            velocity: Vec3::new(left.x, left.y, 1.).normalize() * ROCKET_SPEED,
            plan: Plan::Homes,
            target,
            hints,
        }));
        out.push(Order::Sound(FIRE_ROCKET));
        out.push(Order::Output("OnFiredMissile", Attacker::None));
    }

    /// FireDying: rockets in any direction upward that spin away or burst, then the wreck.
    fn fire_dying(&mut self, now: f64, roll: &mut dyn FnMut() -> f32, out: &mut Vec<Order>) {
        if self.rocket_at > now {
            return;
        }
        let mut side = || roll() * 2. - 1.;
        let direction = Vec3::new(side(), side(), side().abs()).normalize_or(Vec3::Z);
        let speed = ROCKET_SPEED * (0.75 + 0.5 * roll());
        let after = 0.3 + 0.2 * roll();
        let plan = if roll() < 0.3 {
            Plan::Explodes { after }
        } else {
            let lasts = 1. + roll();
            Plan::Spins { after, lasts }
        };
        out.push(Order::Rocket(Launch {
            velocity: direction * speed,
            plan,
            target: None,
            hints: Arc::default(),
        }));
        self.rocket_at = now + between(LAST_ROCKET_EVERY, roll());
        self.salvo -= 1;
        if self.salvo == 0 {
            self.life = Life::Dead;
            out.push(Order::Wreck);
        }
    }
}

/// npc_apcdriver.
#[derive(Clone, Debug, Serialize)]
pub struct Driver {
    flags: u32,
    /// EnableFiring, DisableFiring.
    pub holds_fire: bool,
    pub enemy: Option<usize>,
    /// m_flTimeLastSeenEnemy.
    seen_at: f64,
    pub next_think: f64,
}

impl Driver {
    pub fn new(flags: u32) -> Self {
        Self {
            flags,
            holds_fire: false,
            enemy: None,
            seen_at: -REMEMBERS,
            next_think: 0.,
        }
    }

    /// An npc_vehicledriver, who only drives; a dying car fires its last rockets with him too.
    pub fn unarmed() -> Self {
        Self::new(NO_ROCKETS | NO_GUN)
    }

    pub fn armed(&self) -> bool {
        self.flags & (NO_ROCKETS | NO_GUN) != NO_ROCKETS | NO_GUN
    }

    /// The enemy it has not forgotten.
    pub fn remembers(&self, now: f64) -> Option<usize> {
        self.enemy.filter(|_| now - self.seen_at <= FORGETS)
    }

    /// Whether it still counts an enemy it does not see now as seen (its FVisible).
    pub fn sees(&mut self, f: &Facts) -> bool {
        if f.visible && f.enemy.is_some() {
            self.seen_at = f.now;
        }
        f.visible || (f.remembered && f.now - self.seen_at <= REMEMBERS)
    }

    /// One think: it aims, and orders a rocket or a round when its enemy is in that weapon's
    /// range. A dying car fires its last rockets.
    pub fn think(
        &mut self,
        apc: &mut Apc,
        f: &Facts,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Order>,
    ) {
        match apc.life {
            Life::Dead => return,
            Life::Dying => {
                apc.fire_dying(f.now, roll, out);
                return;
            }
            Life::Alive => {}
        }
        let Some((distance, point)) = f.enemy else {
            return;
        };
        let peaceful = f.carried || self.holds_fire || !self.sees(f);
        // RangeAttack1Conditions and 2: the gun's cone is the one of its last aim.
        let ready = |at: f64| at <= f.now + READY_AHEAD;
        let within = |(near, far): (f32, f32)| (near..=far).contains(&distance);
        let rocket = self.flags & NO_ROCKETS == 0 && ready(apc.rocket_at) && within(ROCKET_RANGE);
        let gun =
            self.flags & NO_GUN == 0 && apc.on_target && ready(apc.gun_at) && within(GUN_RANGE);
        apc.turn_gun(point, f);
        if peaceful {
            return;
        }
        if rocket {
            apc.fire_rocket(f, roll(), out);
        } else if gun {
            apc.fire_gun(f.now, out);
        }
    }
}

#[cfg(test)]
mod tests;
