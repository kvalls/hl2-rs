use super::*;
use modkit_core::{Brush, BrushModel, Plane};

const EYE: Vec3 = Vec3::new(0., 0., 64.);

fn at(class: &str, model: &str, origin: &str, more: &[(&str, &str)]) -> Entity {
    let own = [("classname", class), ("model", model), ("origin", origin)];
    let keys = own.iter().chain(more);
    Entity {
        properties: keys.map(|(k, v)| (k.to_string(), v.to_string())).collect(),
    }
}

/// What a Use along `forward` finds among entities of 8-unit cubes (model *1) and 2 by 40 by 40
/// slabs (model *2).
fn found(entities: Vec<Entity>, forward: Vec3) -> Option<usize> {
    let model = |id, half: Vec3| {
        let sides = [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .flat_map(|n| [n, -n]);
        let planes = sides.map(|normal| Plane {
            normal,
            distance: normal.abs().dot(half),
        });
        BrushModel {
            id,
            surfaces: Vec::new(),
            brushes: vec![Brush {
                planes: planes.collect(),
                contents: 1,
            }],
            mins: -half,
            maxs: half,
        }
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
    let view = UseView::new(EYE, forward.normalize(), Vec3::ZERO, false);
    scene.find_use(&world, &physics, &view)
}

#[test]
fn a_door_is_found_under_and_beside_the_crosshair_but_not_out_of_reach() {
    let door = |origin: &str, flags: &str| {
        let more = [("spawnflags", flags)];
        vec![at("func_door_rotating", "*1", origin, &more)]
    };
    assert_eq!(found(door("60 0 64", "256"), Vec3::X), Some(0));
    assert_eq!(found(door("60 14 64", "256"), Vec3::X), Some(0));
    assert_eq!(found(door("100 0 64", "256"), Vec3::X), None);
    assert_eq!(found(door("60 0 64", "0"), Vec3::X), None, "no Use Opens");
}

#[test]
fn a_cover_passes_the_use_on_to_what_it_hangs_on_and_a_wall_does_not() {
    let switch = [("targetname", "switch"), ("spawnflags", "256")];
    let switch = at("func_door_rotating", "*1", "60 0 64", &switch);
    let cover = |parent| at("func_brush", "*2", "50 0 64", &[("parentname", parent)]);
    assert_eq!(
        found(vec![switch.clone(), cover("switch")], Vec3::X),
        Some(0)
    );
    assert_eq!(found(vec![switch, cover("")], Vec3::X), Some(1));
}
