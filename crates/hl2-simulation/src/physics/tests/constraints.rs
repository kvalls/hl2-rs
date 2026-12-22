use super::*;

/// The synthetic prop (body z 20..60 around (100, 200)) as a named prop_physics
/// plus one constraint entity (synthetic keyvalues, not game data).
fn constrained_prop(constraint: &[(&str, &str)]) -> (Physics, RigidBodyHandle) {
    let mut world = native_prop_world();
    world.model_instances[0].kind = "prop_physics".into();
    world.model_instances[0].entity = Some(0);
    world.entities.push(modkit_core::Entity {
        properties: vec![
            ("classname".into(), "prop_physics".into()),
            ("targetname".into(), "block".into()),
        ],
    });
    world.entities.push(modkit_core::Entity {
        properties: constraint
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    });
    let physics = Physics::new(&world);
    let body = physics.dynamic[&0];
    (physics, body)
}

#[test]
fn hinged_and_rope_constraints_hold_their_props() {
    let (mut physics, body) = constrained_prop(&[
        ("classname", "phys_hinge"),
        ("attach1", "block"),
        ("origin", "100 200 60"),
        ("hingeaxis", "100 210 60"),
        ("hingefriction", "0.05"),
        ("spawnflags", "1"),
    ]);
    assert_eq!(
        (physics.constraints, physics.constraint_errors.len()),
        (1, 0)
    );
    let pivot = physics.bodies[body]
        .position()
        .inverse_transform_point(vector(Vec3::new(100., 200., 60.)));
    // A push off the hinge axis: it swings about it instead of falling.
    physics.bodies[body].set_linvel(Vec3::new(2., 0., 0.), true);
    for _ in 0..200 {
        physics.tick(TICK);
    }
    let held = physics.bodies[body].position() * pivot;
    let held = Vec3::new(held.x, held.y, held.z) / SCALE;
    assert!(held.distance(Vec3::new(100., 200., 60.)) < 0.5, "{held}");
    let state = physics.body_state(body).unwrap();
    assert!(state.position.z > 10., "fell: {}", state.position);
    // Single phys_lengthconstraint joins cleanly without errors.
    let (physics, _) = constrained_prop(&[
        ("classname", "phys_lengthconstraint"),
        ("attach2", "block"),
        ("origin", "100 200 200"),
        ("attachpoint", "100 200 60"),
    ]);
    assert_eq!(
        (physics.constraints, physics.constraint_errors.len()),
        (1, 0)
    );
    // Unknown attachments are reported, not joined.
    let (physics, _) = constrained_prop(&[
        ("classname", "phys_ballsocket"),
        ("attach1", "nothing"),
        ("origin", "0 0 0"),
    ]);
    assert_eq!(
        (physics.constraints, physics.constraint_errors.len()),
        (0, 1)
    );
}

fn two_rope_swing_physics() -> (Physics, RigidBodyHandle, [Vec3; 2], [Vec3; 2]) {
    let mut world = native_prop_world();
    world.model_instances[0].kind = "prop_physics".into();
    world.model_instances[0].entity = Some(0);
    world.entities.push(modkit_core::Entity {
        properties: vec![
            ("classname".into(), "prop_physics".into()),
            ("targetname".into(), "swing_seat".into()),
        ],
    });
    let top = [Vec3::new(86., 200., 160.), Vec3::new(114., 200., 160.)];
    let bottom = [Vec3::new(86., 200., 45.), Vec3::new(114., 200., 45.)];
    for (o, a) in top.iter().zip(bottom.iter()) {
        world.entities.push(modkit_core::Entity {
            properties: vec![
                ("classname".into(), "phys_lengthconstraint".into()),
                ("attach2".into(), "swing_seat".into()),
                ("origin".into(), format!("{} {} {}", o.x, o.y, o.z)),
                ("attachpoint".into(), format!("{} {} {}", a.x, a.y, a.z)),
            ],
        });
    }
    let physics = Physics::new(&world);
    let body = physics.dynamic[&0];
    (physics, body, top, bottom)
}

