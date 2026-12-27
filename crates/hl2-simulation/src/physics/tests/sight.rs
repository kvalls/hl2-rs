//! What looks and shots pass.
use super::*;
use modkit_core::model_sight::ModelSight;

/// A plate across the way at `x`, as a prop of class `kind` that looks pass as `sight` says.
fn plate(world: &mut World, kind: &str, x: f32, sight: ModelSight) {
    let entity = (kind != "static_prop").then_some(world.entities.len());
    let instance = modkit_core::ModelInstance {
        background: false,
        model: format!("models/{kind}{x}.mdl"),
        origin: Vec3::X * x,
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: kind.into(),
        solid: true,
        solid_mode: None,
        look: String::new(),
        entity,
    };
    let (min, max) = (Vec3::new(-1., -40., -40.), Vec3::new(1., 40., 40.));
    let key = instance.asset_key();
    (world.model_assets).insert(key.clone(), vec![box_surface(min, max)]);
    world.model_sight.insert(key, sight);
    if entity.is_some() {
        world.entities.push(modkit_core::Entity {
            properties: vec![("classname".into(), kind.into())],
        });
    }
    world.model_instances.push(instance);
}

#[test]
fn looks_pass_grates_and_small_props_and_bullets_only_grates() {
    let sight = |grate, looked_past| ModelSight { grate, looked_past };
    let mut world = World::default();
    plate(&mut world, "static_prop", 100., sight(true, true));
    plate(&mut world, "prop_dynamic", 200., sight(false, true));
    plate(&mut world, "prop_dynamic", 300., sight(false, false));
    // Static props belong to the world: only their contents count.
    plate(&mut world, "static_prop", 400., sight(false, true));
    let physics = Physics::new(&world);
    let look = |from: f32, ignore: &[usize]| {
        let end = physics.sight_ray(Vec3::X * from, Vec3::X * 1000., ignore);
        end.expect("something ends the look").x.round()
    };
    assert_eq!(look(0., &[]), 299.);
    assert_eq!(look(0., &[1]), 399.);
    // Leaving the player out, who has no collider, leaves the world's in.
    assert_eq!(look(350., &[usize::MAX]), 399.);
    let shot = physics.bullet_ray(Vec3::ZERO, Vec3::X, 1000., &[]).unwrap();
    assert_eq!(shot.position.x.round(), 199.);
    let hit = physics.impact_ray(Vec3::ZERO, Vec3::X, 1000.).unwrap();
    assert_eq!(hit.position.x.round(), 99.);
}
