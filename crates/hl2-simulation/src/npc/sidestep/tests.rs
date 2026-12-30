use super::super::tests::{cube, graph, key, locomotion, make_controller, pose, request, world};
use super::super::{normal_human, GoalState};
use super::*;
use crate::npc_probe::ActorHull;
use crate::physics::Physics;

/// People who stand at these places.
fn standing(places: &[Vec3]) -> Vec<ActorHull> {
    let hull = normal_human(1., 18., 1.).unwrap().hull;
    let person = |(i, &feet): (usize, &Vec3)| ActorHull {
        entity: Some(20 + i),
        feet,
        hull,
    };
    places.iter().enumerate().map(person).collect()
}

/// The places of a walk from the origin among `others`, one a tick, and how it stands at the end.
fn walk(
    obstacles: Vec<modkit_core::Brush>,
    others: &[ActorHull],
    target: Vec3,
    seconds: f32,
) -> (Vec<Vec3>, GoalState) {
    let physics = Physics::new(&world(obstacles));
    walk_with(make_controller(None), &physics, others, target, seconds)
}

fn walk_with(
    mut controller: Controller,
    physics: &Physics,
    others: &[ActorHull],
    target: Vec3,
    seconds: f32,
) -> (Vec<Vec3>, GoalState) {
    const TICK: f32 = 0.015;
    let mut trail = vec![Vec3::ZERO];
    controller.request(key(1), request(target), pose(Vec3::ZERO), physics, &[]);
    for _ in 0..(seconds / TICK) as usize {
        let feet = trail[trail.len() - 1];
        let updates = controller.tick(physics, &[pose(feet)], others, TICK, false);
        trail.push(updates.last().map_or(feet, |update| update.feet));
    }
    (trail, controller.status(key(1)).unwrap().clone())
}

/// d1_trainstation_04's lift: the leaf of the open door reaches four units into the link that
/// leads out, which is taken as walkable whatever stands in it.
#[test]
fn a_walker_goes_around_an_open_door_and_up_to_one_that_will_open() {
    let leaf = cube(Vec3::new(100., -60., 0.), Vec3::new(102., -9., 112.));
    let corner = [
        cube(Vec3::new(-100., 60., 0.), Vec3::new(250., 80., 100.)),
        cube(Vec3::new(-100., -80., 0.), Vec3::new(400., -60., 100.)),
    ];
    let mut map = world(corner.to_vec());
    map.brush_models = vec![modkit_core::BrushModel {
        id: 1,
        surfaces: Vec::new(),
        brushes: vec![leaf],
        mins: Vec3::new(100., -60., 0.),
        maxs: Vec3::new(102., -9., 112.),
    }];
    let door = [("classname", "func_door"), ("model", "*1")];
    map.entities = vec![modkit_core::Entity {
        properties: door.map(|(k, v)| (k.to_owned(), v.to_owned())).to_vec(),
    }];
    let physics = Physics::new(&map);
    let (hall, end) = (Vec3::X * 330., Vec3::new(330., 400., 0.));
    let walk = |open: bool| {
        let mut controller =
            make_controller(Some(graph(&[Vec3::ZERO, hall, end], &[(0, 1), (1, 2)])));
        controller.set_doors(&map);
        controller.see_doors(|_| open);
        walk_with(controller, &physics, &[], end, 14.)
    };
    let (trail, state) = walk(true);
    let last = trail[trail.len() - 1];
    assert!(state.is_arrived(), "{state:?} at {last}");
    let beside = trail.iter().find(|feet| feet.x > 88.).unwrap();
    assert!((4. ..12.).contains(&beside.y), "{beside}");
    // One that is still shut it walks straight up to, and waits there.
    let (trail, state) = walk(false);
    let last = trail[trail.len() - 1];
    assert!(!state.is_arrived());
    assert!((80. ..88.).contains(&last.x), "{last}");
}

fn widest(trail: &[Vec3]) -> f32 {
    trail.iter().map(|feet| feet.y).fold(0., f32::max)
}

#[test]
fn a_walker_turns_aside_before_it_reaches_someone() {
    let (trail, state) = walk(vec![], &standing(&[Vec3::X * 150.]), Vec3::X * 300., 8.);
    assert!(
        state.is_arrived(),
        "{state:?} at {}",
        trail[trail.len() - 1]
    );
    // It walks 80 units a second, so it sees someone 80 units off, and passes on the left.
    let turns = trail.iter().find(|feet| feet.y > 1.).unwrap();
    assert!((30. ..60.).contains(&turns.x), "{turns}");
    let beside = trail.iter().find(|feet| feet.x > 150.).unwrap();
    assert!((26. ..60.).contains(&beside.y), "{beside}");
}

#[test]
fn a_wall_on_the_left_sends_it_past_on_the_right() {
    let wall = cube(Vec3::new(-50., 20., 0.), Vec3::new(400., 40., 100.));
    let (trail, state) = walk(vec![wall], &standing(&[Vec3::X * 150.]), Vec3::X * 300., 8.);
    assert!(
        state.is_arrived(),
        "{state:?} at {}",
        trail[trail.len() - 1]
    );
    let beside = trail.iter().find(|feet| feet.x > 150.).unwrap();
    assert!((-60. ..-26.).contains(&beside.y), "{beside}");
}

