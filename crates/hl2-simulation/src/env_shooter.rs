//! env_shooter (Source SDK `game/server/effects.cpp` CEnvShooter / CGibShooter): `Shoot`
//! starts ShootThink, which shoots one gib now and then one every `delay` s along the
//! entity's forward, bent by RandomFloat(-1, 1) × `m_flVariance` along right, forward and up,
//! at `m_flVelocity`. After `m_iGibs` gibs a repeatable shooter (spawnflag 1) refills and
//! stops; any other is removed.
//!
//! Physics gibs (Simulation 1) take `gibangles`, `skin` and `gibgravityscale`, are debris,
//! and spin at `gibanglevelocity` × RandomFloat(0.1, 1) about x and y. Only with
//! SF_SHOOTER_STRICT_REMOVE (4) do they fade, after `m_flGibLife` × 0.95-1.05 s (0 is 25);
//! otherwise CGib never thinks again and they stay. Point gibs (Simulation 0, InitPointGib)
//! spin at RandomFloat(100, 200), RandomFloat(100, 300), 0 degrees/s, fly with gravity,
//! bounce and also stay (`gibs::point`). Ragdoll shooters (Simulation 2) CreateRagGib: the
//! model becomes a client ragdoll at the shooter's origin and angles, pushed by the shot
//! direction × speed × 200 ("assume a mass of 200"); its model is precached as a raggib
//! template ([`ragdoll_models`]). Not modeled: sprite (`.vmt`) gibs, flaming gibs (2),
//! body groups, `shootsounds` materials.
use crate::entities::number;
use glam::{Quat, Vec3};
use modkit_core::World;
use std::collections::BTreeMap;

const REPEATABLE: u32 = 1;
const STRICT_REMOVE: u32 = 4;
const SIMULATE_POINT: i32 = 0;
const SIMULATE_PHYSICS: i32 = 1;
const SIMULATE_RAGDOLL: i32 = 2;
/// CGibShooter::SpawnGib's assumed ragdoll mass.
const RAGDOLL_MASS: f32 = 200.;

#[derive(Clone, Debug)]
struct Shooter {
    model: String,
    gibs: i32,
    capacity: i32,
    velocity: f32,
    variance: f32,
    life: f32,
    delay: f32,
    flags: u32,
    /// GIB_SIMULATE_POINT, _PHYSICS or _RAGDOLL.
    simulation: i32,
    angles: Vec3,
    angular: f32,
    skin: i32,
    gravity: f32,
    next_think: Option<f64>,
}

/// One gib a shooter shot this tick, for [`crate::gibs::Gibs::spawn_shots`].
#[derive(Clone, Debug, PartialEq)]
pub struct GibShot {
    pub shooter: usize,
    pub model: String,
    pub skin: i32,
    pub origin: Vec3,
    /// SetAbsAngles(gibangles) (pitch, yaw, roll degrees).
    pub angles: Vec3,
    pub velocity: Vec3,
    /// Degrees/s about the gib's x and y (z 0).
    pub angular_degrees: Vec3,
    pub gravity_scale: f32,
    /// Seconds until SUB_FadeOut with SF_SHOOTER_STRICT_REMOVE; 0 never fades.
    pub fade_time: f32,
    /// A point gib (Simulation 0, InitPointGib) rather than a VPhysics one.
    pub point: bool,
}

/// One ragdoll a Simulation 2 shooter shot this tick (CreateRagGib), for the host.
#[derive(Clone, Debug, PartialEq)]
pub struct RagdollShot {
    pub shooter: usize,
    pub model: String,
    pub origin: Vec3,
    /// The shooter's Source angles (pitch, yaw, roll degrees).
    pub angles: Vec3,
    pub force: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct EnvShooters {
    shooters: BTreeMap<usize, Shooter>,
    seed: u64,
    pub shots: Vec<GibShot>,
    pub ragdolls: Vec<RagdollShot>,
}

/// The models of the map's ragdoll shooters (CGibShooter::Precache of `shootmodel`).
pub fn ragdoll_models(world: &World) -> Vec<String> {
    let mut models: Vec<String> = world
        .entities
        .iter()
        .filter(|e| e.class() == "env_shooter")
        .filter(|e| number(e, "Simulation", 0.) as i32 == SIMULATE_RAGDOLL)
        .filter_map(source_assets::models::shoot_model)
        .collect();
    models.sort();
    models.dedup();
    models
}

impl EnvShooters {
    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        low + (self.seed >> 40) as f32 / (1u64 << 24) as f32 * (high - low)
    }

