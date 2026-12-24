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
