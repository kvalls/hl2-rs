//! What a mounted gun fires, and when: CFuncTankGun::Fire, FiringSequence and NPC_Fire.

use super::{FuncTank, Gunner, Orders, CAN_CONTROL};
use crate::entities::Scene;
use crate::npc_weapons::{MountedGun, NpcShot};
use crate::sounds::{entity_emitter, SoundRequest};
use glam::{Mat4, Vec3};
use modkit_core::World;

/// gTankSpread: the cones `firespread` chooses from.
const SPREADS: [f32; 5] = [0., 0.025, 0.05, 0.1, 0.25];

/// The `bullet` key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bullet {
    None,
    Small,
    Medium,
    Large,
}

/// The `effecthandling` key: whose flash, tracer and sound the gun has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effects {
    /// The sprites the map names, which the campaign never does.
    Own,
    Ar2,
    CombineCannon,
}

impl Effects {
    pub(super) fn from_key(value: f32) -> Self {
        match value as i32 {
            1 => Self::Ar2,
            2 => Self::CombineCannon,
            _ => Self::Own,
        }
    }
}

/// Where the barrel points (AngleVectors of the gun's own angles).
pub(super) fn barrel_forward(scene: &Scene, id: usize) -> Vec3 {
    scene.states[id].rotation * Vec3::X
}

/// CAI_BaseNPC::PointInSpread for the 2048 units a gunner looks down his barrel: a friend nearer
/// than that, in front of it and within eight feet of its line as seen from above.
pub(super) fn in_line_of_fire(from: Vec3, forward: Vec3, friend: Vec3, cone: f32) -> bool {
    let to = friend - from;
    let (flat, line) = (to.truncate(), forward.truncate().normalize_or_zero());
    let beside = flat.distance(line * flat.dot(line));
    let ahead = to.normalize_or_zero().truncate().dot(forward.truncate());
    to.length() < 2048. && beside < 96. && ahead > cone
}

/// The cone of a `firespread` value; one past the table shoots straight.
pub(super) fn spread(firespread: f32) -> f32 {
    SPREADS
        .get(firespread.max(0.) as usize)
        .copied()
        .unwrap_or(0.)
}

/// CShotManipulator::ApplySpread without a bias: two rolls for each side of the cone.
pub(super) fn scatter(forward: Vec3, cone: f32, uniform: &mut dyn FnMut() -> f32) -> Vec3 {
    if cone <= 0. {
        return forward;
    }
    let (x, y) = loop {
        let x = (uniform() + uniform()) * 0.5;
        let y = (uniform() + uniform()) * 0.5;
        if x * x + y * y <= 1. {
            break (x, y);
        }
    };
    let right = forward.cross(Vec3::Z).normalize_or(Vec3::Y);
    let up = right.cross(forward);
    forward + right * (x * cone) + up * (y * cone)
}

impl Bullet {
    /// The `bullet` key.
    pub(super) fn from_key(value: f32) -> Self {
        match value as i32 {
            1 => Self::Small,
            2 => Self::Medium,
            3 => Self::Large,
            _ => Self::None,
        }
    }

    /// The ammunition whose force and impact the bullet has.
    fn ammo(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Small => Some("Pistol"),
            Self::Medium => Some("SMG1"),
            Self::Large => Some("AR2"),
        }
    }
}

impl FuncTank {
    /// CFuncTankGun::Fire and CFuncTank::Fire: `count` bullets out of the barrel, the flash and
    /// sound of the effects it handles, and OnFire. The gunner is who did it.
    pub(super) fn fire(
        &mut self,
        (id, count): (usize, u32),
        (barrel, forward): (Mat4, Vec3),
        scene: &mut Scene,
        out: &mut Orders,
    ) {
        let cone = self.spread;
        if let Some(ammo) = self.bullet.ammo() {
            let directions = (0..count).map(|_| scatter(forward, cone, &mut || self.uniform()));
            let directions = directions.collect();
            // Without an `effecthandling` its tracers and impacts are the ammunition's own.
            let ar2 = self.effects == Effects::Ar2;
            out.shots.push(NpcShot {
                attacker: match self.crew.gunner.filter(|_| self.crew.manned) {
                    Some(Gunner::Player) => usize::MAX,
                    Some(Gunner::Npc(npc)) => npc,
                    None => id,
                },
                weapon: if ar2 { "weapon_ar2" } else { "" }.into(),
                origin: barrel.w_axis.truncate(),
                directions,
                damage: self.damage,
                ammo_type: ammo.into(),
                tracer: true,
                missile: false,
                gun: Some(MountedGun {
                    tank: id,
                    model: self.parent(),
                    player_damage: if self.damage_player > 0. {
                        self.damage_player
                    } else {
                        self.damage
                    },
                }),
            });
        }
        let sound = match self.effects {
            Effects::Own => None,
            Effects::Ar2 => Some("Weapon_functank.Single"),
            Effects::CombineCannon => Some("NPC_Combine_Cannon.FireBullet"),
        };
        if let Some(sound) = sound {
            // DoMuzzleFlash: on the model whose gun it is.
            let model = self.parent().filter(|_| self.hold.pose.is_some());
            if let Some((model, muzzle)) = model.zip(self.hold.barrel.as_ref()) {
                out.flashes.push((model, format!("COMBINE {muzzle}")));
            }
            scene.sounds.push(SoundRequest {
                emitter: Some(entity_emitter(id)),
                origin: Some(scene.states[id].origin),
                ..sound.into()
            });
        }
        scene.fire(id, "OnFire", id);
        self.ready = false;
    }

