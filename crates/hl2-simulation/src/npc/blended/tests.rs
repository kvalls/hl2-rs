use super::*;

/// Walks `path` from its first point as the motor plans it, 15 ms a tick: the seconds until
/// within `stop` of the end, and the speed each time a waypoint is passed.
fn walk(
    path: &[Vec3],
    ideal: f32,
    accel: Accel,
    arrival_distance: f32,
    stop: f32,
) -> (f32, Vec<f32>) {
    let dt = 0.015;
    let (mut feet, mut next, mut speed, mut heading) = (path[0], 1, 0., Vec2::ZERO);
    let (mut time, mut passed) = (0., Vec::new());
    let goal = path[path.len() - 1];
    while feet.truncate().distance(goal.truncate()) > stop {
        let plan = Plan {
            feet,
            heading,
            speed,
            waypoints: &path[next..],
            ideal,
            share: 1.,
            accel: accel.of(ideal),
            arrival_distance,
            obstruction: None,
            aside: None,
            body: 0.,
            arrival: None,
        };
        let step = step(&plan, dt);
        let mut distance = step.distance;
        speed = step.speed;
        while distance > 0. && next < path.len() {
            let leg = path[next] - feet;
            let length = leg.truncate().length();
            heading = leg.truncate().normalize_or_zero();
            if distance < length {
                feet += leg / length * distance;
                break;
            }
            feet = path[next];
            distance -= length;
            next += 1;
            passed.push(speed);
        }
        time += dt;
        assert!(time < 60., "never arrived");
    }
    (time, passed)
}

#[test]
fn a_still_vortigaunt_takes_the_two_ramps_on_a_straight_walk() {
    // d1_trainstation_01: vort_sweepy's spawn to ss_VortSweep3, 233.5 units; Walk_all_HoldBroom
    // at 43.8 u/s, CBaseAnimating's acceleration 93.8 u/s/s. Full speed would take 5.33 s; the
    // ramps add speed/acceleration (0.467 s). Native (owned game, npc_task_text): 5.985 s from
    // TASK_SCRIPT_CUSTOM_MOVE_TO_TARGET to TASK_PLANT_ON_SCRIPT, counted at the AI's thinks.
    let path = [
        Vec3::new(-4300., -2940.6, -29.),
        Vec3::new(-4364., -2716., -32.),
    ];
    let (time, _) = walk(&path, 43.8, Accel::PlusFifty, 0., 0.1);
    let expected = 233.5 / 43.8 + 43.8 / 93.8;
    assert!((time - expected).abs() < 0.05, "{time} vs {expected}");
}

#[test]
fn a_right_angle_corner_is_taken_at_a_fifth_of_the_ideal_speed() {
    let path = [
        Vec3::ZERO,
        Vec3::new(300., 0., 0.),
        Vec3::new(300., 300., 0.),
    ];
    let (_, passed) = walk(&path, 50., Accel::PlusFifty, 0., 0.1);
    // The dot of the two legs is 0, plus 0.2: 10 u/s at the corner.
    assert!((passed[0] - 10.).abs() < 1.5, "{passed:?}");
}

#[test]
fn a_reversal_stops_at_the_turn() {
    let path = [Vec3::ZERO, Vec3::new(200., 0., 0.), Vec3::new(50., 30., 0.)];
    let (_, passed) = walk(&path, 50., Accel::PlusFifty, 0., 0.1);
    assert!(passed[0] < 2., "{passed:?}");
}

