//! Replays thrown grenades of the retail game (positions read on d1_trainstation_02) through ours.
//! The retail spin is random, and a little of it changes every bounce: each throw runs with many
//! spins, and the nearest tenth of them must stay near it. A roll has none; where in a step it
//! passes the edge of the platform varies instead.

use super::{Ballistics, ProjectileKind, ProjectileSpawn, Projectiles, FRAG_MODEL};
use crate::entities::Scene;
use crate::gameplay::{frag_launch, FragThrow};
use crate::physics::Physics;
use glam::Vec3;
use modkit_core::World;
use std::sync::OnceLock;

type Sample = (f32, [f32; 3]);
/// A throw: from this eye along pitch and yaw; the grenade appeared `delay` after the key.
struct Throw {
    kind: FragThrow,
    eye: Vec3,
    aim: (f32, f32),
    delay: f32,
    samples: &'static [Sample],
}
const SPINS: usize = 61;
const HALL: Vec3 = Vec3::new(-3104., -2018., 128.);

/// The map with its models and the grenade's solid, read once for all throws.
fn station() -> &'static World {
    static WORLD: OnceLock<World> = OnceLock::new();
    WORLD.get_or_init(|| {
        let name = "d1_trainstation_02";
        let game = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
        let data = vfs.read(&format!("maps/{name}.bsp")).unwrap().unwrap();
        let mut world = (source_assets::bsp::Bsp::parse(&data).unwrap())
            .world(name)
            .unwrap();
        source_assets::models::append_models(&mut world, &vfs);
        source_assets::bone_followers::resolve(&mut world, &vfs);
        source_assets::models::append_model_physics(&mut world, &vfs, FRAG_MODEL).unwrap();
        world
    })
}

impl Throw {
    /// The root mean square distance to the retail samples with this spin.
    fn error(&self, spin: f32) -> f32 {
        let track = self.fly(station(), spin);
        let at = |t: f32| {
            let i = track.iter().position(|(tt, _)| *tt >= t);
            let i = i.unwrap_or(track.len() - 1).max(1);
            let ((t0, p0), (t1, p1)) = (track[i - 1], track[i]);
            p0.lerp(p1, ((t - t0) / (t1 - t0).max(1e-6)).clamp(0., 1.))
        };
        let mut sum = 0.;
        for &(t, native) in self.samples {
            let (ours, native) = (at(t - self.delay + 0.015), Vec3::from_array(native));
            if std::env::var_os("FRAG_REPLAY_VERBOSE").is_some() {
                let off = ours.distance(native);
                println!("  spin {spin} t {t} ours {ours:.1} native {native} off {off:.1}");
            }
            sum += ours.distance_squared(native);
        }
        (sum / self.samples.len() as f32).sqrt()
    }

    fn fly(&self, world: &World, spin: f32) -> Vec<(f32, Vec3)> {
        let mut scene = Scene::new(world);
        let mut physics = Physics::new(world);
        // The station's doors stand where the map puts them, bone by bone.
        for (id, s) in scene.states.iter().enumerate() {
            physics.set_entity(id, s.origin, s.rotation, s.collides());
        }
        crate::posed_colliders::pose(world, &scene, &mut physics);
        physics.refresh_queries();
        physics.tick(0.015);
        let (p, y) = (self.aim.0.to_radians(), self.aim.1.to_radians());
        let forward = Vec3::new(p.cos() * y.cos(), p.cos() * y.sin(), -p.sin());
        let feet = self.eye.with_z(64.);
        let (position, velocity, angular_velocity, angles) = frag_launch(
            &physics,
            self.kind,
            self.eye,
            forward,
            Vec3::ZERO,
            feet,
            Some(Vec3::Z),
            spin,
        );
        let mut projectiles = Projectiles::default();
        let spawn = ProjectileSpawn {
            angles: Some(angles),
            angular_velocity,
            ..ProjectileSpawn::basic(
                ProjectileKind::FragGrenade,
                position,
                velocity,
                0.,
                Ballistics {
                    damage: 125.,
                    radius: 250.,
                    mass: 0.,
                    lifetime: 3.2,
                },
            )
        };
        projectiles.spawn(spawn, &mut scene);
        let mut track = vec![(0., position)];
        for tick in 1..200 {
            let time = tick as f32 * 0.015;
            scene.time = f64::from(tick) * 0.015;
            let player = Vec3::splat(9999.);
            projectiles.tick(world, &mut scene, &mut physics, player, false, 0.015);
            physics.tick(0.015);
            scene.sounds.clear();
            if let Some(f) = projectiles.active.first() {
                track.push((time, f.position));
            }
        }
        track
    }

