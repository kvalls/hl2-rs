//! Runtime model colliders enter entity queries before the next physics step.
use super::{native_prop_world, Physics, Vec3};
use modkit_core::{Entity, PhysicsSolid};

fn shared_model() -> (modkit_core::World, modkit_core::ModelInstance) {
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
    (world, loose)
}

#[test]
fn a_shared_model_keeps_bone_followers_separate_from_rigid_bodies() {
    let (mut world, loose) = shared_model();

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

fn try_conversion(physics: &mut Physics, world: &modkit_core::World) -> bool {
    let how = crate::physics::convert::Convert {
        asleep: false,
        debris: false,
        mass: 0.,
    };
    physics.convert(world, 0, (Vec3::Z * 300., glam::Quat::IDENTITY), how)
}

#[test]
fn failed_conversion_preserves_live_followers_and_pending_updates() {
    let (mut world, _) = shared_model();
    // Followers are available even when scaled rigid shapes are unsupported.
    world.model_instances[0].scale = 2.;
    let mut physics = Physics::new(&world);
    let pieces: Vec<_> = physics.follower_colliders(0).collect();
    assert_eq!(pieces.len(), 2);
    physics.move_followers(0, glam::Mat4::IDENTITY, &[], true);
    let pending = physics.changed_entity_colliders.clone();
    assert_eq!(pending, pieces);
    assert!(!try_conversion(&mut physics, &world));
    assert!(physics.object_body(0).is_none());
    assert!(physics.follower_colliders(0).eq(pieces.iter().copied()));
    assert_eq!(physics.changed_entity_colliders, pending);
    assert!(pieces.iter().all(|h| physics.colliders.get(*h).is_some()));
    world.model_instances[0].scale = 1.;
    assert!(try_conversion(&mut physics, &world));
    assert!(pieces.iter().all(|h| physics.colliders.get(*h).is_none()));
    assert!(physics.changed_entity_colliders.is_empty());
}

#[test]
fn failed_conversion_keeps_fixed_shapes_until_the_replacement_is_available() {
    let (mut world, _) = shared_model();
    world.bone_followers.clear();
    let mut physics = Physics::new(&world);
    let fixed = physics.entity_colliders[&0].clone();
    assert_eq!(fixed.len(), 2);
    let key = world.model_instances[0].asset_key();
    let asset = world.model_assets.remove(&key).unwrap();
    assert!(!try_conversion(&mut physics, &world));
    assert!(physics.object_body(0).is_none());
    assert_eq!(physics.entity_colliders.get(&0), Some(&fixed));
    for h in &fixed {
        assert!(physics.colliders.get(*h).is_some());
        assert!(physics.npc_collider_contents.contains_key(h));
    }
    world.model_assets.insert(key, asset);
    assert!(try_conversion(&mut physics, &world));
    assert!(fixed.iter().all(|h| physics.colliders.get(*h).is_none()));
}

fn conversion_actor(solid: bool) -> modkit_core::World {
    let mut world = super::hitboxes::hitbox_world();
    world.model_instances[0].kind = "generic_actor".into();
    world.entities[0] = Entity {
        properties: vec![("classname".into(), "generic_actor".into())],
    };
    world.model_instances[0].solid = solid;
    world
}

#[test]
fn failed_conversion_does_not_replace_an_actor_shadow_or_spawn_extra_hitboxes() {
    // An ordinary shadow, then an actor whose entity also requests a hull.
    for world in [super::hitboxes::hitbox_world(), conversion_actor(true)] {
        let mut physics = Physics::new(&world);
        let shadow = physics.npc_hulls[&0].collider;
        let hitbox = physics.studio_hitboxes[&0].boxes[0].0;
        let counts = (physics.bodies.len(), physics.colliders.len());
        assert!(!try_conversion(&mut physics, &world));
        assert_eq!((physics.bodies.len(), physics.colliders.len()), counts);
        assert_eq!(physics.npc_hulls[&0].collider, shadow);
        assert_eq!(physics.studio_hitboxes[&0].boxes[0].0, hitbox);
        assert!(physics.changed_entity_colliders.is_empty());
    }
}

#[test]
fn failed_conversion_leaves_a_nonsolid_actor_without_a_shadow() {
    let world = conversion_actor(false);
    let mut physics = Physics::new(&world);
    let counts = (physics.bodies.len(), physics.colliders.len());
    assert!(physics.npc_hulls.is_empty());
    assert!(!try_conversion(&mut physics, &world));
    assert_eq!((physics.bodies.len(), physics.colliders.len()), counts);
    assert!(physics.npc_hulls.is_empty());
    assert!(physics.changed_entity_colliders.is_empty());
}

#[test]
fn converting_a_prop_retires_its_followers_without_disturbing_shared_models() {
    let (mut world, loose) = shared_model();
    let mut neighbor = world.model_instances[0].clone();
    neighbor.entity = Some(2);
    neighbor.origin.x += 300.;
    world.model_instances.extend([loose, neighbor]);
    world.entities.push(world.entities[0].clone());
    world.entities[0]
        .properties
        .push(("targetname".into(), "moving".into()));
    world.entities.push(Entity {
        properties: vec![
            ("classname".into(), "phys_convert".into()),
            ("target".into(), "moving".into()),
        ],
    });
    let mut physics = Physics::new(&world);
    let mut scene = crate::entities::Scene::new(&world);
    let retired: Vec<_> = physics.follower_colliders(0).collect();
    let live: Vec<_> = physics.follower_colliders(2).collect();
    let body = physics.object_body(1).unwrap();
    let pieces = physics.entity_colliders[&1].clone();
    assert_eq!((retired.len(), live.len(), pieces.len()), (2, 2, 2));
    assert!(physics.object_body(0).is_none());
    physics.move_followers(0, glam::Mat4::IDENTITY, &[], true);
    assert!(retired
        .iter()
        .all(|h| physics.changed_entity_colliders.contains(h)));

    // An unrelated pose is waiting for its own refresh.
    physics.move_followers(2, glam::Mat4::from_translation(Vec3::Y * 500.), &[], true);
    assert!(physics.changed_entity_colliders.ends_with(&live));
    scene.send(3, "ConvertTarget", "");
    scene.tick(&world, Vec3::ZERO, modkit_core::movement::TICK);
    crate::gameplay::Inventory::default().carry_out_orders(
        &Default::default(),
        &world,
        &mut scene,
        &mut physics,
    );

    let converted = physics.object_body(0).expect("converted body");
    assert_ne!(converted, body);
    assert_eq!(physics.follower_colliders(0).count(), 0);
    for h in retired {
        assert!(physics.colliders.get(h).is_none(), "old follower survived");
        assert!(!physics.npc_collider_contents.contains_key(&h));
        assert!(!physics.changed_entity_colliders.contains(&h));
    }
    assert_eq!(physics.entity_colliders[&0].len(), 2);
    for h in &physics.entity_colliders[&0] {
        assert_eq!(physics.colliders[*h].parent(), Some(converted));
    }
    assert_eq!(physics.object_body(1), Some(body));
    assert_eq!(physics.entity_colliders[&1], pieces);
    assert!(pieces
        .iter()
        .all(|h| physics.colliders[*h].parent() == Some(body)));
    assert!(physics.follower_colliders(2).eq(live.iter().copied()));
    assert!(live.iter().all(|h| physics.colliders.get(*h).is_some()));

    // Weapons run after orders and before the regular entity query refresh.
    let state = &scene.states[0];
    let rays = |physics: &Physics| {
        [-12., 0., 12.].map(|x| {
            let from = state.origin + state.rotation * Vec3::new(x, 0., 80.);
            [
                physics.impact_ray(from, -Vec3::Z, 100.),
                physics.pick_ray(from, -Vec3::Z, 100.),
            ]
            .map(|hit| hit.map(|h| h.entity))
        })
    };
    let immediate = rays(&physics);
    let pending = physics.changed_entity_colliders.clone();
    physics.refresh_entity_queries();
    let refreshed = rays(&physics);
    assert_eq!(refreshed, [[Some(0); 2], [None; 2], [Some(0); 2]]);
    assert_eq!(
        immediate, refreshed,
        "rays immediately after conversion orders"
    );
    assert_eq!(pending, live, "only the neighbor should remain pending");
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

#[test]
fn removing_a_multipart_body_forgets_only_its_runtime_materials() {
    let mut world = native_prop_world();
    let key = world.model_instances.pop().unwrap().asset_key();
    let mut physics = Physics::new(&world);
    let mut bind = |id| {
        let handle = physics.add_projectile_body(
            &world,
            &key,
            Vec3::ONE,
            Vec3::ZERO,
            glam::Quat::IDENTITY,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        physics.bind_projectile_entity(handle, id);
        handle
    };
    let other = bind(0);
    let id = crate::physics::PROJECTILE_ENTITY_BASE;
    let gone = bind(id);
    let pieces = physics.entity_colliders[&id].clone();
    assert_eq!(pieces.len(), 2);
    assert!(pieces
        .iter()
        .all(|c| physics.collider_materials.contains_key(c)));

    physics.remove_body(gone);
    assert!(physics.entity_body(id).is_none());
    for c in pieces {
        assert!(physics.colliders.get(c).is_none());
        assert!(!physics.collider_materials.contains_key(&c));
    }
    assert_eq!(physics.entity_body(0), Some(other));
    let live = &physics.entity_colliders[&0];
    assert_eq!(live.len(), 2);
    assert!(
        live.iter()
            .all(|c| physics.colliders.get(*c).is_some()
                && physics.collider_materials.contains_key(c))
    );
}
