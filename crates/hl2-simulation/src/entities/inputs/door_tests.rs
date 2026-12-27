//! Which way a `func_door_rotating` turns for whoever uses it.

use super::super::Scene;
use glam::{Quat, Vec3};
use modkit_core::{Entity, World};

fn entity(class: &str, name: &str, keys: &[(&str, &str)]) -> Entity {
    let own = [("classname", class), ("targetname", name)];
    let all = own.iter().chain(keys);
    Entity {
        properties: all.map(|(k, v)| ((*k).into(), (*v).into())).collect(),
    }
}

#[test]
fn a_rotating_func_door_opens_away_from_its_opener() {
    let model = || modkit_core::BrushModel {
        id: 1,
        surfaces: Vec::new(),
        brushes: Vec::new(),
        mins: Vec3::new(0., -1., 0.),
        maxs: Vec3::new(48., 1., 108.),
    };
    for flags in ["0", "16"] {
        for side in [-1., 1.] {
            let door = [
                ("origin", "0 0 0"),
                ("model", "*1"),
                ("distance", "90"),
                ("speed", "900"),
                ("wait", "-1"),
                ("spawnflags", flags),
            ];
            let w = World {
                entities: vec![entity("func_door_rotating", "door", &door)],
                brush_models: vec![model()],
                ..Default::default()
            };
            let mut s = Scene::new(&w);
            assert!(s.use_entity_at(&w, 0, Vec3::Y * side * 64.));
            s.tick(&w, Vec3::ZERO, 0.015);
            let expected = if flags == "0" { -side } else { 1. };
            assert_eq!(
                s.states[0].angle.signum(),
                expected,
                "flags {flags}, opener {side}"
            );
        }
    }
    // A sash hinged at its bottom: only with the key, and from either side.
    let sash = |key: &str, side: f32| {
        let keys = [
            ("origin", "0 0 0"),
            ("model", "*1"),
            ("distance", "15"),
            ("spawnflags", "64"),
            ("opens_away", key),
        ];
        let w = World {
            entities: vec![entity("func_door_rotating", "sash", &keys)],
            brush_models: vec![model()],
            ..Default::default()
        };
        let mut s = Scene::new(&w);
        assert!(s.use_entity_at(&w, 0, Vec3::new(20., side * 64., 10.)));
        s.tick(&w, Vec3::ZERO, 0.015);
        (Quat::from_axis_angle(Vec3::X, s.states[0].angle) * Vec3::Z).y
    };
    for side in [-1., 1.] {
        assert!(sash("1", side) * side < 0., "opener {side}");
        assert!(sash("0", side) < 0., "opener {side}");
    }
}

#[test]
fn linked_rotating_func_doors_open_together_from_npc_and_close_together_for_player() {
    let model = |id, x| modkit_core::BrushModel {
        id,
        surfaces: Vec::new(),
        brushes: Vec::new(),
        mins: Vec3::new(x, -1., 0.),
        maxs: Vec3::new(x + 32., 1., 112.),
    };
    let door = |origin: &str, name: &str, brush: &str| {
        entity(
            "func_door_rotating",
            name,
            &[
                ("origin", origin),
                ("model", brush),
                ("distance", "90"),
                ("speed", "900"),
                ("wait", "-1"),
                ("slavename", name),
            ],
        )
    };
    let w = World {
        entities: vec![
            door("-31 0 0", "pair", "*1"),
            door("31 0 0", "pair", "*2"),
            door("128 0 0", "other", "*1"),
        ],
        brush_models: vec![model(1, -1.), model(2, -31.)],
        ..Default::default()
    };
    for leaf in 0..2 {
        let mut s = Scene::new(&w);
        s.npc_open_door(&w, leaf, (9, Vec3::Y * 64.));
        for _ in 0..70 {
            s.tick(&w, Vec3::ZERO, 0.015);
        }
        assert_eq!(s.states[0].target, 1.);
        assert_eq!(s.states[1].target, 1.);
        assert_eq!(s.states[2].target, 0.);
        assert!(s.states[0].fraction > 0.99, "first linked door opens");
        assert!(s.states[1].fraction > 0.99, "second linked door opens");
        assert!(s.states[0].angle < 0. && s.states[1].angle > 0.);
        assert_eq!(s.states[2].fraction, 0.);

        assert!(s.use_entity_at(&w, 1 - leaf, Vec3::Y * 64.));
        for _ in 0..70 {
            s.tick(&w, Vec3::ZERO, 0.015);
        }
        assert_eq!(s.states[0].target, 0.);
        assert_eq!(s.states[1].target, 0.);
        assert_eq!(s.states[2].target, 0.);
        assert!(s.states[0].fraction < 0.01, "first linked door closes");
        assert!(s.states[1].fraction < 0.01, "second linked door closes");
        assert_eq!(s.states[2].fraction, 0.);
        assert!(s.use_entity_at(&w, leaf, -Vec3::Y * 64.));
        s.tick(&w, Vec3::ZERO, 0.015);
        assert!(s.states[0].angle > 0. && s.states[1].angle < 0.);
    }
}