#[test]
fn an_arrival_distance_slows_to_a_walk_there() {
    // A scene's moveto ends 48 units short: the motor brakes to 1 u/s at that point.
    let path = [Vec3::ZERO, Vec3::new(400., 0., 0.)];
    let plan = |feet: Vec3, speed: f32| Plan {
        feet,
        heading: Vec2::X,
        speed,
        waypoints: &path[1..],
        ideal: 50.,
        share: 1.,
        accel: 100.,
        arrival_distance: 48.,
        obstruction: None,
        aside: None,
        body: 0.,
        arrival: None,
    };
    // At full speed 60 units before the goal (12 before the stop) it brakes at the full
    // 100 u/s/s: the speed it may still have there is sqrt(1 + 2 x 100 x 12) = 49.
    let Step { speed, left, .. } = step(&plan(Vec3::new(340., 0., 0.), 50.), 0.015);
    assert!((speed - (49. - 100. * 0.015)).abs() < 0.05, "{speed}");
    // GetMoveScriptTotalTime leaves out the leg that brakes to the stop: only the first move
    // interval is left.
    assert!((0.09..0.12).contains(&left), "{left}");
    // Far away it keeps its speed.
    let Step {
        distance, speed, ..
    } = step(&plan(Vec3::new(100., 0., 0.), 50.), 0.015);
    assert!((speed - 50.).abs() < 0.01 && (distance - 0.75).abs() < 0.01);
}

#[test]
fn a_walk_slows_for_its_goal_from_its_braking_distance_on() {
    // 50 u/s against 100 u/s/s: 12.5 units.
    for (x, slowing) in [(100., false), (187., false), (188., true), (199., true)] {
        let plan = Plan {
            feet: Vec3::X * x,
            heading: Vec2::X,
            speed: 50.,
            waypoints: &[Vec3::new(200., 0., 0.)],
            ideal: 50.,
            share: 1.,
            accel: 100.,
            arrival_distance: 0.,
            obstruction: None,
            aside: None,
            body: 0.,
            arrival: None,
        };
        assert_eq!(step(&plan, 0.015).slowing, slowing, "at {x}");
    }
}

#[test]
fn the_time_left_is_what_the_walk_then_takes() {
    let corner = [
        Vec3::ZERO,
        Vec3::new(300., 0., 0.),
        Vec3::new(300., 300., 0.),
    ];
    for path in [&corner[..2], &corner[..]] {
        let plan = Plan {
            feet: path[0],
            heading: Vec2::ZERO,
            speed: 0.,
            waypoints: &path[1..],
            ideal: 50.,
            share: 1.,
            accel: 100.,
            arrival_distance: 0.,
            obstruction: None,
            aside: None,
            body: 0.,
            arrival: None,
        };
        let left = step(&plan, 0.015).left;
        let (time, _) = walk(path, 50., Accel::PlusFifty, 0., 0.1);
        assert!((left - time).abs() < 0.15, "{left} vs {time}");
    }
}

#[test]
fn the_metrocop_accelerates_twice_its_speed_and_unblended_classes_have_no_motor() {
    assert_eq!(Accel::for_class("npc_vortigaunt"), Some(Accel::PlusFifty));
    assert_eq!(Accel::for_class("npc_fastzombie"), Some(Accel::PlusFifty));
    assert_eq!(Accel::for_class("npc_metropolice"), Some(Accel::Twice));
    assert_eq!(Accel::for_class("npc_strider"), Some(Accel::Same));
    assert_eq!(Accel::for_class("npc_headcrab"), None);
    assert_eq!(Accel::for_class("npc_crow"), None);
    assert_eq!(Accel::Twice.of(80.), 160.);
    let path = [Vec3::ZERO, Vec3::new(300., 0., 0.)];
    let (cop, _) = walk(&path, 80., Accel::Twice, 0., 0.1);
    assert!((cop - (300. / 80. + 0.5)).abs() < 0.05, "{cop}");
}

