//! Rotating prop doors: where they start, what their inputs do and which way they swing (SDK
//! props.cpp CPropDoorRotating::DoorTeleportToSpawnPosition, basepropdoor's inputs).
use super::*;

/// A door closed at yaw 180 with counters for what it fires, ticked until it rests.
fn door(properties: &[(&str, &str)]) -> (World, Scene) {
    let mut all = vec![
        ("angles", "0 180 0"),
        ("distance", "90"),
        ("speed", "100"),
        ("OnOpen", "opened,Add,1,0,-1"),
        ("OnClose", "closed,Add,1,0,-1"),
        ("OnFullyClosed", "shut,Add,1,0,-1"),
        ("OnLockedUse", "locked,Add,1,0,-1"),
    ];
    all.extend_from_slice(properties);
    let mut entities = vec![entity("prop_door_rotating", "door", &all)];
    for name in ["opened", "closed", "shut", "locked"] {
        entities.push(entity("math_counter", name, &[]));
    }
    let world = World {
        entities,
        ..Default::default()
    };
    let scene = Scene::new(&world);
    (world, scene)
}
fn yaw(scene: &Scene) -> f32 {
    let forward = scene.states[0].rotation * Vec3::X;
    forward.y.atan2(forward.x).to_degrees().rem_euclid(360.)
}
/// (opened, closed, shut, locked) counts.
fn counts(scene: &Scene) -> [f32; 4] {
    [1, 2, 3, 4].map(|id| scene.states[id].value)
}
fn run(world: &World, scene: &mut Scene, seconds: f32) {
    for _ in 0..(seconds / 0.015) as usize {
        scene.tick(world, Vec3::new(500., 0., 0.), 0.015);
    }
}

/// d1_trainstation_01's barney_door_1 stands open at yaw 90 although its spawnpos is 0: the
/// "Starts Open" flag is read before it. Closing it works like any other door.
#[test]
fn a_door_flagged_open_stands_open_forward_and_closes() {
    let (world, mut scene) = door(&[("spawnflags", "34817"), ("spawnpos", "0")]);
    assert!((yaw(&scene) - 90.).abs() < 0.01, "{}", yaw(&scene));
    scene.send(0, "Close", "");
    run(&world, &mut scene, 1.2);
    assert!((yaw(&scene) - 180.).abs() < 0.01, "{}", yaw(&scene));
    assert_eq!(counts(&scene), [0., 1., 1., 0.]);
}

#[test]
fn a_door_starts_open_back_or_ajar_by_its_spawn_position() {
    let (_, back) = door(&[("spawnpos", "2")]);
    assert!((yaw(&back) - 270.).abs() < 0.01, "{}", yaw(&back));
    let (world, mut ajar) = door(&[("spawnpos", "3"), ("ajarangles", "0 165 0")]);
    assert!((yaw(&ajar) - 165.).abs() < 0.01, "{}", yaw(&ajar));
    // It opens the way its opener is not: from ahead of it, back.
    ajar.send(0, "Open", "");
    run(&world, &mut ajar, 2.);
    assert!((yaw(&ajar) - 90.).abs() < 0.01, "{}", yaw(&ajar));
    assert_eq!(counts(&ajar), [1., 0., 0., 0.]);
}

/// CBasePropDoor::OnUse opens a door that stands ajar, even one that Use closes: the way out of
/// d1_trainstation_01.
#[test]
fn use_opens_a_door_that_stands_ajar() {
    let keys = [
        ("spawnpos", "3"),
        ("ajarangles", "0 165 0"),
        ("spawnflags", "8192"),
    ];
    let (world, mut ajar) = door(&keys);
    let user = Some(Vec3::new(-50., 0., 0.));
    ajar.use_prop_door(&world, 0, user, crate::entities::pushers::Blocker::Player);
    run(&world, &mut ajar, 2.);
    assert_eq!(counts(&ajar), [1., 0., 0., 0.]);
    // Open, it closes.
    ajar.use_prop_door(&world, 0, user, crate::entities::pushers::Blocker::Player);
    run(&world, &mut ajar, 2.);
    assert_eq!(counts(&ajar), [1., 1., 1., 0.]);
}

/// InputOpen on a locked or open door, InputClose on a closed one: nothing, no output either.
#[test]
fn inputs_without_effect_fire_nothing() {
    let (world, mut scene) = door(&[]);
    scene.send(0, "Close", "");
    run(&world, &mut scene, 0.1);
    assert_eq!(counts(&scene), [0.; 4]);
    scene.send(0, "Lock", "");
    scene.send(0, "Open", "");
    run(&world, &mut scene, 0.1);
    assert_eq!(counts(&scene), [0.; 4]);
    assert!((yaw(&scene) - 180.).abs() < 0.01);
    scene.send(0, "Unlock", "");
    scene.send(0, "Open", "");
    run(&world, &mut scene, 0.1);
    scene.send(0, "Open", "");
    // Toggle only answers a door at rest.
    scene.send(0, "Toggle", "");
    run(&world, &mut scene, 2.);
    assert_eq!(counts(&scene), [1., 0., 0., 0.]);
}