    /// How far the nearest tenth of all spins is off at most.
    fn nearest(&self) -> f32 {
        let spins = (0..SPINS).map(|n| 2. * n as f32 / (SPINS - 1) as f32 - 1.);
        let mut errors: Vec<f32> = Vec::from_iter(spins.map(|spin| {
            if self.kind != FragThrow::Roll {
                return self.error(spin);
            }
            let yaw = self.aim.1.to_radians();
            let eye = self.eye + Vec3::new(yaw.cos(), yaw.sin(), 0.) * spin * 5.;
            Throw { eye, ..*self }.error(0.)
        }));
        errors.sort_by(f32::total_cmp);
        println!("off by {errors:.0?}");
        errors[SPINS / 10]
    }
}

const LOB: &[Sample] = &[
    (0.195, [-3060.6, -2042.3, 98.5]),
    (0.36, [-3014.4, -2059.3, 67.6]),
    (0.537, [-2982.2, -2066.6, 68.9]),
    (0.688, [-2958.1, -2068.5, 69.7]),
    (0.897, [-2926.1, -2068.6, 61.4]),
    (1.059, [-2901.4, -2068.5, 38.0]),
    (1.207, [-2881.3, -2065.5, 27.2]),
    (1.355, [-2859.0, -2060.9, 13.5]),
    (1.524, [-2845.1, -2059.5, 2.1]),
    (2.257, [-2842.8, -2071.9, 2.1]),
];
#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn owned_frag_lob_follows_native_samples() {
    let throw = Throw {
        kind: FragThrow::Lob,
        eye: HALL,
        aim: (25., -20.),
        delay: 0.092,
        samples: LOB,
    };
    // Half of all spins end within 64 units, 71 before each corner landed by itself.
    let off = throw.nearest();
    assert!(off < 40., "{off}");
}

const ROLL: &[Sample] = &[
    (0.209, [-3013.6, -2050.9, 66.5]),
    (0.346, [-2940.1, -2077.7, 67.2]),
    (0.517, [-2855.0, -2108.8, 53.5]),
    (0.697, [-2767.8, -2140.6, 21.5]),
    (0.837, [-2713.0, -2158.1, 3.5]),
    (0.969, [-2669.9, -2167.8, -0.7]),
    (1.113, [-2630.4, -2175.8, -1.3]),
    (1.299, [-2591.9, -2182.9, -1.6]),
    (1.458, [-2564.1, -2188.8, -1.1]),
    (1.601, [-2546.6, -2196.0, -1.3]),
    (1.746, [-2532.2, -2206.3, -1.8]),
    (1.893, [-2519.6, -2216.4, -1.7]),
    (2.091, [-2504.1, -2227.2, -1.8]),
    (2.253, [-2495.4, -2235.8, -1.7]),
];
#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn owned_frag_roll_follows_native_samples() {
    let throw = Throw {
        kind: FragThrow::Roll,
        eye: HALL.with_z(92.),
        aim: (25., -20.),
        delay: 0.092,
        samples: ROLL,
    };
    let off = throw.nearest();
    assert!(off < 30., "{off}");
}

const HIGH: &[Sample] = &[
    (0.199, [-2954.4, -2080.9, 231.4]),
    (0.374, [-2807.1, -2134.6, 315.8]),
    (0.524, [-2695.9, -2175.1, 365.2]),
    (0.678, [-2593.6, -2212.2, 397.7]),
    (0.847, [-2489.1, -2250.2, 416.1]),
    (1.027, [-2382.3, -2289.2, 416.8]),
    (1.166, [-2298.1, -2319.8, 402.9]),
    (1.335, [-2210.7, -2351.5, 373.4]),
];
#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn owned_frag_high_follows_native_samples() {
    let throw = Throw {
        kind: FragThrow::Throw,
        eye: HALL,
        aim: (-30., -20.),
        delay: 0.045,
        samples: HIGH,
    };
    let off = throw.nearest();
    assert!(off < 6., "{off}");
}

const PLAZA: &[Sample] = &[
    (0.961, [-2287.2, -1852.6, 143.0]),
    (1.443, [-2060.8, -1796.1, 29.4]),
    (1.927, [-2074.0, -1769.5, 26.1]),
    (2.425, [-2087.1, -1751.8, 18.1]),
    (2.887, [-2098.9, -1747.5, 18.1]),
];
#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn owned_frag_plaza_follows_native_samples() {
    let throw = Throw {
        kind: FragThrow::Throw,
        eye: HALL,
        aim: (-10., 12.),
        delay: 0.045,
        samples: PLAZA,
    };
    let off = throw.nearest();
    assert!(off < 35., "{off}");
}

const WALL: &[Sample] = &[
    (0.661, [-3157.6, -2002.0, 163.5]),
    (1.639, [-3134.0, -1999.3, 66.2]),
    (2.085, [-3123.3, -1992.8, 66.1]),
];
#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn owned_frag_wall_follows_native_samples() {
    let throw = Throw {
        kind: FragThrow::Throw,
        eye: Vec3::new(-3000., -1998., 128.),
        aim: (0., 180.),
        delay: 0.045,
        samples: WALL,
    };
    let off = throw.nearest();
    assert!(off < 52., "{off}");
}
