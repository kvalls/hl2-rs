use super::*;
use crate::map_effects::tests::{run, world};

fn view(time: f64) -> View {
    View {
        eye: Vec3::new(-400., 0., 0.),
        right: Vec3::NEG_Y,
        up: Vec3::Z,
        time,
    }
}

/// How many sprites of each material a core shows.
fn shown(scene: &Scene, id: usize) -> Vec<(&'static str, usize)> {
    let sprites = scene.map_effects.cores.sprites(view(scene.time), |_| true);
    let of_core = sprites.iter().filter(|((core, _), _)| *core == id);
    of_core.map(|((_, m), c)| (*m, c.len() / 4)).collect()
}

/// d3_c17_10b's generator burns from the start; d3_citadel_01's stasis core is told to.
#[test]
fn a_core_charges_discharges_and_dies_down() {
    let world = world(&[
        &[
            ("classname", CORE),
            ("scale", "1.5"),
            ("spawnflags", "3"),
            ("angles", "-90 0 0"),
        ],
        &[("classname", CORE), ("scale", "2"), ("angles", "0 0 0")],
    ]);
    let mut scene = Scene::new(&world);
    run(&mut scene, &world, 1.);
    // SF_ENERGYCORE_NO_PARTICLES: three glows a tick for 0.2 s, no specks.
    let burning = shown(&scene, 0);
    assert_eq!(burning.len(), 2, "{burning:?}");
    assert!((26..=30).contains(&burning[0].1) && (12..=15).contains(&burning[1].1));
    assert!(shown(&scene, 1).is_empty());
    // Behind a wall it shows nothing.
    let cores = &scene.map_effects.cores;
    assert!(cores.sprites(view(scene.time), |_| false).is_empty());
    scene.send_delayed(1, "StartCharge", "2", 0.);
    run(&mut scene, &world, 1.);
    let half = shown(&scene, 1);
    assert!(half.len() == 1 && half[0].1 > 30, "{half:?}");
    // Half of the time is half of the size: 4 and 8 units, and the double at their end.
    let core = &scene.map_effects.cores.cores[&1];
    let glow = core.particles.iter().rev().find(|p| !p.drawn_in).unwrap();
    assert!((6..=8).contains(&glow.sizes[0]) && glow.sizes[1] == glow.sizes[0] * 2);
    scene.send_delayed(1, "StartDischarge", "", 0.);
    run(&mut scene, &world, 1.);
    let materials: Vec<_> = shown(&scene, 1).iter().map(|s| s.0).collect();
    assert_eq!(materials, [RING, DARK, MUZZLE]);
    // The specks fly to the core.
    let core = &scene.map_effects.cores.cores[&1];
    let mean = |old: bool| {
        let specks = core.particles.iter().filter(|p| p.drawn_in);
        let aged = specks.filter(|p| (scene.time - p.born > 0.35) == old);
        let far: Vec<f32> = aged.map(|p| p.position.length()).collect();
        far.iter().sum::<f32>() / far.len() as f32
    };
    assert!(mean(true) < mean(false), "{} {}", mean(true), mean(false));
    scene.send_delayed(1, "Stop", "1", 0.);
    run(&mut scene, &world, 0.6);
    let dying: Vec<_> = shown(&scene, 1).iter().map(|s| s.0).collect();
    assert_eq!(dying, [MUZZLE]);
    run(&mut scene, &world, 1.2);
    assert!(shown(&scene, 1).is_empty());
    // A killed one goes out at once.
    scene.send_delayed(0, "Kill", "", 0.);
    run(&mut scene, &world, 0.05);
    assert!(shown(&scene, 0).is_empty());
}

/// The largest cores of the maps have scale 128: SimpleParticle's sizes are bytes.
#[test]
fn sizes_wrap_round_at_256() {
    assert_eq!([12.9, 160., 320., 2048.].map(byte), [12, 160, 64, 0]);
}

/// The panels of d2_prison_06: charge for half a second, strike for another.
#[test]
fn alyx_s_tool_strikes_its_target() {
    let world = world(&[
        &[("classname", TOOL), ("targetname", "tool")],
        &[
            ("classname", "info_target"),
            ("targetname", "lock"),
            ("origin", "0 60 0"),
        ],
    ]);
    let mut scene = Scene::new(&world);
    scene.send_delayed(0, "SetTargetEnt", "lock", 0.);
    scene.send_delayed(0, "StartCharge", ".5", 0.);
    scene.send_delayed(0, "StartDischarge", "", 0.5);
    scene.send_delayed(0, "Stop", "0", 1.);
    let beam = |scene: &Scene| {
        let mut quads = Vec::new();
        scene
            .map_effects
            .quads(scene, view(scene.time), |_| true, &mut quads);
        quads
    };
    run(&mut scene, &world, 0.4);
    assert!(beam(&scene).is_empty() && shown(&scene, 0)[0].1 >= 2);
    run(&mut scene, &world, 0.4);
    let quads = beam(&scene);
    assert!(quads.len() == 5 && quads.iter().all(|q| q.material == BEAM));
    let width = |q: &Quad| q.positions[0].distance(q.positions[1]);
    let (first, last) = (width(&quads[0]), width(quads.last().unwrap()));
    assert!((first - 8.).abs() < 0.1 && last > 14., "{first} {last}");
    let sparks: Vec<_> = (scene.impact_effects.iter())
        .filter(|e| e.kind == EffectKind::GaussSparks)
        .collect();
    assert_eq!(sparks.len(), 1);
    assert_eq!(sparks[0].position, Vec3::Y * 64.);
    run(&mut scene, &world, 0.6);
    assert!(beam(&scene).is_empty() && shown(&scene, 0).is_empty());
    let sounds: Vec<_> = scene.sounds.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        sounds,
        ["AlyxEmp.Charge", "AlyxEmp.Discharge", "AlyxEmp.Stop"]
    );
}

/// The Citadel's fullest map: eleven cores, all burning.
#[test]
#[ignore = "requires an installed owned Half-Life 2 copy"]
fn owned_cores_of_the_citadel() {
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join("hl2/maps/d3_citadel_03.bsp")).unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
    let world = bsp.world("d3_citadel_03").unwrap();
    let mut cores = EnergyCores::default();
    cores.spawn(&world, 0.);
    assert_eq!(cores.cores.len(), 11);
    let mut scene = Scene::new(&world);
    let (mut seed, mut thought, mut drawn, mut most) = (1, 0., 0., 0);
    for id in cores.cores.keys().copied().collect::<Vec<_>>() {
        cores.input(&world, (id, "startdischarge", ""), 0.);
    }
    for step in 0..400 {
        scene.time = f64::from(step) * 0.015;
        scene.tick_dt = 0.015;
        let begun = std::time::Instant::now();
        cores.think(&scene, &mut seed);
        thought += begun.elapsed().as_secs_f64() / 400.;
        let begun = std::time::Instant::now();
        let sprites = cores.sprites(view(scene.time), |_| true);
        drawn += begun.elapsed().as_secs_f64() / 400.;
        most = sprites.values().map(Vec::len).sum::<usize>().max(most) / 4 * 4;
    }
    println!(
        "{} sprites at most; a tick {:.3} ms, a frame {:.3} ms",
        most / 4,
        thought * 1e3,
        drawn * 1e3
    );
}