    pub fn spawn(&mut self, world: &World) {
        self.shooters.clear();
        self.shots.clear();
        self.ragdolls.clear();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "env_shooter" {
                continue;
            }
            let simulation = number(e, "Simulation", 0.) as i32;
            if !matches!(
                simulation,
                SIMULATE_POINT | SIMULATE_PHYSICS | SIMULATE_RAGDOLL
            ) {
                continue;
            }
            let gibs = number(e, "m_iGibs", 0.) as i32;
            let life = number(e, "m_flGibLife", 0.);
            let shooter = Shooter {
                model: source_assets::models::shoot_model(e).unwrap_or_default(),
                gibs,
                capacity: gibs,
                velocity: number(e, "m_flVelocity", 0.),
                variance: number(e, "m_flVariance", 0.),
                life: if life == 0. { 25. } else { life },
                delay: number(e, "delay", 0.).max(0.),
                flags: number(e, "spawnflags", 0.) as u32,
                simulation,
                angles: modkit_core::parse_vec3(e.get("gibangles").unwrap_or("0 0 0"))
                    .unwrap_or(Vec3::ZERO),
                angular: number(e, "gibanglevelocity", 0.),
                skin: number(e, "skin", 0.) as i32,
                gravity: number(e, "gibgravityscale", 1.),
                next_think: None,
            };
            self.shooters.insert(id, shooter);
        }
    }

    /// `Shoot`: ShootThink now.
    pub fn shoot(&mut self, id: usize, time: f64) -> bool {
        let Some(shooter) = self.shooters.get_mut(&id) else {
            return false;
        };
        shooter.next_think = Some(time);
        true
    }

    /// Due ShootThinks at `pose(id)` (origin, rotation); returns the shooters to remove.
    pub fn think(&mut self, time: f64, pose: impl Fn(usize) -> Option<(Vec3, Quat)>) -> Vec<usize> {
        let mut removed = Vec::new();
        let ids: Vec<usize> = self
            .shooters
            .iter()
            .filter(|(_, s)| s.next_think.is_some_and(|at| at <= time))
            .map(|(&id, _)| id)
            .collect();
        for id in ids {
            let Some((origin, rotation)) = pose(id) else {
                self.shooters.remove(&id);
                continue;
            };
            if self.shoot_one(id, time, origin, rotation) {
                removed.push(id);
            }
        }
        removed
    }

    /// One ShootThink; `true` when the shooter is used up and removed.
    fn shoot_one(&mut self, id: usize, time: f64, origin: Vec3, rotation: Quat) -> bool {
        let (forward, right, up) = (
            rotation * Vec3::X,
            rotation * Vec3::NEG_Y,
            rotation * Vec3::Z,
        );
        let variance = self.shooters[&id].variance;
        let dir = (forward
            + right * self.random(-1., 1.) * variance
            + forward * self.random(-1., 1.) * variance
            + up * self.random(-1., 1.) * variance)
            .normalize_or_zero();
        let simulation = self.shooters[&id].simulation;
        let physics = simulation == SIMULATE_PHYSICS;
        let angular = self.shooters[&id].angular;
        let spin = if physics {
            Vec3::new(self.random(0.1, 1.), self.random(0.1, 1.), 0.) * angular
        } else {
            // InitPointGib's QAngle(pitch, yaw, 0) rates: pitch turns about Y, yaw about Z.
            Vec3::new(0., self.random(100., 200.), self.random(100., 300.))
        };
        let life = self.random(0.95, 1.05);
        let Some(shooter) = self.shooters.get_mut(&id) else {
            return false;
        };
        shooter.next_think = Some(time + f64::from(shooter.delay));
        if !shooter.model.is_empty() && simulation == SIMULATE_RAGDOLL {
            self.ragdolls.push(RagdollShot {
                shooter: id,
                model: shooter.model.clone(),
                origin,
                angles: crate::projectiles::quat_angles(rotation),
                force: dir * shooter.velocity * RAGDOLL_MASS,
            });
        } else if !shooter.model.is_empty() {
            self.shots.push(GibShot {
                shooter: id,
                model: shooter.model.clone(),
                skin: shooter.skin,
                origin,
                angles: shooter.angles,
                velocity: dir * shooter.velocity,
                angular_degrees: spin,
                gravity_scale: shooter.gravity,
                fade_time: if shooter.flags & STRICT_REMOVE != 0 {
                    shooter.life * life
                } else {
                    0.
                },
                point: !physics,
            });
        }
        shooter.gibs -= 1;
        if shooter.gibs > 0 {
            return false;
        }
        if shooter.flags & REPEATABLE != 0 {
            shooter.gibs = shooter.capacity;
            shooter.next_think = None;
            return false;
        }
        self.shooters.remove(&id);
        true
    }
}