    /// FiringSequence: an active gun without a gunner fires what its rate allows since it last
    /// did; the first time only starts the clock.
    pub(super) fn fire_at_rate(&mut self, now: f64) -> u32 {
        let Some(last) = self.fired else {
            self.fired = Some(now);
            return 0;
        };
        let count = ((now - last) * f64::from(self.fire_rate)) as u32;
        if count > 0 {
            self.fired = Some(now);
        }
        count
    }

    /// CanFire: for `persistence` seconds after it saw its target, then in bursts of half a
    /// second until `persistence2` is over (one in 31 thinks starts one).
    pub(super) fn may_fire(&mut self, now: f64) -> bool {
        let unseen = (now - self.seen) as f32;
        if unseen <= self.persistence || unseen <= self.burst_until {
            return true;
        }
        if unseen <= self.persistence2 && self.roll(0, 30) == 0 {
            self.burst_until = unseen + 0.5;
            return true;
        }
        false
    }

    /// NPC_Fire: one bullet of the gunner's burst, or None while the gun waits. A burst is the
    /// rate give or take two bullets, each after a quarter to a half of the rate's interval; the
    /// rest of its second passes in silence.
    pub(super) fn npc_shot_due(&mut self, now: f64) -> bool {
        if now < self.next_attack {
            return false;
        }
        if self.burst == 0 {
            let rate = self.fire_rate as i32;
            self.burst = self.roll(rate - 2, rate + 2).max(1) as u32;
            self.burst_time = 1.;
        }
        true
    }

    /// The clock and the ammunition after that bullet; true when it was the last one.
    pub(super) fn npc_shot_done(&mut self, now: f64) -> bool {
        self.burst = self.burst.saturating_sub(1);
        if self.spend() {
            return true;
        }
        let share = 0.375 + 0.125 * self.uniform();
        let wait = share / self.fire_rate.max(0.01);
        if self.burst > 0 {
            self.burst_time -= wait;
            self.next_attack = now + f64::from(wait);
        } else {
            self.next_attack = now + f64::from(self.burst_time);
        }
        false
    }

    /// Spends one bullet of `ammo_count` (-1: endless); true when none are left, and the gun can
    /// no longer be used.
    pub(super) fn spend(&mut self) -> bool {
        if self.ammo < 0 {
            return false;
        }
        self.ammo -= 1;
        if self.ammo == 0 {
            self.flags &= !CAN_CONTROL;
        }
        self.ammo == 0
    }

    /// WorldBarrelPosition: the barrel attachment of the model it hangs on, else the end of its
    /// own barrel; the frame also places the flash.
    pub fn barrel(&self, world: &World, scene: &Scene, id: usize) -> Mat4 {
        let on_model = (self.parent().zip(self.hold.barrel.as_deref()))
            .and_then(|(parent, name)| scene.attachment_frames(world, parent, &[name])[0]);
        on_model.unwrap_or_else(|| {
            let state = &scene.states[id];
            let at = state.origin + state.rotation * self.mount.barrel;
            Mat4::from_rotation_translation(state.rotation, at)
        })
    }

    /// Uniform in [-1, 1].
    pub(super) fn uniform(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u32 << 23) as f32 - 1.
    }

    /// RandomInt(low, high).
    pub(super) fn roll(&mut self, low: i32, high: i32) -> i32 {
        let span = (high - low + 1).max(1) as f32;
        low + (((self.uniform() + 1.) * 0.5 * span) as i32).min(high - low)
    }
}
