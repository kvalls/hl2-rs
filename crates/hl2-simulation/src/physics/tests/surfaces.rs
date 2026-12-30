//! The surfaces of the map's things.
use super::*;

#[test]
fn a_brush_entity_has_the_surface_its_model_was_compiled_with() {
    let (mins, maxs) = (Vec3::splat(-8.), Vec3::splat(8.));
    let mut world = World {
        entities: vec![modkit_core::Entity {
            properties: vec![
                ("classname".into(), "func_breakable".into()),
                ("model".into(), "*1".into()),
            ],
        }],
        brush_models: vec![modkit_core::BrushModel {
            id: 1,
            surfaces: Vec::new(),
            brushes: vec![bounds_brush(mins, maxs)],
            mins,
            maxs,
        }],
        ..Default::default()
    };
    for (name, friction, elasticity) in [("default", 0.8, 0.25), ("glass", 0.5, 0.2)] {
        let surface = modkit_core::SurfaceMaterial {
            friction,
            elasticity,
            ..Default::default()
        };
        world.surface_materials.insert(name.into(), surface);
    }
    let surface = |world: &World| {
        let physics = Physics::new(world);
        let collider = &physics.colliders[physics.entity_colliders[&0][0]];
        (collider.friction(), collider.restitution())
    };
    assert_eq!(surface(&world), (0.8, 0.25));
    let glass = modkit_core::PhysicsSolid {
        surfaceprop: "glass".into(),
        ..Default::default()
    };
    world.brush_model_physics.insert(1, glass);
    assert_eq!(surface(&world), (0.5, 0.2));
}