#[test]
fn swing_seat_two_ropes_stays_suspended_and_swings() {
    let (mut physics, body, top, bottom) = two_rope_swing_physics();
    assert_eq!(
        (physics.constraints, physics.constraint_errors.len()),
        (2, 0)
    );
    let start_z = physics.body_state(body).unwrap().position.z;
    let anchors = bottom.map(|p| {
        physics.bodies[body]
            .position()
            .inverse_transform_point(vector(p))
    });
    let lengths = [top[0].distance(bottom[0]), top[1].distance(bottom[1])];
    for _ in 0..300 {
        physics.tick(TICK);
    }
    let settled = physics.body_state(body).unwrap().position;
    assert!(
        (settled.z - start_z).abs() < 1.0,
        "seat should stay suspended near {start_z}: {settled}"
    );
    physics.bodies[body].set_linvel(Vec3::new(0., 3., 0.), true);
    for _ in 0..300 {
        physics.tick(TICK);
        let state = physics.body_state(body).unwrap();
        assert!(
            state.position.z > start_z - 2.0 && state.position.z < start_z + 120.0,
            "seat dropped or flung: {}",
            state.position
        );
        for i in 0..2 {
            let p = physics.bodies[body].position() * anchors[i];
            let p = Vec3::new(p.x, p.y, p.z) / SCALE;
            assert!(
                top[i].distance(p) <= lengths[i] + 1.0,
                "rope {i} overstretched: {} > {}",
                top[i].distance(p),
                lengths[i]
            );
        }
    }
}

#[test]
fn length_constraint_swapped_attach1_anchors_correctly() {
    let (mut physics, body) = constrained_prop(&[
        ("classname", "phys_lengthconstraint"),
        ("attach1", "block"),
        ("origin", "100 200 60"),
        ("attachpoint", "100 200 200"),
    ]);
    assert_eq!(
        (physics.constraints, physics.constraint_errors.len()),
        (1, 0)
    );
    let start_z = physics.body_state(body).unwrap().position.z;
    for _ in 0..300 {
        physics.tick(TICK);
    }
    let pos = physics.body_state(body).unwrap().position;
    assert!(
        (pos.z - start_z).abs() < 1.0,
        "swapped rope fell/flung from {start_z}: {pos}"
    );
}

#[test]
fn grab_controller_feels_rope_tension_and_releases_when_pulled_far() {
    let (mut physics, body, top, bottom) = two_rope_swing_physics();
    let max_len = top[0].distance(bottom[0]);
    let mut grab =
        crate::grab::GrabController::attach(&mut physics, 0, Vec3::Y, false, None).unwrap();
    let mut released = false;
    for step in 0..180 {
        let eye = Vec3::new(100., 160. - step as f32 * 2.0, 60.);
        if !grab.update(
            &mut physics,
            eye,
            Vec3::Y,
            eye - Vec3::Z * 64.,
            false,
            crate::grab::HOLD_MAX_ERROR,
        ) {
            released = true;
            break;
        }
        physics.tick(TICK);
        let pos = physics.body_state(body).unwrap().position;
        assert!(
            pos.distance(top[0]) <= max_len + 30.0,
            "held seat escaped tether: {pos}"
        );
    }
    assert!(
        released,
        "grab should break from rope tension when pulled far"
    );
}

/// A hidden or non-solid entity's body is disabled while its constraint to the world
/// stays: Rapier must not solve that joint (it has no moving body), and the prop hangs
/// from it again once the entity comes back.
#[test]
fn constraints_rest_while_their_prop_is_disabled() {
    let (mut physics, body) = constrained_prop(&[
        ("classname", "phys_ballsocket"),
        ("attach1", "block"),
        ("origin", "100 200 60"),
    ]);
    let set = |physics: &mut Physics, enabled| {
        physics.set_entity(0, Vec3::ZERO, Quat::IDENTITY, enabled);
    };
    let start = physics.body_state(body).unwrap().position;
    // With most bodies awake Rapier selects joints from the whole list, not by body.
    for _ in 0..4 {
        physics.bodies.insert(RigidBodyBuilder::dynamic());
    }
    // Disabled before the first step, as the first game tick does for hidden props.
    set(&mut physics, false);
    for _ in 0..10 {
        physics.tick(TICK);
    }
    assert_eq!(physics.body_state(body).unwrap().position, start);
    for _ in 0..2 {
        set(&mut physics, true);
        for _ in 0..100 {
            physics.tick(TICK);
        }
        let held = physics.body_state(body).unwrap().position;
        assert!(held.distance(start) < 1., "fell from {start} to {held}");
        set(&mut physics, false);
        physics.tick(TICK);
    }
}
