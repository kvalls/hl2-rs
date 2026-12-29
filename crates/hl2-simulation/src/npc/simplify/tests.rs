use super::*;
use crate::npc::tests::{make_controller, request, world};
use crate::npc::{GoalState, Route};
use crate::physics::Physics;

/// A walker (actor 7) at `feet` with a path through `points`; its first look is over.
fn walker(feet: Vec3, points: &[Vec3], full_in: f32) -> Goal {
    let route = Route {
        feet: points.to_vec(),
        doors: vec![None; points.len()],
        ..Default::default()
    };
    Goal {
        actor: 1,
        request: request(points[points.len() - 1]),
        tolerance: 0.1,
        state: GoalState::Moving,
        route,
        next: 0,
        feet,
        yaw: 0.,
        animation_time: 0.,
        retry_time: 0.,
        superseded: false,
        contact_normal: Vec3::ZERO,
        simplify: Timer {
            full_in,
            begun: true,
            ..Default::default()
        },
        paused: false,
        link: Default::default(),
        shaky: false,
        motor: Default::default(),
        sidestep: Default::default(),
    }
}
/// One think of the walker's path.
fn look(physics: &Physics, goal: &mut Goal) {
    let controller = make_controller(None);
    let query = Query {
        excluded_entities: &[7],
        ..Default::default()
    };
    tick(physics, &controller.actors[&7], goal, query, 0.015);
}
/// 150 units ahead, then left.
const CORNER: [Vec3; 3] = [
    Vec3::new(150., 0., 0.),
    Vec3::new(150., 150., 0.),
    Vec3::new(150., 400., 0.),
];

#[test]
fn corners_are_cut_within_40_degrees_of_the_heading() {
    let physics = Physics::new(&world(vec![]));
    // A path's first look may turn the walker anywhere: every scan point lies beyond 12 ft, so it
    // heads for the waypoint after the corner.
    let mut goal = walker(Vec3::ZERO, &CORNER, 0.);
    goal.simplify.begun = false;
    look(&physics, &mut goal);
    assert_eq!(goal.next, 1);
    // Later ones stay in the cone. The full scan goes up the next leg by 36 units, the quick one
    // of every think by 6.
    for (x, full_in, up) in [(100., 0., 36.), (110., 0., 30.), (110., 0.4, 30.)] {
        let mut goal = walker(Vec3::new(x, 0., 0.), &CORNER, full_in);
        look(&physics, &mut goal);
        assert_eq!(goal.next, 0);
        let aim = goal.route.feet[0];
        let wanted = Vec3::new(150., up, 0.);
        assert!((aim - wanted).length() < 0.01, "from {x}: {aim}");
        // The next look comes a think later.
        look(&physics, &mut goal);
        assert_eq!(goal.route.feet[0], aim);
    }
}

#[test]
fn a_point_the_eyes_do_not_see_is_not_headed_for() {
    // A kerb the walker can step onto covers the point up the next leg.
    let kerb = crate::npc::tests::cube(Vec3::new(140., 20., 0.), Vec3::new(170., 60., 10.));
    let physics = Physics::new(&world(vec![kerb]));
    let mut goal = walker(Vec3::new(110., 0., 0.), &CORNER, 0.4);
    look(&physics, &mut goal);
    assert_eq!(goal.route.feet[0], CORNER[0]);
}

#[test]
fn a_character_ahead_does_not_keep_a_walker_on_its_nodes() {
    let ahead = Vec3::new(180., 0., 0.);
    let hull = make_controller(None).actor_hull(7).unwrap();
    let mut physics = Physics::new(&world(vec![]));
    physics.add_entity_hull(8, hull.mins, hull.maxs, ahead);
    physics.refresh_queries();
    let line = [160., 300., 600.].map(|x| Vec3::X * x);
    let mut goal = walker(Vec3::ZERO, &line, 0.);
    look(&physics, &mut goal);
    assert_eq!(goal.next, 1);
    // A detour's own waypoints lead around someone: there it counts.
    let mut goal = walker(Vec3::ZERO, &line, 0.);
    goal.route.detour_end = 1;
    look(&physics, &mut goal);
    assert_eq!(goal.next, 0);
}
