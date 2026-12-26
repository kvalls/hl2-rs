use super::*;
use modkit_core::BrushModel;

const SIDE: f32 = 400.;

/// A room of smoke, four puffs of 100 units wide each way, whose lowest layer is in the floor.
fn world(keys: &[(&str, &str)]) -> World {
    let mut properties: Vec<_> = [
        ("classname", "func_smokevolume"),
        ("model", "*1"),
        ("material", "Particle/Particle_NoiseSphere"),
        ("Color1", "0 0 0"),
        ("Color2", "255 255 255"),
        ("Density", ".5"),
        ("DensityRampSpeed", "1"),
        ("ParticleDrawWidth", "120"),
        ("ParticleSpacingDistance", "100"),
        ("MovementSpeed", "10"),
        ("RotationSpeed", "10"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    for (key, value) in keys {
        properties.retain(|(k, _)| k != key);
        properties.push(((*key).to_owned(), (*value).to_owned()));
    }
    let far = Vec3::splat(2000.);
    World {
        entities: vec![Entity { properties }],
        brush_models: vec![BrushModel {
            id: 1,
            mins: Vec3::ZERO,
            maxs: Vec3::splat(SIDE),
            ..Default::default()
        }],
        brushes: vec![
            Brush::cuboid(-far, far.with_z(80.), CONTENTS_SOLID),
            Brush::cuboid(far, far * 2., CONTENTS_SOLID),
        ],
        ..Default::default()
    }
}

fn eye(forward: Vec3) -> Eye {
    Eye {
        position: Vec3::new(-500., 200., 200.),
        forward,
        right: forward.cross(Vec3::Z),
        up: Vec3::Z,
    }
}

struct Stage {
    world: World,
    scene: Scene,
    physics: Physics,
    smoke: SmokeVolumes,
}

fn stage(keys: &[(&str, &str)]) -> Stage {
    let world = world(keys);
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let smoke = SmokeVolumes::new(&scene, &world);
    Stage {
        world,
        scene,
        physics,
        smoke,
    }
}

impl Stage {
    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.05).round() as usize {
            self.scene.time += 0.05;
            self.smoke.update(&self.scene, &self.world, &self.physics);
        }
    }
    fn sheets(&self, forward: Vec3) -> Vec<Sheet> {
        let mut draws = self.smoke.draws(&self.scene, eye(forward));
        draws.next().map_or(vec![], |(.., sheets)| sheets)
    }
}

#[test]
fn puffs_hang_in_the_open_and_thin_out_near_what_is_solid() {
    let mut stage = stage(&[("MovementSpeed", "0"), ("RotationSpeed", "0")]);
    assert_eq!(
        materials(&stage.world).into_iter().collect::<Vec<_>>(),
        ["particle/particle_noisesphere"]
    );
    // The floor's brush reaches into the volume, the far one does not.
    assert_eq!(stage.smoke.volumes[0].solid, [0]);
    stage.run(0.3);
    let volume = &stage.smoke.volumes[0];
    assert_eq!((volume.count, volume.places.len()), (IVec3::splat(4), 64));
    let layer = |z: usize| volume.places[z * 16].as_ref();
    assert!(layer(0).is_none());
    // 70 units over the floor is more than half a puff's width: all of it is there.
    assert_eq!((layer(1).unwrap().fade, layer(3).unwrap().fade), (1., 1.));
    assert_eq!(thinned(30., 60.), 0.125);
    // No light data: half light, in gamma.
    let sheets = stage.sheets(Vec3::X);
    assert_eq!(sheets.len(), 48);
    let brightest = sheets.iter().map(|s| s.color[0]).max().unwrap();
    assert!((150..=186).contains(&brightest), "{brightest}");
    assert!(sheets.iter().all(|s| s.color[3] == 127));
    let across = sheets[0].positions[0].distance(sheets[0].positions[2]);
    assert!((across - 120. * 2f32.sqrt()).abs() < 0.01, "{across}");
    // Behind the eye there is nothing.
    assert!(stage.sheets(Vec3::NEG_X).is_empty());
}

