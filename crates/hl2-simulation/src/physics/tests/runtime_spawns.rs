//! Runtime model colliders enter entity queries before the next physics step.
use super::{native_prop_world, Physics, Vec3};
use modkit_core::{Entity, PhysicsSolid};

#[test]
fn a_shared_model_keeps_bone_followers_separate_from_rigid_bodies() {
    let mut world = native_prop_world();
    let mut animated = world.model_instances.pop().unwrap();
    animated.kind = "prop_dynamic".into();
    animated.entity = Some(0);
    animated.solid_mode = None;
    let key = animated.asset_key();
    let rig = super::door_world().rigs.into_values().next().unwrap();
    world.rigs.insert(key.clone(), rig);
    let pieces = world.model_collision[&key].clone();
    world.bone_followers.insert(key.clone(), vec![(0, pieces)]);
    world.model_physics.insert(
        key,
        PhysicsSolid {
            mass: 7.,
            ..Default::default()
        },
    );
    let mut loose = animated.clone();
    loose.kind = "prop_physics".into();
    loose.entity = Some(1);
    loose.origin += Vec3::Z * 120.;
    world.entities.extend([&animated, &loose].map(|i| Entity {
        properties: vec![("classname".into(), i.kind.clone())],
    }));
    world.model_instances.push(animated);

    let check = |physics: &Physics| {
        assert_eq!(physics.follower_colliders(0).count(), 2);
        assert!(physics.object_body(0).is_none());
        assert_eq!(physics.follower_colliders(1).count(), 0);
        assert!((physics.entity_mass(1).unwrap() - 7.).abs() < 0.001);
    };
    let mut spawned = Physics::new(&world);
    spawned.add_spawned_instance(&world, &loose);
    spawned.refresh_entity_queries();
    check(&spawned);
    world.model_instances.push(loose);
    check(&Physics::new(&world));
}

#[test]
fn runtime_pickup_publishes_all_native_pieces_before_the_physics_step() {
    let mut world = native_prop_world();
    let mut instance = world.model_instances.pop().expect("synthetic model");
    instance.kind = "item_battery".into();
    instance.entity = Some(0);
    world.entities.push(Entity {
        properties: vec![("classname".into(), instance.kind.clone())],
    });
    world.model_physics.insert(
        instance.asset_key(),
        PhysicsSolid {
            mass: 3.,
            ..Default::default()
        },
    );
    let mut physics = Physics::new(&world);
    physics.add_spawned_instance(&world, &instance);
    let pieces = &physics.entity_colliders[&0];
    assert_eq!(pieces.len(), 2);
    assert_eq!(&physics.changed_entity_colliders, pieces);
    assert!((physics.entity_mass(0).unwrap() - 3.).abs() < 0.001);

    let shoot = |physics: &Physics, offset| {
        physics.impact_ray(
            instance.origin + Vec3::new(0., offset, 100.),
            -Vec3::Z,
            200.,
        )
    };
    assert!(shoot(&physics, 12.).is_none());
    physics.refresh_entity_queries();
    for offset in [-12., 12.] {
        let hit = shoot(&physics, offset).expect("published native piece");
        assert_eq!(hit.entity, 0);
    }
    assert!(
        shoot(&physics, 0.).is_none(),
        "the gap between pieces stays open"
    );
}

#[test]
fn retiring_projectile_clears_only_its_own_launch_flags() {
    let world = modkit_core::World::default();
    let mut physics = Physics::new(&world);
    let bind = |physics: &mut Physics, entity: usize| {
        let handle = physics.add_projectile_body(
            &world,
            "",
            Vec3::ONE,
            Vec3::ZERO,
            glam::Quat::IDENTITY,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        physics.bind_projectile_entity(handle, entity);
        physics.launched.insert(entity);
        physics.thrown_by_player.insert(entity);
        physics.angular_drag_disabled.insert(handle);
        handle
    };
    let id = crate::physics::projectile_entity(1);
    let unrelated = bind(&mut physics, 0);
    let gone = bind(&mut physics, id);
    physics.remove_body(gone);
    assert!(!physics.launched.contains(&id));
    assert!(!physics.thrown_by_player.contains(&id));
    assert!(!physics.angular_drag_disabled.contains(&gone));
    assert!(physics.entity_body(id).is_none());
    assert!(!physics.entity_colliders.contains_key(&id));

    // Reusing the id must not let a stale handle clear the replacement.
    let replacement = bind(&mut physics, id);
    assert_ne!(gone, replacement);
    physics.remove_body(gone);
    for (entity, handle) in [(0, unrelated), (id, replacement)] {
        assert_eq!(physics.entity_body(entity), Some(handle));
        assert!(physics.body_state(handle).is_some());
        assert!(physics.launched.contains(&entity));
        assert!(physics.thrown_by_player.contains(&entity));
        assert!(physics.angular_drag_disabled.contains(&handle));
        assert!(physics.entity_colliders.contains_key(&entity));
    }
}