/// Several walks at the same time, each from its start to its target: how they stand at the end.
fn meet(
    obstacles: Vec<modkit_core::Brush>,
    walks: &[(Vec3, Vec3)],
    seconds: f32,
) -> Vec<(Vec3, GoalState)> {
    const TICK: f32 = 0.015;
    let physics = Physics::new(&world(obstacles));
    let human = || normal_human(1., 18., 1.).unwrap();
    let mut controller = make_controller(None);
    let mut poses = Vec::new();
    let mut keys = Vec::new();
    for (i, &(start, target)) in walks.iter().enumerate() {
        let actor = 7 + i;
        if i > 0 {
            (controller.register_actor(actor, 1., human(), locomotion())).unwrap();
        }
        let mut pose = pose(start);
        pose.entity = actor;
        let key = crate::npc::GoalKey { actor, ..key(i) };
        let mut request = request(target);
        request.target_entity = actor;
        controller.request(key, request, pose, &physics, &[]);
        poses.push(pose);
        keys.push(key);
    }
    for _ in 0..(seconds / TICK) as usize {
        let hull = human().hull;
        let hulls = poses.iter().map(|pose| ActorHull {
            entity: Some(pose.entity),
            feet: pose.feet,
            hull,
        });
        let hulls: Vec<_> = hulls.collect();
        for update in controller.tick(&physics, &poses, &hulls, TICK, false) {
            poses[update.key.actor - 7].feet = update.feet;
        }
    }
    let state = |key| controller.status(key).unwrap().clone();
    let ends = poses.iter().zip(keys);
    ends.map(|(pose, key)| (pose.feet, state(key))).collect()
}

/// The plaza of d1_trainstation_02: one gets up from a bench and leaves while the next one comes
/// for the same seat, and a third follows the first.
#[test]
fn people_who_meet_beside_a_bench_pass_each_other() {
    let bench = cube(Vec3::new(-200., -40., 0.), Vec3::new(400., -14., 40.));
    let seat = Vec3::ZERO;
    let far = Vec3::X * 300.;
    let walks = [
        (seat, far),
        (Vec3::X * 200., seat),
        (Vec3::X * -80., far + Vec3::Y * 40.),
    ];
    for (feet, state) in meet(vec![bench], &walks, 15.) {
        assert!(state.is_arrived(), "{state:?} at {feet}");
    }
}

#[test]
fn a_place_that_someone_stands_on_is_not_circled_for_good() {
    let taken = Vec3::X * 100.;
    let (trail, state) = walk(vec![], &standing(&[taken]), taken, 12.);
    assert!(!state.is_arrived());
    let later = &trail[trail.len() / 2..];
    let moved = later.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    assert!(moved < 40., "{moved} units in the second half");
}

#[test]
fn a_walk_to_someone_goes_straight_up_to_him() {
    let mut someone = standing(&[Vec3::X * 100.]);
    // The one whom the request names.
    someone[0].entity = Some(9);
    let (trail, _) = walk(vec![], &someone, Vec3::X * 100., 4.);
    let end = trail[trail.len() - 1];
    assert!(widest(&trail) < 1. && end.x > 70., "{end}");
}

#[test]
fn who_walks_ahead_the_same_way_is_not_in_the_way() {
    let own = Vec2::X * 80.;
    let weight = |x: f32, y: f32| ahead_of(0.5, own, Vec2::new(x, y));
    assert_eq!(weight(80., 0.), 0.);
    // Slower, standing, or the other way.
    assert_eq!(weight(60., 0.), 0.5);
    assert_eq!(weight(0., 0.), 0.5);
    assert_eq!(weight(-80., 0.), 0.5);
    // Somewhat to the side.
    assert_eq!(weight(80., 60.), 0.125);
    assert_eq!(weight(60., 80.), 0.25);
}

/// A walk of `distance` straight ahead, to the end of its route or to a corner of it.
fn leg(distance: f32, last: bool) -> Leg {
    Leg {
        feet: Vec3::ZERO,
        waypoint: Vec2::X * distance,
        direction: Vec2::X,
        distance,
        goal: last,
        last,
        speed: 80.,
        reach: 80.,
    }
}

#[test]
fn a_corner_counts_as_reached_where_someone_stands_just_before_it() {
    let half_width = 13.;
    assert!(leg(40., false).is_reached(30., half_width));
    assert!(
        !leg(40., false).is_reached(20., half_width),
        "too short of it"
    );
    assert!(!leg(60., false).is_reached(50., half_width), "not near");
    assert!(!leg(40., true).is_reached(30., half_width), "the end");
}

#[test]
fn a_small_turn_waits_until_the_walker_is_past_a_corner() {
    let [slight, wide] = [0.2, 0.4].map(Vec2::from_angle);
    assert!(leg(20., false).turns_later(60., slight));
    assert!(!leg(20., false).turns_later(60., wide));
    assert!(!leg(20., false).turns_later(40., slight), "someone is near");
    assert!(
        !leg(40., false).turns_later(60., slight),
        "the corner is not"
    );
}

#[test]
fn a_circle_takes_more_the_nearer_it_is() {
    let leg = leg(300., true);
    let at = |x: f32| circle(Vec2::X * x, 40., &leg);
    assert_eq!(at(121.), None, "past the end of the look");
    let far = at(80.).unwrap();
    assert!(
        (far.weight - 0.5).abs() < 1e-5 && (far.span - 60.).abs() < 1e-3,
        "{far:?}"
    );
    let near = at(44.).unwrap();
    assert!(near.weight > 0.94 && near.span > 160., "{near:?}");
    assert_eq!(at(30.).unwrap().span, INSIDE);
    assert_eq!(at(-41.), None, "behind");
    assert!(at(-39.).is_some(), "behind, but touching");
}
