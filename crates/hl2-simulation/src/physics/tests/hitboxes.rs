//! NPC studio hitboxes: trace colliders outside the broad phase.
use super::super::*;
use super::*;

/// A synthetic citizen (hull box) whose one hitbox, group 3, hangs off its root bone at
/// x 40..48, z 56..64: beyond the hull, so only the hitbox reaches a body there.
pub(crate) fn hitbox_world() -> World {
    let instance = modkit_core::ModelInstance {
        background: false,
        model: "synthetic_hitbox_citizen.mdl".into(),
        origin: Vec3::ZERO,
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: "npc_citizen".into(),
        solid: true,
        solid_mode: Some(2),
        entity: Some(0),
        look: String::new(),
    };
    let key = instance.asset_key();
    let rig = modkit_core::animation::Rig {
        bones: vec![modkit_core::animation::Bone {
            name: "root".into(),
            parent: None,
            bind: modkit_core::animation::Pose {
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
            },
            inverse_bind: Mat4::IDENTITY,
        }],
        hitboxes: vec![modkit_core::animation::Hitbox {
            bone: 0,
            group: 3,
            mins: Vec3::new(40., -4., 56.),
            maxs: Vec3::new(48., 4., 64.),
        }],
        ..Default::default()
    };
    World {
        entities: vec![modkit_core::Entity {
            properties: vec![("classname".into(), "npc_citizen".into())],
        }],
        model_assets: BTreeMap::from([(
            key.clone(),
            vec![box_surface(Vec3::new(-4., -4., 0.), Vec3::new(4., 4., 60.))],
        )]),
        rigs: BTreeMap::from([(key, rig)]),
        model_instances: vec![instance],
        ..Default::default()
    }
}

/// The height where a shot straight down at x 47 meets the NPC, with its hitgroup and bone.
fn shot_down(physics: &Physics) -> Option<(f32, i32, Option<usize>)> {
    let hit = physics.impact_ray(Vec3::new(47., 0., 100.), -Vec3::Z, 200.)?;
    assert_eq!(hit.entity, 0);
    Some((hit.position.z, hit.hitgroup, hit.bone))
}

#[test]
fn traces_hit_posed_hitboxes_that_never_touch_or_wake_a_body() {
    let mut physics = Physics::new(&hitbox_world());
    physics.refresh_queries();
    let pose = |physics: &mut Physics, lift: f32, enabled: bool| {
        let skin = [Mat4::from_translation(Vec3::Z * lift)];
        physics.set_npc_hitboxes(0, Mat4::IDENTITY, &skin, enabled);
        physics.refresh_entity_queries();
    };
    let near = |found: Option<(f32, i32, Option<usize>)>, top: f32| {
        found
            .is_some_and(|(z, group, bone)| (z - top).abs() < 0.01 && group == 3 && bone == Some(0))
    };
    assert!(near(shot_down(&physics), 64.));
    let boxes = physics.npc_boxes();
    let (npc, hit) = (&boxes[0], &boxes[0].hitboxes[0]);
    assert_eq!((boxes.len(), npc.entity, npc.hitboxes.len()), (1, 0, 1));
    assert!(npc.mins.z.abs() < 0.01 && npc.maxs.z > npc.mins.z);
    assert!((hit.center.z + hit.half.z - 64.).abs() < 0.01, "{hit:?}");
    assert_eq!((hit.hitgroup, hit.bone), (3, 0));
    // A box resting inside the hitbox's reach (no gravity) falls asleep untouched.
    let body = physics.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(Vec3::new(44. * SCALE, 0., 60. * SCALE))
            .gravity_scale(0.),
    );
    physics.colliders.insert_with_parent(
        ColliderBuilder::cuboid(2. * SCALE, 2. * SCALE, 2. * SCALE),
        body,
        &mut physics.bodies,
    );
    for _ in 0..200 {
        physics.tick(TICK);
    }
    assert!(physics.bodies[body].is_sleeping());
    // The animated hitbox moves through it every tick: traces follow the pose right after
    // the refresh and after each step, and the box sleeps on, in no contact pair.
    for tick in 0..20 {
        let lift = (tick % 2) as f32 * 2.;
        pose(&mut physics, lift, true);
        assert!(near(shot_down(&physics), 64. + lift));
        physics.tick(TICK);
        assert!(near(shot_down(&physics), 64. + lift));
    }
    assert!(physics.bodies[body].is_sleeping());
    let moved = physics.bodies[body].translation() - Vec3::new(44. * SCALE, 0., 60. * SCALE);
    assert!(moved.length() < 1e-6, "{moved}");
    assert!(physics.narrow.contact_pairs().all(|pair| {
        !physics.is_trace_only(pair.collider1) && !physics.is_trace_only(pair.collider2)
    }));
    // A full rebuild keeps them; a killed NPC's hitboxes take no shot until enabled again,
    // at the pose of that tick.
    physics.refresh_queries();
    assert!(near(shot_down(&physics), 66.));
    pose(&mut physics, 0., false);
    physics.tick(TICK);
    assert_eq!(shot_down(&physics), None);
    pose(&mut physics, 4., true);
    assert!(near(shot_down(&physics), 68.));
    physics.tick(TICK);
    assert!(near(shot_down(&physics), 68.));
}

