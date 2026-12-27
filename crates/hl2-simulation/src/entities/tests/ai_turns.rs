use super::*;

/// A standing NPC told to face a target 90 degrees away turns at its yaw speed every tick
/// (CAI_Motor::UpdateYaw's rate), never the think's whole step in one tick, and stops at it.
#[test]
fn a_standing_turn_is_spread_over_the_ticks_at_the_yaw_speed() {
    let world = World {
        entities: vec![entity("npc_combine_s", "soldier", &[])],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let yaw = |scene: &Scene| {
        let forward = scene.states[0].rotation * Vec3::X;
        forward.y.atan2(forward.x).to_degrees()
    };
    let start = yaw(&scene);
    // CNPC_Combine::MaxYawSpeed while attacking: 35, so 350 degrees a second.
    scene.ai_turn(0, start + 90., 350.);
    let tick = 0.015;
    let mut previous = start;
    let mut ticks = 0;
    while scene.states[0].ai_turn.is_some() {
        // The face task renews the turn on every think (0.1 s).
        if ticks % 7 == 6 {
            scene.ai_turn(0, start + 90., 350.);
        }
        scene.time += f64::from(tick);
        scene.step_ai_turns(tick);
        let now = yaw(&scene);
        let step = turning::angle_diff(now, previous).abs();
        assert!(
            step <= 350. * tick + 1e-3,
            "tick {ticks} turned {step} degrees"
        );
        previous = now;
        ticks += 1;
        assert!(ticks < 100, "the turn ends");
    }
    assert!(turning::angle_diff(yaw(&scene), start + 90.).abs() < 1e-2);
    // 90 degrees at 350 a second: about 0.26 s, 18 ticks.
    assert_eq!(ticks, 18);
}

/// A turn no think renews lapses (the task that asked for it ended); moving or a set yaw ends
/// it at once.
#[test]
fn an_unrenewed_or_overridden_turn_ends() {
    let world = World {
        entities: vec![entity("npc_metropolice", "cop", &[])],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.ai_turn(0, 180., 10.);
    scene.time += 0.25;
    scene.step_ai_turns(0.015);
    assert_eq!(scene.states[0].ai_turn, None);
    scene.ai_turn(0, 180., 10.);
    scene.ai_set_yaw(0, 45.);
    assert_eq!(scene.states[0].ai_turn, None);
}
