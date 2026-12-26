use super::*;
use crate::sounds::PatchOp;

fn entity(pairs: &[(&str, &str)]) -> Entity {
    Entity {
        properties: pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }
}

pub(super) fn world(entities: &[&[(&str, &str)]]) -> World {
    World {
        entities: entities.iter().map(|pairs| entity(pairs)).collect(),
        ..World::default()
    }
}

const STEP: f32 = 0.015;

pub(super) fn run(scene: &mut Scene, world: &World, seconds: f32) {
    for _ in 0..(seconds / STEP).round() as usize {
        scene.tick(world, Vec3::ZERO, STEP);
    }
}

/// d1_canals_01's flare_flash, a dust puff and an explosion with d1_canals_01a's material.
#[test]
fn the_bursts_of_a_map_reach_the_particles_with_their_keys() {
    let world = world(&[
        &[
            ("classname", "env_muzzleflash"),
            ("targetname", "flare_flash"),
            ("scale", "2"),
            ("angles", "-90 0 0"),
            ("origin", "10 20 30"),
        ],
        &[
            ("classname", "env_dustpuff"),
            ("targetname", "dust"),
            ("scale", "120"),
            ("speed", "20"),
            ("angles", "0 180 0"),
        ],
        &[
            ("classname", "env_ar2explosion"),
            ("targetname", "blast"),
            ("material", "particle/particle_smokegrenade"),
        ],
    ]);
    let mut scene = Scene::new(&world);
    scene.send_delayed(0, "Fire", "", 0.);
    scene.send_delayed(1, "SpawnDust", "", 0.);
    scene.send_delayed(2, "Explode", "", 0.);
    run(&mut scene, &world, 0.03);
    let kinds: Vec<_> = scene.impact_effects.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            EffectKind::MapMuzzleFlash,
            EffectKind::DustPuff([128; 3]),
            EffectKind::Ar2Dust(DustMaterial::SmokeGrenade),
        ]
    );
    let flash = scene.impact_effects[0];
    assert_eq!(
        (flash.magnitude, flash.position),
        (2., Vec3::new(10., 20., 30.))
    );
    assert!((flash.normal - Vec3::Z).length() < 1e-5, "it points up");
    let dust = scene.impact_effects[1];
    assert_eq!((dust.magnitude, dust.radius), (20., 120.));
    assert!((dust.normal + Vec3::X).length() < 1e-5);
}

/// The flares of d1_canals_01: off at the start, burning for `Start 10`, lighting models only
/// without the flag 1.
fn flare(flags: &str) -> World {
    world(&[&[
        ("classname", "env_flare"),
        ("targetname", "apc_flare"),
        ("spawnflags", flags),
        ("scale", "1.5"),
        ("duration", "500"),
        ("origin", "0 0 100"),
    ]])
}

fn view(time: f64) -> View {
    View {
        eye: Vec3::new(-200., 0., 100.),
        right: Vec3::NEG_Y,
        up: Vec3::Z,
        time,
    }
}

#[test]
fn a_flare_burns_ten_seconds_smokes_lights_and_dims() {
    let world = flare("12");
    let mut scene = Scene::new(&world);
    run(&mut scene, &world, 0.3);
    let mut quads = Vec::new();
    let now = scene.time;
    scene
        .map_effects
        .quads(&scene, view(now), |_| true, &mut quads);
    assert!(quads.is_empty(), "it starts off");
    assert_eq!(scene.map_effects.flares.lights(now, 0.).count(), 0);
    scene.sounds.clear();
    scene.send_delayed(0, "Start", "10", 0.);
    run(&mut scene, &world, 1.);
    let ops: Vec<_> = scene.sounds.iter().filter_map(|s| s.patch).collect();
    assert!(ops.contains(&PatchOp::Play {
        volume: 0.,
        pitch: 60.
    }));
    assert!(ops.contains(&PatchOp::Volume {
        volume: 0.8,
        seconds: 2.
    }));
    let now = scene.time;
    scene
        .map_effects
        .quads(&scene, view(now), |_| true, &mut quads);
    let of = |quads: &[Quad], name: &str| quads.iter().filter(|q| q.material == name).count();
    assert_eq!(of(&quads, "effects/redflare"), 1);
    assert_eq!(of(&quads, "effects/yellowflare_noz"), 1);
    let puffs = of(&quads, "particle/particle_noisesphere");
    assert!((7..=8).contains(&puffs), "{puffs} puffs");
    let light = scene.map_effects.flares.lights(now, 0.).next();
    assert!(light.is_some());
    // Its glows hide behind walls, its smoke does not.
    quads.clear();
    scene
        .map_effects
        .quads(&scene, view(now), |_| false, &mut quads);
    assert_eq!(of(&quads, "effects/redflare"), 0);
    // Burnt out: removed, its sound destroyed.
    run(&mut scene, &world, 9.3);
    assert!(scene.states[0].killed);
    assert_eq!(
        scene.sounds.last().and_then(|s| s.patch),
        Some(PatchOp::Destroy)
    );
    quads.clear();
    let now = scene.time;
    scene
        .map_effects
        .quads(&scene, view(now), |_| true, &mut quads);
    assert_eq!(of(&quads, "effects/redflare"), 0);
}

#[test]
fn a_flare_without_light_or_end_keeps_burning_and_a_launched_one_flies() {
    let world = flare("13");
    let mut scene = Scene::new(&world);
    scene.send_delayed(0, "Launch", "1100", 0.);
    run(&mut scene, &world, 0.3);
    assert_eq!(scene.map_effects.flares.lights(scene.time, 0.).count(), 0);
    let at = scene.states[0].origin;
    assert!(at.x > 250. && at.z < 100., "{at}");
    run(&mut scene, &world, 12.);
    assert!(!scene.states[0].killed, "SF_FLARE_INFINITE");
}

#[test]
fn a_wash_throws_a_piece_at_once_then_one_a_second_and_uses_the_shooter_up() {
    let world = world(&[&[
        ("classname", "env_rotorshooter"),
        ("shootmodel", "models/props_junk/PopCan01a.mdl"),
        ("m_iGibs", "3"),
        ("m_flVelocity", "200"),
        ("m_flVariance", "0.15"),
        ("m_flGibLife", "4"),
        ("rotortime", "1"),
        ("rotortimevariance", "0.3"),
    ]]);
    let mut shooters = rotor_shooter::RotorShooters::default();
    shooters.spawn(&world);
    let mut seed = 7;
    let mut wash = |shooters: &mut rotor_shooter::RotorShooters, now: f64| {
        shooters.wash(0, Vec3::ZERO, (5., now), Vec3::X * 40., &mut seed)
    };
    assert!(!wash(&mut shooters, 5.));
    assert_eq!(shooters.shots.len(), 1);
    let shot = &shooters.shots[0];
    assert!((shot.velocity.length() - 200.).abs() < 1e-3 && shot.velocity.x > 150.);
    assert_eq!(shot.life, 4.);
    assert!(!wash(&mut shooters, 5.5));
    assert_eq!(shooters.shots.len(), 1, "the same wash waits rotortime");
    assert!(!wash(&mut shooters, 6.31));
    assert!(wash(&mut shooters, 7.62), "the third piece was the last");
    assert_eq!(shooters.shots.len(), 3);
    assert_eq!(shooters.ids().count(), 0);
}