#[test]
fn runtime_npc_publishes_its_hull_and_studio_hitboxes_without_a_model_shape() {
    let mut world = hitbox_world();
    let mut physics = Physics::new(&world);
    physics.add_entity_hull(99, Vec3::splat(-4.), Vec3::splat(4.), Vec3::Z * 100.);
    let queued = physics.changed_entity_colliders.clone();
    let before: Vec<_> = physics.colliders.iter().map(|(handle, _)| handle).collect();
    let mut instance = world.model_instances[0].clone();
    instance.origin = Vec3::X * 100.;
    instance.entity = Some(1);
    world.entities.push(world.entities[0].clone());

    physics.add_spawned_instance(&world, &instance);
    let added: Vec<_> = physics
        .colliders
        .iter()
        .map(|(handle, _)| handle)
        .filter(|handle| !before.contains(handle))
        .collect();
    let hull = physics.npc_hulls[&1].collider;
    let studio = physics.studio_hitboxes[&1].boxes[0].0;
    assert_eq!(added, [hull, studio]);
    assert!(
        added.iter().all(|handle| handle.into_raw_parts().1 == 0),
        "no model shape was inserted and removed first (a freed slot would be reused)"
    );
    assert_eq!(&physics.changed_entity_colliders[..queued.len()], queued);
    assert_eq!(&physics.changed_entity_colliders[queued.len()..], added);

    let eye = Vec3::new(147., 0., 100.);
    assert!(physics.impact_ray(eye, -Vec3::Z, 200.).is_none());
    physics.refresh_entity_queries();
    let hit = physics
        .impact_ray(eye, -Vec3::Z, 200.)
        .expect("published studio hitbox");
    assert_eq!((hit.entity, hit.hitgroup, hit.bone), (1, 3, Some(0)));
    let hull_hit = physics.trace_hull(
        Vec3::new(100., 0., 100.),
        Vec3::new(100., 0., 0.),
        Vec3::splat(-1.),
        Vec3::splat(1.),
    );
    assert!(hull_hit.fraction < 1., "the movement hull is published too");
}