/// A door named `door` with a sound for everything it does.
fn sounding(class: &str, more: &[(&str, &str)]) -> (World, Scene) {
    let mut pairs = vec![
        ("speed", "100"),
        ("wait", "-1"),
        ("lip", "0"),
        ("distance", "90"),
    ];
    pairs.extend(more);
    let sounds = modkit_core::DoorSounds {
        opening: "opening".into(),
        closing: "closing".into(),
        opened: "opened".into(),
        closed: "closed".into(),
        locked: "locked".into(),
        unlocked: "unlocked".into(),
    };
    let world = World {
        entities: vec![entity(class, "door", &pairs)],
        door_sounds: BTreeMap::from([(0, sounds)]),
        ..Default::default()
    };
    let scene = Scene::new(&world);
    (world, scene)
}

/// The sounds since the last call and of the next `seconds`; one that is stopped has a "-".
fn heard(world: &World, scene: &mut Scene, seconds: f32) -> Vec<String> {
    for _ in 0..(seconds / 0.015) as usize {
        scene.tick(world, Vec3::ZERO, 0.015);
    }
    let name =
        |s: &crate::sounds::SoundRequest| format!("{}{}", if s.stop { "-" } else { "" }, s.name);
    std::mem::take(&mut scene.sounds).iter().map(name).collect()
}

#[test]
fn raw_door_motion_and_handles_use_their_own_channels() {
    use crate::entities::door_sounds::DoorSound;
    for (class, motion) in [
        ("func_door", Some(6)),
        ("func_door_rotating", Some(6)),
        ("func_movelinear", Some(4)),
        ("func_water_analog", Some(4)),
        ("prop_door_rotating", None),
    ] {
        let (mut world, mut scene) = sounding(class, &[]);
        let sounds = world.door_sounds.get_mut(&0).unwrap();
        sounds.opening = "test/move.WAV".into();
        sounds.opened = "test/end.wav".into();
        sounds.locked = "test/handle.wav".into();
        scene.time = 2.;
        scene.door_sound(&world, 0, DoorSound::Moves { open: true });
        scene.door_sound(&world, 0, DoorSound::Arrives { open: true });
        scene.door_sound(&world, 0, DoorSound::Moves { open: false });
        scene.door_sound(&world, 0, DoorSound::Handle { locked: true });
        let channels: Vec<_> = scene
            .sounds
            .iter()
            .filter(|s| !s.stop)
            .map(|s| s.channel)
            .collect();
        assert_eq!(channels, [motion, motion, None, Some(3)], "{class}");
        if class != "prop_door_rotating" {
            let stop = &scene.sounds[1];
            assert!(stop.stop);
            assert_eq!(stop.name, scene.sounds[0].name);
            assert_eq!(stop.emitter, scene.sounds[0].emitter);
        }
    }
}

#[test]
fn a_prop_door_is_heard_at_its_handle_on_its_way_and_at_its_end() {
    let (world, mut scene) = sounding("prop_door_rotating", &[("spawnflags", "8192")]);
    scene.use_entity_at(&world, 0, Vec3::new(50., 0., 0.));
    assert_eq!(
        heard(&world, &mut scene, 3.),
        ["unlocked", "opening", "opened"]
    );
    scene.use_entity_at(&world, 0, Vec3::new(50., 0., 0.));
    assert_eq!(
        heard(&world, &mut scene, 3.),
        ["unlocked", "closing", "-closing", "closed"]
    );
    scene.send(0, "Lock", "");
    heard(&world, &mut scene, 0.1);
    scene.sounds.clear();
    scene.use_entity_at(&world, 0, Vec3::new(50., 0., 0.));
    scene.use_entity_at(&world, 0, Vec3::new(50., 0., 0.));
    let locked = scene.sounds.iter().filter(|s| s.name == "locked").count();
    assert_eq!(locked, 1, "the handle rattles once a second");
}

#[test]
fn a_silent_door_makes_no_sound() {
    let (world, mut scene) = sounding("func_door_rotating", &[("spawnflags", "4096")]);
    scene.send(0, "Open", "");
    assert_eq!(heard(&world, &mut scene, 3.), [""; 0]);
}

/// Kleiner's lift: "down", but its lip is wider than it is thick, so it goes up.
#[test]
fn a_lip_wider_than_the_door_sends_it_the_other_way() {
    let lift = |lip| World {
        entities: vec![entity(
            "func_door",
            "lift",
            &[
                ("model", "*1"),
                ("movedir", "90 0 0"),
                ("lip", lip),
                ("speed", "50"),
                ("wait", "-1"),
            ],
        )],
        brush_models: vec![modkit_core::BrushModel {
            id: 1,
            mins: Vec3::new(-52., -12., -2.),
            maxs: Vec3::new(4., 40., 6.),
            ..Default::default()
        }],
        ..Default::default()
    };
    for (lip, seconds, height) in [("96", 0.9, 44.), ("96", 2., 88.), ("4", 2., -4.)] {
        let world = lift(lip);
        let mut scene = Scene::new(&world);
        scene.send(0, "Open", "");
        run(&world, &mut scene, seconds);
        let state = &scene.states[0];
        let at = (state.origin.z, state.fraction);
        assert!((at.0 - height).abs() < 2., "lip {lip}: {at:?}");
    }
}
