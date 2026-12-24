use super::*;
use crate::grab::GrabController;
use modkit_core::{Brush, BrushModel, Entity, PhysicsSolid, Plane};

fn entity(keys: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: keys.iter().map(own).collect(),
    }
}

fn cube(id: usize, half: f32) -> BrushModel {
    let side = |normal: Vec3| Plane {
        normal,
        distance: half,
    };
    let sides = [Vec3::X, Vec3::Y, Vec3::Z];
    BrushModel {
        id,
        surfaces: Vec::new(),
        brushes: vec![Brush {
            planes: (sides.iter()).flat_map(|n| [side(*n), side(-*n)]).collect(),
            contents: 1,
        }],
        mins: Vec3::splat(-half),
        maxs: Vec3::splat(half),
    }
}

/// Kleiner's power plug (made-up sizes): a box whose motion is off, and the trigger that takes
/// it to its socket.
fn lab(plug: &[(&str, &str)]) -> (World, Scene, Physics, Inventory) {
    let base = [
        ("classname", "func_physbox"),
        ("targetname", "plug"),
        ("model", "*1"),
        ("origin", "0 0 100"),
        ("spawnflags", "98304"),
        ("OnMotionEnabled", "seen,Enable,,0,-1"),
        ("OnPhysGunDrop", "dropped,Enable,,0,-1"),
    ];
    let keys: Vec<_> = (base.iter().copied())
        .filter(|(key, _)| plug.iter().all(|(own, _)| own != key))
        .chain(plug.iter().copied())
        .collect();
    let mut world = World {
        entities: vec![
            entity(&keys),
            entity(&[
                ("classname", "trigger_teleport"),
                ("model", "*2"),
                ("origin", "200 0 100"),
                ("spawnflags", "8"),
                ("filtername", "only_plug"),
                ("target", "socket"),
            ]),
            entity(&[
                ("classname", "filter_activator_name"),
                ("targetname", "only_plug"),
                ("filtername", "plug"),
            ]),
            entity(&[
                ("classname", "info_target"),
                ("targetname", "socket"),
                ("origin", "210 5 104"),
                ("angles", "0 90 0"),
            ]),
            entity(&[
                ("classname", "func_brush"),
                ("targetname", "seen"),
                ("StartDisabled", "1"),
            ]),
            entity(&[
                ("classname", "func_brush"),
                ("targetname", "dropped"),
                ("StartDisabled", "1"),
            ]),
        ],
        brush_models: vec![cube(1, 6.), cube(2, 20.)],
        ..Default::default()
    };
    let solid = PhysicsSolid {
        mass: 10.,
        surfaceprop: "metal".into(),
        ..Default::default()
    };
    world.brush_model_physics.insert(1, solid);
    let (scene, physics) = (Scene::new(&world), Physics::new(&world));
    (world, scene, physics, Inventory::default())
}

fn step(world: &World, scene: &mut Scene, physics: &mut Physics, inventory: &mut Inventory) {
    scene.follow_objects(physics);
    scene.tick(world, Vec3::new(0., 0., -500.), 0.015);
    inventory.carry_out_orders(&BTreeMap::new(), world, scene, physics);
    physics.tick(0.015);
}

#[test]
fn enable_motion_frees_a_box_and_says_so() {
    let (world, mut scene, mut physics, mut inventory) = lab(&[]);
    assert!(!crate::player_pickup::can_pickup(&world, &physics, 0));
    step(&world, &mut scene, &mut physics, &mut inventory);
    assert!(physics.dynamic.is_empty() && !scene.states[4].enabled);
    scene.send(0, "EnableMotion", "");
    for _ in 0..20 {
        step(&world, &mut scene, &mut physics, &mut inventory);
    }
    assert!(scene.states[4].enabled, "OnMotionEnabled");
    assert!(scene.states[0].origin.z < 80., "it fell");
    assert!(crate::player_pickup::can_pickup(&world, &physics, 0));
    // Where it is stopped, it stays.
    scene.send(0, "DisableMotion", "");
    step(&world, &mut scene, &mut physics, &mut inventory);
    let stopped = scene.states[0].origin;
    for _ in 0..20 {
        step(&world, &mut scene, &mut physics, &mut inventory);
    }
    assert_eq!(scene.states[0].origin, stopped);
}

#[test]
fn a_teleport_trigger_takes_the_box_and_force_drop_lets_it_go() {
    let (world, mut scene, mut physics, mut inventory) = lab(&[("origin", "190 0 100")]);
    physics.enable_motion(0);
    let grab = GrabController::attach(&mut physics, 0, Vec3::X, true, None).unwrap();
    inventory.carry = Some(grab);
    step(&world, &mut scene, &mut physics, &mut inventory);
    let (at, rotation) = physics.entity_pose(0).unwrap();
    assert!(at.distance(Vec3::new(210., 5., 104.)) < 1., "{at}");
    assert!((rotation * Vec3::X).dot(Vec3::Y) > 0.99, "{rotation}");
    assert!(inventory.carrying());
    scene.send(0, "ForceDrop", "");
    for _ in 0..2 {
        step(&world, &mut scene, &mut physics, &mut inventory);
    }
    assert!(!inventory.carrying());
    assert!(scene.states[5].enabled, "OnPhysGunDrop");
}