#[test]
fn pose_studio_hitboxes_uses_hitbox_bones_skips_repeat_disables_and_invalidates() {
    let mut physics = Physics::new(&hitbox_world());
    let mut origin = Vec3::ZERO;
    let mut enabled = true;
    let mut skin_lift = 0.0f32;
    let skin_calls = std::cell::Cell::new(0usize);
    let bucket = std::cell::Cell::new(0i64);

    let run = |physics: &mut Physics, origin: Vec3, enabled: bool, lift: f32| {
        let b = bucket.get();
        bucket.set(b + 1);
        physics.pose_studio_hitboxes(
            b,
            |_| Some((Mat4::from_translation(origin), enabled, 0)),
            |_, _, bones| {
                skin_calls.set(skin_calls.get() + 1);
                assert_eq!(bones, &[true]);
                Some(vec![Mat4::from_translation(Vec3::Z * lift)])
            },
        );
    };

    run(&mut physics, origin, enabled, skin_lift);
    assert_eq!(skin_calls.get(), 1);
    physics.refresh_entity_queries();
    assert!(shot_down(&physics).is_some_and(|(z, _, _)| (z - 64.).abs() < 0.01));

    skin_lift = 5.0;
    origin = Vec3::Z * 3.0;
    run(&mut physics, origin, enabled, skin_lift);
    assert_eq!(skin_calls.get(), 2, "enabled NPC re-poses hitboxes");
    physics.refresh_entity_queries();
    assert!(shot_down(&physics).is_some_and(|(z, _, _)| (z - 72.).abs() < 0.01));

    enabled = false;
    run(&mut physics, origin, enabled, skin_lift);
    run(&mut physics, origin + Vec3::X, enabled, 0.0);
    assert_eq!(
        skin_calls.get(),
        2,
        "disabled NPC disables once and skips subsequent disabled ticks and skin_for"
    );
    physics.refresh_entity_queries();
    assert_eq!(shot_down(&physics), None);

    enabled = true;
    run(&mut physics, origin, enabled, skin_lift);
    assert_eq!(skin_calls.get(), 3, "re-enabled NPC re-poses hitboxes");
    physics.refresh_entity_queries();
    assert!(shot_down(&physics).is_some_and(|(z, _, _)| (z - 72.).abs() < 0.01));

    run(&mut physics, origin, false, skin_lift);
    physics.enable_hitboxes(0, true);
    physics.refresh_entity_queries();
    assert!(shot_down(&physics).is_some());
    run(&mut physics, origin, false, skin_lift);
    physics.refresh_entity_queries();
    assert_eq!(shot_down(&physics), None);

    physics.set_npc_hitboxes(
        0,
        Mat4::from_translation(origin),
        &[Mat4::from_translation(Vec3::Z * skin_lift)],
        true,
    );
    physics.refresh_entity_queries();
    assert!(shot_down(&physics).is_some());
    run(&mut physics, origin, false, skin_lift);
    physics.refresh_entity_queries();
    assert_eq!(shot_down(&physics), None);
}

fn attachment_world() -> World {
    let mut world = hitbox_world();
    let rig = world.rigs.values_mut().next().unwrap();
    let mut child = rig.bones[0].clone();
    child.name = "unused".into();
    child.parent = Some(0);
    rig.bones.push(child);
    rig.bones[0].bind.position = Vec3::Y * 3.;
    rig.bones[0].inverse_bind = Mat4::from_translation(-Vec3::Y * 3.);
    let attachment = |name: &str, bone, position| modkit_core::animation::Attachment {
        name: name.into(),
        bone,
        local: Mat4::from_translation(position),
    };
    rig.attachments = vec![
        attachment("eyes", 0, Vec3::X * 2.),
        attachment("other", 1, Vec3::ZERO),
        attachment("invalid", 0, Vec3::splat(f32::NAN)),
    ];
    world
}

#[test]
fn cached_studio_attachment_uses_bind_skin_and_current_frame() {
    let world = attachment_world();
    let mut physics = Physics::new(&world);
    let at = |p: &Physics| p.cached_studio_attachment(&world, 0, "EYES").unwrap();
    let frame = Mat4::from_rotation_translation(
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        Vec3::new(10., 20., 30.),
    );
    physics.pose_studio_hitboxes(
        7,
        |_| Some((frame, true, 0)),
        |_, _, _| Some(vec![Mat4::from_translation(Vec3::new(1., 0., 4.))]),
    );
    // Model position (3, 3, 4) after bind and skin, then a quarter turn and translation.
    assert!(at(&physics).distance(Vec3::new(7., 23., 34.)) < 0.001);
    let moved = Mat4::from_translation(Vec3::Z * 5.) * frame;
    physics.pose_studio_hitboxes(
        7,
        |_| Some((moved, true, 0)),
        |_, _, _| panic!("the same bucket must reuse the sampled skeleton"),
    );
    assert!(at(&physics).distance(Vec3::new(7., 23., 39.)) < 0.001);
}

