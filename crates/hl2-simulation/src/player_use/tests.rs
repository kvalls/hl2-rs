use super::*;
use modkit_core::{Brush, BrushModel};

const EYE: Vec3 = Vec3::new(0., 0., 64.);

fn entity(class: &str, keys: &[(&str, &str)]) -> Entity {
    Entity {
        properties: [("classname", class)]
            .into_iter()
            .chain(keys.iter().copied())
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
    }
}

/// Entities of 8-unit cubes (model *1) and 2 by 40 by 40 slabs (model *2).
fn map(entities: Vec<Entity>) -> (World, Scene, Physics) {
    let model = |id, half: Vec3| BrushModel {
        id,
        brushes: vec![Brush::cuboid(-half, half, 1)],
        mins: -half,
        maxs: half,
        surfaces: Vec::new(),
    };
    let world = World {
        entities,
        brush_models: vec![model(1, Vec3::splat(4.)), model(2, Vec3::new(1., 20., 20.))],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    for (id, state) in scene.states.iter().enumerate() {
        physics.set_entity(id, state.origin, state.rotation, state.collides());
    }
    physics.tick(0.015);
    (world, scene, physics)
}

fn found(entities: Vec<Entity>, forward: Vec3) -> Option<UseTarget> {
    let (world, scene, physics) = map(entities);
    let view = UseView::new(EYE, forward.normalize(), Vec3::ZERO, false);
    scene.find_use(&world, &physics, &view)
}

fn at(class: &str, model: &str, origin: &str, flags: &str) -> Entity {
    entity(
        class,
        &[("model", model), ("origin", origin), ("spawnflags", flags)],
    )
}

#[test]
fn a_button_is_found_under_and_beside_the_crosshair() {
    let button = || vec![at("func_button", "*1", "60 0 64", "1025")];
    let there = Some(UseTarget {
        entity: 0,
        held: false,
        character: false,
    });
    assert_eq!(found(button(), Vec3::X), there);
    assert_eq!(found(button(), Vec3::new(1., 0.45, 0.)), there);
    assert_eq!(found(button(), Vec3::new(1., 1.5, 0.)), None);
    assert_eq!(found(button(), -Vec3::X), None);
    assert_eq!(
        found(vec![at("func_button", "*1", "100 0 64", "1025")], Vec3::X),
        None
    );
    assert_eq!(
        found(vec![at("func_button", "*1", "60 0 64", "1")], Vec3::X),
        None
    );
}

#[test]
fn a_door_is_found_under_and_beside_the_crosshair_but_not_out_of_reach() {
    let door = |origin: &str, flags: &str| {
        let door = vec![at("func_door_rotating", "*1", origin, flags)];
        found(door, Vec3::X).map(|found| found.entity)
    };
    assert_eq!(door("60 0 64", "256"), Some(0));
    assert_eq!(door("60 14 64", "256"), Some(0));
    assert_eq!(door("100 0 64", "256"), None);
    assert_eq!(door("60 0 64", "0"), None, "no Use Opens");
}

#[test]
fn a_wall_hides_a_button_and_a_wheel_is_held() {
    let wheel = at("momentary_rot_button", "*1", "60 0 64", "1024");
    assert!(found(vec![wheel.clone()], Vec3::X).unwrap().held);
    let wall = at("func_wall", "*2", "40 0 64", "0");
    assert_eq!(found(vec![wheel, wall], Vec3::X), None);
}

#[test]
fn a_cover_passes_the_use_on_to_what_it_hangs_on() {
    let lever = entity(
        "func_rot_button",
        &[
            ("targetname", "lever"),
            ("model", "*1"),
            ("origin", "60 0 64"),
            ("spawnflags", "1025"),
        ],
    );
    let cover = |parent: &str| {
        entity(
            "func_brush",
            &[
                ("model", "*2"),
                ("origin", "50 0 64"),
                ("parentname", parent),
            ],
        )
    };
    let hit = found(vec![lever.clone(), cover("lever")], Vec3::X).unwrap();
    assert_eq!(hit.entity, 0);
    // One that hangs on nothing takes the press and does nothing.
    assert_eq!(found(vec![lever, cover("")], Vec3::X).unwrap().entity, 1);
}

#[test]
fn held_use_finds_only_what_works_while_held() {
    let held = |class: &str| {
        let (world, scene, physics) = map(vec![at(class, "*1", "60 0 64", "1024")]);
        let view = UseView::new(EYE, Vec3::X, Vec3::ZERO, false);
        scene.find_held_use(&world, &physics, &view)
    };
    assert_eq!(held("momentary_rot_button"), Some(0));
    assert_eq!(held("func_button"), None);
}