#[test]
fn neighbours_change_places_and_nothing_gets_lost() {
    let mut stage = stage(&[]);
    stage.run(60.);
    let volume = &stage.smoke.volumes[0];
    let puffs = volume.places.iter().flatten().count();
    assert_eq!(puffs, 48);
    let trades = |i: usize| volume.places[i].as_ref().and_then(|p| p.trade);
    let mut moving = 0;
    for index in 0..64 {
        let Some((other, clock, time)) = trades(index) else {
            continue;
        };
        moving += 1;
        // Both know of each other, and it lasts 5 to 10 seconds.
        assert_eq!(trades(other), Some((index, clock, time)));
        assert!((4.9..=9.91).contains(&time) && clock <= time);
        let steps = volume.cell(index) - volume.cell(other);
        assert_eq!(steps.abs().max_element(), 1);
    }
    assert!(moving >= 40, "{moving}");
}

#[test]
fn its_density_follows_what_the_map_sets() {
    let mut stage = stage(&[("Density", "0")]);
    stage.run(1.);
    assert!(stage.sheets(Vec3::X).is_empty());
    let smoke = &mut stage.scene.map_effects.smoke;
    assert!(smoke.input(0, "setdensity", 0.5));
    assert!(!smoke.input(0, "setcolor", 0.5) && !smoke.input(7, "setdensity", 0.5));
    stage.run(0.25);
    let alpha = |stage: &Stage| stage.sheets(Vec3::X)[0].color[3];
    assert_eq!(alpha(&stage), 64);
    stage.run(1.);
    assert_eq!(alpha(&stage), 127);
    stage.scene.states[0].killed = true;
    assert!(stage.sheets(Vec3::X).is_empty());
}

#[test]
fn an_emissive_volume_adds_its_colour_to_the_light() {
    let keys = [
        ("spawnflags", "1"),
        ("Color1", "255 0 0"),
        ("Color2", "255 0 0"),
    ];
    let mut stage = stage(&keys);
    stage.run(0.3);
    let half = (0.5f32.powf(1. / 2.2) * 254.9).round() as u8;
    assert_eq!(stage.sheets(Vec3::X)[0].color[..3], [255, half, half]);
}

/// The hall of the second map, Kleiner's yard and the shanty town of the canals.
#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn owned_smoke_of_three_maps_hangs_where_it_is_open() {
    let game = source_assets::install::discover().unwrap();
    for (map, volumes, most) in [
        ("d1_trainstation_02", 1, 4_usize),
        ("d1_trainstation_05", 8, 415),
        ("d1_canals_05", 11, 194),
    ] {
        let data = std::fs::read(game.join(format!("hl2/maps/{map}.bsp"))).unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
        let mut world = bsp.world(map).unwrap();
        world.lighting = bsp.model_lighting().ok().map(std::sync::Arc::new);
        let scene = Scene::new(&world);
        let physics = Physics::new(&world);
        let smoke = SmokeVolumes::new(&scene, &world);
        let mut stage = Stage {
            world,
            scene,
            physics,
            smoke,
        };
        let begun = std::time::Instant::now();
        stage.run(0.05 * most.div_ceil(PLACED_AT_ONCE) as f64);
        let placed = begun.elapsed().as_secs_f32() * 1000.;
        let all = &stage.smoke.volumes;
        assert_eq!(all.len(), volumes, "{map}");
        assert_eq!(all.iter().map(|v| v.places.len()).sum::<usize>(), most);
        for v in all {
            let hung: Vec<_> = v.places.iter().flatten().collect();
            let mean = |f: &dyn Fn(&Place) -> f32| {
                hung.iter().map(|p| f(p)).sum::<f32>() / hung.len().max(1) as f32
            };
            let seen = hung.iter().filter(|p| p.fade > 0.05).count();
            let light = mean(&|p| p.light.element_sum() / 3.);
            println!(
                "{map} {}: {} of {} puffs hang, {seen} show, fade {:.2}, light {light:.2}, brushes {}",
                v.id,
                hung.len(),
                v.total(),
                mean(&|p| p.fade),
                v.solid.len(),
            );
        }
        let shown = |v: &Volume| v.places.iter().flatten().any(|p| p.fade > 0.05);
        assert!(all.iter().any(shown), "{map}");
        let begun = std::time::Instant::now();
        stage.run(5.);
        println!(
            "{map}: placed in {placed:.1} ms, then {:.3} ms a frame",
            begun.elapsed().as_secs_f32() * 10.
        );
    }
}