/// Seconds a citizen (walk_all, 80 u/s) takes between two x on its way over
/// d1_trainstation_01's stairs from the passengers' car to the platform: six steps of 8 units,
/// 12 deep, down from x 34 (-5296 on the map) to the floor at 94.
fn over_the_stairs(start: Vec3, goal: Vec3, between: [f32; 2]) -> f32 {
    use crate::npc::tests::{cube, key, make_controller, pose, request, world};
    let steps = (0..6).map(|i| i as f32).map(|i| {
        let edge = Vec3::new(34. + 12. * i, 100., 48. - 8. * i);
        cube(Vec3::new(-200., -100., 0.), edge)
    });
    let physics = crate::physics::Physics::new(&world(steps.collect()));
    let mut controller = make_controller(None);
    controller.set_class(7, "npc_barney");
    let mut at = pose(start);
    let state = controller.request(key(1), request(goal), at, &physics, &[]);
    assert!(state.is_moving(), "{state:?}");
    let mut times = [None; 2];
    for tick in 0..1000 {
        for moved in controller.tick(&physics, &[at], &[], 0.015, false) {
            (at.feet, at.yaw_degrees) = (moved.feet, moved.yaw_degrees);
        }
        for (time, x) in times.iter_mut().zip(between) {
            if (at.feet.x - x) * (goal.x - start.x) >= 0. {
                time.get_or_insert(tick as f32 * 0.015);
            }
        }
    }
    let state = controller.status(key(1));
    let [Some(from), Some(to)] = times else {
        panic!("{state:?} at {}", at.feet);
    };
    to - from
}

#[test]
fn stairs_are_walked_slower_and_the_speed_comes_back_below_them() {
    let (top, floor) = (Vec3::new(0., 0., 48.), Vec3::new(300., 0., 0.));
    // Native (owned game, positions of every tick): citizen_train_1 takes 1.87 s from -5290 to
    // -5164, citizen_train_2 1.89 s; at full speed it would be 1.58 s.
    let down = over_the_stairs(top, floor, [40., 166.]);
    assert!((down - 1.88).abs() < 0.04, "{down}");
    // On the level it walks at its full speed.
    let level = over_the_stairs(top, floor, [180., 260.]);
    assert!((level - 1.).abs() < 0.04, "{level}");
    // Up it is half the speed (SDK; not measured natively).
    let up = over_the_stairs(floor, top, [82., 46.]);
    assert!((up - 0.9).abs() < 0.06, "{up}");
}

#[test]
fn a_blended_motor_keeps_travel_speed_when_facing_sideways() {
    use crate::npc::tests::{key, make_controller, pose, request, world};
    use crate::physics::Physics;
    let physics = Physics::new(&world(vec![]));
    let travel = |yaw_degrees| {
        let mut controller = make_controller(None);
        controller.set_class(7, "npc_barney");
        let mut actor = pose(Vec3::ZERO);
        actor.yaw_degrees = yaw_degrees;
        let destination = request(Vec3::X * 400.);
        controller.request(key(1), destination.clone(), actor, &physics, &[]);
        for tick in 0..80 {
            if tick == 40 {
                controller.cancel(key(1));
                controller.request(key(1), destination.clone(), actor, &physics, &[]);
            }
            let updates = controller.tick(&physics, &[actor], &[], 0.015, false);
            actor.feet = updates.last().unwrap().feet;
        }
        actor.feet.x
    };
    let forward = travel(0.);
    let sideways = travel(90.);
    assert!(forward > 30., "{forward}");
    assert!((sideways - forward).abs() < 0.01, "{sideways} vs {forward}");
}

#[test]
fn a_step_to_the_side_keeps_its_speed() {
    let speed_after = |aside: Option<Vec2>| {
        let plan = Plan {
            feet: Vec3::ZERO,
            heading: Vec2::Y,
            speed: 80.,
            waypoints: &[Vec3::new(300., 0., 0.)],
            ideal: 80.,
            share: 1.,
            accel: 130.,
            arrival_distance: 0.,
            obstruction: Some(22.),
            aside,
            body: 0.,
            arrival: None,
        };
        step(&plan, 0.015).speed
    };
    // The citizen led away in d1_trainstation_01: around the door's frame at a right angle.
    assert!(
        speed_after(Some(Vec2::Y)) > 40.,
        "{:?}",
        speed_after(Some(Vec2::Y))
    );
    // A turn at once towards the waypoint costs him all of it.
    assert!(speed_after(None) < 5., "{:?}", speed_after(None));
}