#[test]
fn cached_studio_attachment_rejects_missing_invalid_and_stale_samples() {
    let world = attachment_world();
    let mut physics = Physics::new(&world);
    let at = |p: &Physics| p.cached_studio_attachment(&world, 0, "eyes");
    assert_eq!(at(&physics), None);
    let pose = |p: &mut Physics, enabled| {
        p.pose_studio_hitboxes(
            7,
            |_| Some((Mat4::IDENTITY, enabled, 0)),
            |_, _, bones| {
                assert_eq!(bones, &[true, false]);
                Some(vec![Mat4::IDENTITY; 2])
            },
        );
    };
    pose(&mut physics, true);
    assert!(at(&physics).is_some());
    for name in ["missing", "other", "invalid"] {
        assert_eq!(physics.cached_studio_attachment(&world, 0, name), None);
    }
    assert_eq!(physics.cached_studio_attachment(&world, 1, "eyes"), None);
    assert_eq!(
        physics.cached_studio_attachment(&World::default(), 0, "eyes"),
        None
    );
    pose(&mut physics, false);
    assert_eq!(at(&physics), None);
    pose(&mut physics, true);
    assert!(at(&physics).is_some());
    physics.set_npc_hitboxes(0, Mat4::IDENTITY, &[], true);
    assert_eq!(at(&physics), None);
    physics.pose_studio_hitboxes(7, |_| Some((Mat4::IDENTITY, true, 0)), |_, _, _| None);
    assert_eq!(at(&physics), None);
}

#[test]
fn retiring_an_actor_drops_its_attachment_before_spawning_another() {
    let mut world = attachment_world();
    let mut scene = crate::entities::Scene::new(&world);
    let mut physics = Physics::new(&world);
    let pose = |p: &mut Physics, w: &World, scene: &crate::entities::Scene| {
        crate::gameplay::pose_npc_hitboxes(w, scene, p);
        p.refresh_entity_queries();
    };
    pose(&mut physics, &world, &scene);
    let at = physics.cached_studio_attachment(&world, 0, "eyes").unwrap();
    assert!(shot_down(&physics).is_some());

    // Retire through the same two steps as a live world swap. No clock advance.
    scene.remove_now(0);
    physics.set_entity(0, Vec3::ZERO, Quat::IDENTITY, false);
    physics.refresh_entity_queries();
    assert_eq!(physics.cached_studio_attachment(&world, 0, "eyes"), None);
    assert_eq!(shot_down(&physics), None);

    let entity = world.entities[0].clone();
    let id = scene.spawn_entity(&mut world, entity);
    assert_ne!(id, 0);
    let mut instance = world.model_instances[0].clone();
    instance.entity = Some(id);
    instance.origin = Vec3::X * 100.;
    scene.states[id].origin = instance.origin;
    world.model_instances.push(instance.clone());
    physics.add_spawned_instance(&world, &instance);
    assert_eq!(physics.cached_studio_attachment(&world, id, "eyes"), None);
    pose(&mut physics, &world, &scene);
    let new = physics
        .cached_studio_attachment(&world, id, "eyes")
        .unwrap();
    assert!(new.distance(at + instance.origin) < 0.001);
    assert_eq!(physics.cached_studio_attachment(&world, 0, "eyes"), None);
    assert_eq!(shot_down(&physics), None);

    // Keep the new entity and instance but remove the rig.
    world.rigs.clear();
    assert_eq!(physics.cached_studio_attachment(&world, id, "eyes"), None);
}