impl crate::entities::Scene {
    /// env_shooter ShootThinks; a used-up shooter is removed (SUB_Remove).
    pub(crate) fn think_shooters(&mut self) {
        let states = &self.states;
        let removed = self.env_shooters.think(self.time, |id| {
            states
                .get(id)
                .filter(|s| !s.killed)
                .map(|s| (s.origin, s.rotation))
        });
        for id in removed {
            self.remove_entity(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    fn world(flags: &str, gibs: &str) -> World {
        World {
            entities: vec![Entity {
                properties: [
                    ("classname", "env_shooter"),
                    ("shootmodel", "Models\\Gibs\\Metal_Gib1.mdl"),
                    ("spawnflags", flags),
                    ("m_iGibs", gibs),
                    ("delay", "0.5"),
                    ("m_flVelocity", "200"),
                    ("m_flVariance", "0.3"),
                    ("Simulation", "1"),
                    ("gibanglevelocity", "100"),
                ]
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            }],
            ..Default::default()
        }
    }

    fn pose(_: usize) -> Option<(Vec3, Quat)> {
        Some((Vec3::Z * 10., Quat::IDENTITY))
    }

    #[test]
    fn shoots_one_gib_per_delay_then_removes_itself() {
        let mut shooters = EnvShooters::default();
        shooters.spawn(&world("0", "3"));
        assert!(shooters.think(0., pose).is_empty(), "idle until Shoot");
        assert!(shooters.shoot(0, 1.));
        assert!(shooters.think(1., pose).is_empty());
        assert!(shooters.think(1.2, pose).is_empty());
        assert_eq!(shooters.shots.len(), 1);
        assert!(shooters.think(1.5, pose).is_empty());
        assert_eq!(shooters.think(2., pose), vec![0]);
        assert_eq!(shooters.shots.len(), 3);
        let shot = &shooters.shots[0];
        assert_eq!(shot.model, "models/gibs/metal_gib1.mdl");
        assert_eq!((shot.fade_time, shot.angular_degrees.z), (0., 0.));
        assert!((shot.velocity.length() - 200.).abs() < 0.01);
        assert!(shot.velocity.x > 0., "along the shooter's forward");
        assert!(!shooters.shoot(0, 3.), "removed");
    }

    #[test]
    fn point_gibs_spin_like_init_point_gib_and_ragdoll_shooters_shoot_raggibs() {
        let mut point = world("0", "1");
        point.entities[0]
            .properties
            .retain(|(k, _)| k != "Simulation");
        let mut shooters = EnvShooters::default();
        shooters.spawn(&point);
        shooters.shoot(0, 0.);
        shooters.think(0., pose);
        let spin = shooters.shots[0].angular_degrees;
        assert_eq!(spin.x, 0., "no roll");
        assert!((100. ..=200.).contains(&spin.y) && (100. ..=300.).contains(&spin.z));
        let mut ragdoll = world("0", "1");
        ragdoll.entities[0]
            .properties
            .push(("simulation".into(), "2".into()));
        ragdoll.entities[0]
            .properties
            .retain(|(k, _)| k != "Simulation");
        assert_eq!(ragdoll_models(&ragdoll), ["models/gibs/metal_gib1.mdl"]);
        shooters.spawn(&ragdoll);
        assert!(shooters.shoot(0, 0.));
        let turned = |_: usize| {
            Some((
                Vec3::Z * 10.,
                crate::physics::angles(Vec3::new(0., 90., 0.)),
            ))
        };
        assert_eq!(shooters.think(0., turned), vec![0], "one ragdoll, used up");
        assert!(shooters.shots.is_empty(), "no gib");
        let shot = &shooters.ragdolls[0];
        assert_eq!(
            (shot.origin, shot.model.as_str()),
            (Vec3::Z * 10., "models/gibs/metal_gib1.mdl")
        );
        assert!(
            (shot.angles - Vec3::new(0., 90., 0.)).length() < 1e-3,
            "{:?}",
            shot.angles
        );
        // CreateRagGib's force: direction x speed x the assumed mass of 200.
        assert!((shot.force.length() - 200. * 200.).abs() < 1.);
        assert!(shot.force.y > 0., "along the turned shooter's forward");
    }

    #[test]
    fn repeatable_shooters_refill_and_strict_remove_fades() {
        let mut shooters = EnvShooters::default();
        shooters.spawn(&world("5", "1"));
        shooters.shoot(0, 0.);
        assert!(shooters.think(0., pose).is_empty());
        assert!(
            shooters.think(5., pose).is_empty(),
            "stopped until shot again"
        );
        assert_eq!(shooters.shots.len(), 1);
        let fade = shooters.shots[0].fade_time;
        assert!((23.75..=26.25).contains(&fade), "25 s ± 5%: {fade}");
        assert!(shooters.shoot(0, 6.));
        shooters.think(6., pose);
        assert_eq!(shooters.shots.len(), 2);
    }
}
