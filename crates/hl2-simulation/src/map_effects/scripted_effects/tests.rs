use super::*;

const TRAIL: &str = r#"
effect "ring"
{
	type "trail"
	material "Sprites/tp_beam001.vmt"
	attachment "Particle1"
	color "255 0 255 128"
	scale 4
	fadetime .5
	stopfollowonkill 1
}
effect "ball" // comment
{
	type "sprite"
	material "sprites/glow01.vmt"
	attachment "Particle2"
	color "0 255 255 100"
	scale 0.5
	fadetime 2
}"#;

#[test]
fn the_script_file_names_its_effects() {
    let elements = parse(TRAIL);
    assert_eq!(elements.len(), 2);
    let ring = &elements[0];
    assert!(ring.trail && ring.stays && ring.name == "ring");
    assert_eq!(ring.material, "sprites/tp_beam001");
    assert_eq!(
        (ring.scale, ring.fade, ring.resolution),
        (4., 0.5, 1. / 64.)
    );
    let ball = &elements[1];
    assert!(!ball.trail && !ball.stays);
    assert_eq!(
        (ball.color, ball.attachment.as_str()),
        ([0, 255, 255, 100], "Particle2")
    );
}

#[test]
fn a_trail_grows_as_it_moves_and_dies_from_its_old_end() {
    let element = &parse(TRAIL)[0];
    let mut live = Live {
        element: 0,
        stopped: None,
        place: Vec3::ZERO,
        points: VecDeque::new(),
    };
    for step in 0..=40 {
        live.place = Vec3::X * step as f32 * 5.;
        live.lengthen(element, f64::from(step) * 0.05);
    }
    // Half a second is ten steps of five units.
    assert_eq!(live.points.len(), 10);
    let eye = Vec3::new(200., -100., 0.);
    let ribbon = |live: &Live, now: f64| {
        let mut corners = Vec::new();
        live.ribbon(element, eye, now, &mut corners);
        corners
    };
    let corners = ribbon(&live, 2.);
    assert_eq!(corners.len(), 40);
    // Four units wide, facing the eye, faint at its old end.
    assert!((corners[0].position.z - corners[1].position.z).abs() > 3.99);
    assert!(corners[0].color[3] < 20 && corners[39].color[3] == 128);
    assert!((corners[39].uv[1] - corners[0].uv[1] - 45. / 64.).abs() < 1e-3);
    // Stopped, it fades beside that.
    live.stopped = Some(2.);
    assert_eq!(ribbon(&live, 2.25)[39].color[3], 64);
    // Without a move there is no new point.
    live.lengthen(element, 2.05);
    assert_eq!(live.points.len(), 9);
}

/// Alyx in the teleporter: 38 effects run at once, and all of them end.
#[test]
#[ignore = "requires an installed owned Half-Life 2 copy"]
fn owned_teleporter_circles_alyx() {
    let game = source_assets::install::discover().unwrap();
    let vfs = Vfs::mount_game(&game, "hl2").unwrap();
    let data = std::fs::read(game.join("hl2/maps/d1_trainstation_05.bsp")).unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
    let mut world = bsp.world("d1_trainstation_05").unwrap();
    assert_eq!(path_effects::append_rigs(&mut world, &vfs), [""; 0]);
    let mut errors = Vec::new();
    let mut effects = ScriptedEffects::load(&vfs, &world, &mut errors);
    assert_eq!(errors, [""; 0]);
    assert_eq!(
        effects.materials().into_iter().collect::<Vec<_>>(),
        ["sprites/glow01", "sprites/tp_beam001"]
    );
    let mut visuals = crate::projectile_visuals::ProjectileVisuals::new(&vfs);
    for name in effects.materials() {
        visuals.add_animated_sprite(&vfs, name);
        // Both are added to what is behind them (kRenderTransAdd).
        assert_eq!(visuals.sprites[name].kind, 3, "{name}");
        assert_eq!(visuals.sprites[name].look.repeats, [true; 2], "{name}");
        println!("{name}: {:?}", visuals.sprites[name].look);
    }
    let mut scene = Scene::new(&world);
    let named = |name: &str| {
        let mut entities = world.entities.iter();
        entities
            .position(|e| e.get("targetname") == Some(name))
            .unwrap()
    };
    let alyx = named("alyx_trails_effects_1");
    (scene.map_effects.paths).set_sequence(&world, alyx, "teleport", 0.);
    let eye = Eye {
        position: scene.states[alyx].origin + Vec3::X * 200.,
        forward: Vec3::NEG_X,
        right: Vec3::Y,
        up: Vec3::Z,
    };
    let (mut most, mut corners, mut slowest) = (0, 0, 0.);
    for step in 0..1500 {
        scene.time = f64::from(step) * 0.015;
        let begun = std::time::Instant::now();
        effects.update(&scene, &world);
        let trails = effects.trails(eye);
        slowest = begun.elapsed().as_secs_f32().max(slowest) * 1.;
        corners = trails.values().map(Vec::len).sum::<usize>().max(corners);
        most = effects.live().count().max(most);
        if step % 100 == 0 {
            println!("{:.1} s: {} live", scene.time, effects.live().count());
        }
    }
    println!(
        "at most {most} live, {} pieces, {:.2} ms",
        corners / 4,
        slowest * 1000.
    );
    assert!(most >= 30 && corners > 0, "{most}");
    assert_eq!(effects.live().count(), 0);
}
