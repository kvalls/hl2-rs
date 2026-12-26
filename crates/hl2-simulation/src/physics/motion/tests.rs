use super::super::tests::native_prop_world;
use super::*;
use modkit_core::movement::CollisionWorld;

fn entity(pairs: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: pairs.iter().map(own).collect(),
    }
}

/// A prop in the air, with the keys it has in the map.
fn prop(keys: &[(&str, &str)]) -> Physics {
    let mut world = native_prop_world();
    world.model_instances[0].kind = "prop_physics".into();
    world.model_instances[0].entity = Some(0);
    let class = [("classname", "prop_physics")];
    world.entities.push(entity(&[&class, keys].concat()));
    Physics::new(&world)
}

fn height(physics: &Physics) -> f32 {
    let body = physics.object_body(0).unwrap();
    physics.bodies[body].translation().z / SCALE
}

fn ticks(physics: &mut Physics, count: usize) {
    for _ in 0..count {
        physics.tick(0.015);
    }
}

#[test]
fn the_map_says_what_starts_with_its_motion_off_and_what_frees_it() {
    let hold = |keys: &[(&str, &str)]| Hold::of(&entity(keys));
    let prop = ("classname", "prop_physics");
    let physbox = ("classname", "func_physbox");
    assert_eq!(hold(&[prop]), None);
    assert_eq!(hold(&[prop, ("spawnflags", "64")]), None);
    assert_eq!(hold(&[physbox, ("spawnflags", "8")]), None);
    let cannon = hold(&[prop, ("spawnflags", "72")]).unwrap();
    assert!(cannon.by_hand && !cannon.spares_player);
    let cannon = hold(&[physbox, ("spawnflags", "163840")]).unwrap();
    assert!(cannon.by_hand);
    let force = hold(&[prop, ("forcetoenablemotion", "100")]).unwrap();
    assert_eq!((force.by_force, force.by_hand), (100., false));
    let damage = hold(&[prop, ("damagetoenablemotion", "5")]).unwrap();
    assert_eq!(damage.by_damage, 5.);
}

#[test]
fn a_held_prop_stands_until_an_input_a_hand_or_damage_frees_it() {
    let held = [("spawnflags", "8")];
    let by_hand = [("spawnflags", "72")];
    let by_damage = [("damagetoenablemotion", "20"), ("spawnflags", "8")];
    let mut physics = prop(&held);
    let start = height(&physics);
    ticks(&mut physics, 20);
    assert_eq!(height(&physics), start);
    // Only what is authored so answers a hand.
    physics.physgun_pickup(0);
    assert!(physics.dynamic.is_empty() && physics.waiting_mass(0).is_none());
    physics.start_by_damage(0, 1.);
    assert!(physics.take_started().is_empty());
    assert!(physics.enable_motion(0));
    ticks(&mut physics, 20);
    assert!(height(&physics) < start - 5.);
    let mut physics = prop(&by_hand);
    assert!(physics.waiting_mass(0).is_some_and(|mass| mass > 0.));
    physics.physgun_pickup(0);
    assert_eq!(physics.take_started(), [0]);
    let mut physics = prop(&by_damage);
    physics.start_by_damage(0, 20.);
    assert!(physics.dynamic.is_empty());
    physics.start_by_damage(0, 19.);
    assert_eq!(physics.dynamic.len(), 1);
}

#[test]
fn a_strong_enough_push_frees_what_a_force_holds() {
    let mut physics = prop(&[("forcetoenablemotion", "394")]);
    let at = physics.bodies[physics.object_body(0).unwrap()].translation() / SCALE;
    physics.impulse_at(0, Vec3::X * 9., at);
    assert!(physics.dynamic.is_empty());
    physics.impulse_at(0, Vec3::X * 11., at);
    let body = &physics.bodies[physics.dynamic[&0]];
    assert!(body.linvel().x > 0., "the push that frees it moves it too");
}

#[test]
fn a_held_prop_blocks_the_player_and_goes_where_its_entity_goes() {
    let mut physics = prop(&[("spawnflags", "8")]);
    let at = physics.bodies[physics.object_body(0).unwrap()].translation() / SCALE;
    let blocked = |physics: &Physics, at: Vec3| {
        let half = Vec3::splat(4.);
        physics.trace_hull(at, at, -half, half).start_solid
    };
    let to = at + Vec3::new(0., 0., 400.);
    assert!(!blocked(&physics, to));
    physics.set_entity(0, to, Quat::IDENTITY, true);
    physics.refresh_entity_queries();
    let center = physics.bodies[physics.object_body(0).unwrap()].center_of_mass() / SCALE;
    assert!(center.z > at.z + 300., "{center}");
}

#[test]
fn damage_does_not_push_what_the_map_spares() {
    let speed = |keys: &[(&str, &str)], told: Option<bool>, push: f32| {
        let mut physics = prop(keys);
        physics.motion.damage_forces.extend(told.map(|on| (0, on)));
        let mut world = native_prop_world();
        world.entities.push(entity(keys));
        physics.damage_push(&world, 0, Vec3::X * push, None);
        let body = physics.object_body(0).unwrap();
        physics.bodies[body].linvel().x
    };
    let spared = ("nodamageforces", "1");
    assert!(speed(&[("nodamageforces", "0")], None, 10.) > 0.);
    assert_eq!(speed(&[spared], None, 10.), 0.);
    assert!(speed(&[spared], Some(true), 10.) > 0.);
    assert_eq!(speed(&[], Some(false), 10.), 0.);
    // The push that sets it moving counts all the same (the legs of d1_canals_07's piers).
    let held = [spared, ("forcetoenablemotion", "100")];
    assert_eq!(speed(&held, None, 2.), 0.);
    assert!(speed(&held, None, 10.) > 0.);
}
