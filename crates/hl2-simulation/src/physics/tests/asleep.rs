//! Props that start asleep (SF_PHYSPROP_START_ASLEEP): what may wake them and what may not.
use super::*;

/// The synthetic prop (entity 0) on a copy of itself: a static prop, or entity 1.
fn on_copy(flags: &str, copy: Option<usize>) -> Physics {
    let mut world = native_prop_world();
    let mut floor = world.model_instances[0].clone();
    floor.origin.z -= 40.;
    floor.entity = copy;
    if copy.is_some() {
        floor.kind = "prop_dynamic".into();
    }
    world.model_instances[0].kind = "prop_physics".into();
    world.model_instances[0].entity = Some(0);
    world.model_instances.push(floor);
    world.entities.push(modkit_core::Entity {
        properties: vec![
            ("classname".into(), "prop_physics".into()),
            ("spawnflags".into(), flags.into()),
        ],
    });
    world.entities.push(modkit_core::Entity {
        properties: vec![("classname".into(), "prop_dynamic".into())],
    });
    Physics::new(&world)
}

fn resting(flags: &str) -> Physics {
    on_copy(flags, None)
}

#[test]
fn a_prop_created_asleep_stays_asleep_on_fixed_geometry() {
    // With SF_PHYSPROP_START_ASLEEP the fixed body under it never wakes it (IVP tests only moving
    // objects; Rapier 0.36 wakes a body on every new contact unless the contact filter drops it).
    for (flags, asleep) in [("1", true), ("0", false)] {
        let mut physics = resting(flags);
        let body = physics.dynamic[&0];
        let start = physics.bodies[body].translation();
        for _ in 0..20 {
            physics.tick(TICK);
        }
        assert_eq!(physics.bodies[body].is_sleeping(), asleep, "flags {flags}");
        if asleep {
            assert_eq!(physics.bodies[body].translation(), start);
        }
    }
}

/// A point_template holds its prop back until it spawns it (d1_trainstation_01's suitcases).
#[test]
fn a_prop_that_appears_asleep_stays_asleep() {
    for seen_before in [0, 5] {
        let mut physics = resting("1");
        let body = physics.dynamic[&0];
        let (origin, rotation) = physics.entity_pose(0).unwrap();
        for _ in 0..seen_before {
            physics.tick(TICK);
        }
        for enabled in [false, true] {
            physics.set_entity(0, origin, rotation, enabled);
            physics.refresh_entity_queries();
            for _ in 0..20 {
                physics.tick(TICK);
            }
        }
        assert!(physics.bodies[body].is_enabled());
        assert!(
            physics.bodies[body].is_sleeping(),
            "{seen_before} ticks seen before"
        );
        let now = physics.entity_pose(0).unwrap().0;
        assert!((now - origin).length() < 1e-3, "{now} {origin}");
    }
}

/// Who only stands beside it lets it sleep; who moves against it wakes it.
#[test]
fn somebody_beside_a_sleeping_prop_wakes_it_by_moving_against_it() {
    let mut physics = resting("1");
    let body = physics.dynamic[&0];
    let (origin, rotation) = physics.entity_pose(0).unwrap();
    let hull = crate::physics::npc_hull("npc_citizen").unwrap();
    // The prop reaches from x 80 on, his hull 13 units from his middle.
    let mut place = Vec3::new(64., 200., 0.);
    physics.add_npc_shadow(1, "npc_citizen", place, hull);
    physics.set_entity(0, origin, rotation, false);
    for _ in 0..10 {
        physics.tick(TICK);
    }
    physics.set_entity(0, origin, rotation, true);
    let mut woke = None;
    for tick in 0..400 {
        if tick >= 100 {
            place.x += 0.02;
            physics.set_entity(1, place, Quat::IDENTITY, true);
        }
        physics.refresh_entity_queries();
        physics.tick(TICK);
        if woke.is_none() && !physics.bodies[body].is_sleeping() {
            woke = Some((tick, place.x));
        }
    }
    // His box and the prop meet with his middle at 67.
    let (tick, x) = woke.expect("nobody woke it");
    assert!((x - 67.).abs() < 0.05, "tick {tick}, he at {x}");
    assert_eq!(physics.bodies[body].gravity_scale(), 1.);
}

/// It hangs in the air with somebody walking about beside it, and falls once it is pushed.
#[test]
fn a_sleeper_hangs_until_it_is_pushed() {
    let mut physics = on_copy("1", Some(1));
    // What it stood on is gone.
    physics.set_entity(1, Vec3::new(0., 0., -5000.), Quat::IDENTITY, false);
    let body = physics.dynamic[&0];
    let start = physics.entity_pose(0).unwrap().0;
    let hull = crate::physics::npc_hull("npc_citizen").unwrap();
    physics.add_npc_shadow(2, "npc_citizen", Vec3::new(65., 150., 0.), hull);
    let run = |physics: &mut Physics, ticks: usize| {
        for tick in 0..ticks {
            let place = Vec3::new(65., 150. + tick as f32, 0.);
            physics.set_entity(2, place, Quat::IDENTITY, true);
            physics.refresh_entity_queries();
            physics.tick(TICK);
        }
        (
            physics.bodies[body].is_sleeping(),
            start.z - physics.entity_pose(0).unwrap().0.z,
        )
    };
    let (sleeps, fell) = run(&mut physics, 100);
    assert!(sleeps && fell.abs() < 1e-4, "{fell}");
    physics.add_entity_velocity(0, Vec3::X * 10., Vec3::ZERO);
    let (sleeps, fell) = run(&mut physics, 20);
    // Half of 600 units/s^2 for 0.3 s.
    assert!(!sleeps && (20. ..35.).contains(&fell), "{fell}");
}

/// A door or a lift that moves into it wakes it; one that stands still under it does not.
#[test]
fn a_mover_wakes_a_sleeper_when_it_meets_it() {
    let mut physics = on_copy("1", Some(1));
    let body = physics.dynamic[&0];
    let under = physics.entity_pose(0).unwrap().0 - Vec3::Z * 40.;
    let mut woke = None;
    for tick in 0..300 {
        // It goes down two units, then up again and on.
        let z = match tick {
            0..50 => 0.,
            50..150 => -0.02 * (tick - 50) as f32,
            _ => -2. + 0.02 * (tick - 150) as f32,
        };
        physics.set_entity(1, under + Vec3::Z * z, Quat::IDENTITY, true);
        physics.refresh_entity_queries();
        physics.tick(TICK);
        if woke.is_none() && !physics.bodies[body].is_sleeping() {
            woke = Some(z);
        }
    }
    let z = woke.expect("it never woke");
    assert!((0. ..0.1).contains(&z), "{z}");
}
