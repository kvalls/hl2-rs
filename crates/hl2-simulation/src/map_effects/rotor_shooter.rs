//! env_rotorshooter (Source SDK server/effects.cpp CRotorWashShooter): junk lies on the ground
//! until a helicopter's rotor wash blows over it. Each wash that starts throws one piece at once,
//! then one every `rotortime` seconds (give or take `rotortimevariance`) while the same wash
//! stays; after `m_iGibs` pieces the shooter is gone, unless it is repeatable. The aircraft calls
//! [`RotorShooters::wash`]; whoever has the physics takes [`RotorShooters::shots`].
use super::between;
use crate::entities::number;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// SF_GIBSHOOTER_REPEATABLE.
const REPEATABLE: u32 = 1;

#[derive(Clone, Debug)]
struct Shooter {
    model: String,
    gibs: i32,
    capacity: i32,
    speed: f32,
    variance: f32,
    life: f32,
    rotor_time: f32,
    rotor_variance: f32,
    repeatable: bool,
    /// m_flLastWashStartTime and m_flNextGibTime.
    last_wash: f64,
    next_gib: f64,
}

/// A piece of junk the wash threw this tick.
#[derive(Clone, Debug, PartialEq)]
pub struct JunkShot {
    pub shooter: usize,
    pub model: String,
    pub origin: Vec3,
    pub velocity: Vec3,
    /// `m_flGibLife`, in seconds.
    pub life: f32,
}

#[derive(Clone, Debug, Default)]
pub struct RotorShooters {
    shooters: BTreeMap<usize, Shooter>,
    pub shots: Vec<JunkShot>,
}

impl RotorShooters {
    pub(super) fn spawn(&mut self, world: &World) {
        self.shooters.clear();
        self.shots.clear();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "env_rotorshooter" {
                continue;
            }
            let gibs = number(e, "m_iGibs", 0.) as i32;
            let life = number(e, "m_flGibLife", 0.);
            let shooter = Shooter {
                model: e.get("shootmodel").unwrap_or("").to_owned(),
                gibs,
                capacity: gibs,
                speed: number(e, "m_flVelocity", 0.),
                variance: number(e, "m_flVariance", 0.),
                life: if life == 0. { 25. } else { life },
                rotor_time: number(e, "rotortime", 0.),
                rotor_variance: number(e, "rotortimevariance", 0.),
                repeatable: number(e, "spawnflags", 0.) as u32 & REPEATABLE != 0,
                last_wash: -1.,
                next_gib: 0.,
            };
            self.shooters.insert(id, shooter);
        }
    }

    /// The shooters a wash can reach, by entity.
    pub fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.shooters.keys().copied()
    }

    /// CRotorWashShooter::DoWashPush: the wash that started at `started` pushes the junk at
    /// `origin` with `force`. `true` when the shooter is used up and has to be removed.
    pub fn wash(
        &mut self,
        id: usize,
        origin: Vec3,
        (started, now): (f64, f64),
        force: Vec3,
        seed: &mut u64,
    ) -> bool {
        let Some(s) = self.shooters.get_mut(&id) else {
            return false;
        };
        if started == s.last_wash && s.next_gib > now {
            return false;
        }
        s.last_wash = started;
        let wait = s.rotor_time + between(seed, -1., 1.) * s.rotor_variance;
        s.next_gib = now + f64::from(if wait <= 0. { 0.01 } else { wait });
        let mut any = || between(seed, -1., 1.) * s.variance;
        let bend = Vec3::new(any(), any(), any());
        let direction = (force.normalize_or_zero() + bend).normalize_or_zero();
        self.shots.push(JunkShot {
            shooter: id,
            model: s.model.clone(),
            origin,
            velocity: direction * s.speed,
            life: s.life,
        });
        s.gibs -= 1;
        if s.gibs > 0 {
            return false;
        }
        if s.repeatable {
            s.gibs = s.capacity;
            return false;
        }
        self.shooters.remove(&id);
        true
    }
}