#[test]
fn one_bucket_reuses_only_the_skeleton_until_disabled_or_overridden() {
    let mut physics = Physics::new(&hitbox_world());
    physics.refresh_queries();
    let calls = std::cell::Cell::new(0);
    let step = |physics: &mut Physics, z: f32, enabled| {
        physics.pose_studio_hitboxes(
            7,
            |_| Some((Mat4::from_translation(Vec3::Z * z), enabled, 0)),
            |_, _, _| {
                calls.set(calls.get() + 1);
                Some(vec![Mat4::from_translation(Vec3::Z * 4.)])
            },
        );
        physics.refresh_entity_queries();
        shot_down(physics).map(|(height, ..)| height.round() as i32)
    };
    assert_eq!(step(&mut physics, 0., true), Some(68));
    physics.enable_hitboxes(0, true);
    assert_eq!(step(&mut physics, 8., true), Some(76));
    assert_eq!(calls.get(), 1);
    assert_eq!(step(&mut physics, 8., false), None);
    assert_eq!(step(&mut physics, 12., true), Some(80));
    physics.set_npc_hitboxes(0, Mat4::IDENTITY, &[], false);
    assert_eq!(step(&mut physics, 12., true), Some(80));
    physics.enable_hitboxes(0, false);
    assert_eq!(step(&mut physics, 12., true), Some(80));
    assert_eq!(calls.get(), 4);
}

#[test]
fn a_sequence_change_resamples_within_one_bucket_at_the_same_frame() {
    let mut physics = Physics::new(&hitbox_world());
    physics.refresh_queries();
    let calls = std::cell::Cell::new(0);
    let step = |physics: &mut Physics, token: u64, lift: f32| {
        physics.pose_studio_hitboxes(
            7,
            |_| Some((Mat4::IDENTITY, true, token)),
            |_, _, _| {
                calls.set(calls.get() + 1);
                Some(vec![Mat4::from_translation(Vec3::Z * lift)])
            },
        );
        physics.refresh_entity_queries();
        shot_down(physics).map(|(height, ..)| height.round() as i32)
    };
    assert_eq!(step(&mut physics, 1, 4.), Some(68));
    // Same bucket, same pose identity: the cached skin stays, new lift ignored.
    assert_eq!(step(&mut physics, 1, 9.), Some(68));
    assert_eq!(calls.get(), 1);
    // A restart/switch inside the bucket changes the token: resample now.
    assert_eq!(step(&mut physics, 2, 9.), Some(73));
    assert_eq!(calls.get(), 2);
}

#[test]
fn hitbox_samples_the_actors_sequence_clock_after_a_restart() {
    let mut world = hitbox_world();
    let rig = world.rigs.values_mut().next().unwrap();
    let clip = modkit_core::animation::Clip {
        layer: Default::default(),
        events: Vec::new(),
        fps: 1.,
        looping: false,
        frames: [0., 20.]
            .map(|z| {
                vec![modkit_core::animation::Pose {
                    position: Vec3::Z * z,
                    rotation: Quat::IDENTITY,
                }]
            })
            .to_vec(),
    };
    rig.clips.insert("idle".into(), clip);
    let mut scene = crate::entities::Scene::new(&world);
    scene.time = 10.;
    scene.states[0].animation = "idle".into();
    scene.states[0].animation_started = 9.5;
    let mut physics = Physics::new(&world);
    physics.refresh_queries();
    crate::gameplay::pose_npc_hitboxes(&world, &scene, &mut physics);
    physics.refresh_entity_queries();
    assert!(shot_down(&physics).is_some_and(|(z, ..)| (z - 74.).abs() < 0.01));
    scene.states[0].animation_started = scene.time;
    crate::gameplay::pose_npc_hitboxes(&world, &scene, &mut physics);
    physics.refresh_entity_queries();
    assert!(shot_down(&physics).is_some_and(|(z, ..)| (z - 64.).abs() < 0.01));
}
