use super::*;
use modkit_core::Entity;

fn track(name: &str, target: &str, origin: &str) -> Entity {
    let pairs = [
        ("classname", "path_track"),
        ("targetname", name),
        ("target", target),
        ("origin", origin),
    ];
    Entity {
        properties: (pairs.iter())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

/// Four nodes, 1000 units apart along x.
fn paths() -> Paths {
    let world = World {
        entities: vec![
            track("a", "b", "0 0 0"),
            track("b", "c", "1000 0 0"),
            track("c", "d", "2000 0 0"),
            track("d", "", "3000 0 0"),
        ],
        ..Default::default()
    };
    Paths::new(&world)
}

const REACH: Reach = Reach {
    arrival: 128.,
    threshold: 128.,
    avoid: 512.,
};

fn view<'a>(paths: &'a Paths, x: f32, sees: &'a dyn Fn(Vec3, Vec3) -> bool) -> View<'a> {
    let origin = Vec3::new(x, 0., 0.);
    View {
        now: 10.,
        paths,
        origin,
        center: origin,
        velocity: Vec3::ZERO,
        enemy: None,
        sees,
    }
}

#[test]
fn it_flies_to_a_node_along_the_path_and_passes_each() {
    let (paths, sees) = (paths(), |_: Vec3, _: Vec3| true);
    let mut p = TrackPather::new(REACH, Vec3::new(-300., 0., 0.), 0.);
    let v = view(&paths, -300., &sees);
    assert!(p.input(&v, "flytospecifictrackviapath", "D"));
    // The nearest node of the path first, whatever the end is.
    assert_eq!((p.current, p.dest, p.forced), (Some(0), Some(3), true));
    let mut passed = Vec::new();
    for x in [-100., 900., 1950., 2950.] {
        passed.extend(p.update(&view(&paths, x, &sees)));
    }
    assert_eq!(passed, [0, 1, 2, 3]);
    // There, it rests.
    assert_eq!((p.current, p.forced, p.desired.x), (Some(3), false, 3000.));
}

#[test]
fn a_patrol_turns_at_the_end_of_the_path() {
    let (paths, sees) = (paths(), |_: Vec3, _: Vec3| true);
    let mut p = TrackPather::new(REACH, Vec3::new(1900., 0., 0.), 0.);
    let v = view(&paths, 1900., &sees);
    p.input(&v, "flytospecifictrackviapath", "c");
    p.input(&v, "startpatrol", "");
    // Not at the end yet: it goes on to it.
    p.update(&v);
    assert_eq!((p.current, p.dest, p.forward), (Some(3), Some(3), true));
    p.update(&view(&paths, 2950., &sees));
    assert_eq!((p.current, p.dest, p.forward), (Some(2), Some(0), false));
}

#[test]
fn it_takes_the_farthest_node_that_sees_its_enemy_and_is_not_too_near() {
    let paths = paths();
    let sees = |from: Vec3, _: Vec3| from.x < 2500.;
    let mut p = TrackPather::new(REACH, Vec3::ZERO, 0.);
    p.input(&view(&paths, 0., &sees), "settrack", "a");
    let mut v = view(&paths, 0., &sees);
    v.enemy = Some(Vec3::new(400., 0., 0.));
    p.update(&v);
    assert_eq!(p.dest, Some(2), "the last node does not see him");
    let mut near = TrackPather::new(REACH, Vec3::ZERO, 0.);
    near.input(&v, "settrack", "a");
    near.input(&v, "choosenearestpathpoint", "");
    near.update(&v);
    assert_eq!(near.dest, Some(1), "the first node is within 512 units");
}

#[test]
fn it_leads_its_enemy_along_the_path_and_turns_when_he_does() {
    let (paths, sees) = (paths(), |_: Vec3, _: Vec3| true);
    let mut p = TrackPather::new(REACH, Vec3::ZERO, 0.);
    p.input(&view(&paths, 0., &sees), "settrack", "a");
    p.lead(true, &paths);
    p.lead_distance = 800.;
    let hunts = |p: &mut TrackPather, x: f32, enemy: Vec3| {
        let mut v = view(&paths, x, &sees);
        v.enemy = Some(enemy);
        p.update(&v)
    };
    // He is at 500, 100 to the right of the path: it wants the point 800 ahead of him.
    hunts(&mut p, 0., Vec3::new(500., -100., -300.));
    let beside = p.beside.unwrap();
    assert_eq!((beside.node, beside.point.x, beside.off), (1, 500., 100.));
    assert_eq!((p.desired.x, p.dest), (1300., Some(2)));
    hunts(&mut p, 900., Vec3::new(500., -100., -300.));
    assert_eq!((p.current, p.forward), (Some(2), true));
    let v = view(&paths, 1100., &sees);
    // On its way it does not fly past that point, and keeps to its side of the path.
    assert_eq!(p.point_along(&v, 100., 0.).x, 1200.);
    assert_eq!(p.point_along(&v, 900., 50.), Vec3::new(1300., -50., 0.));
    assert!((p.distance_to_enemy(&v) + 600.).abs() < 1., "behind it");
    assert!((p.distance_to_desired(&v) - 200.).abs() < 1.);
    assert_eq!(p.enemy_speeds(Vec3::new(-300., 40., 0.)), (-300., -40.));
    // Behind him now: back to the first segment.
    p.lead_distance = -300.;
    hunts(&mut p, 1300., Vec3::new(500., -100., -300.));
    assert_eq!((p.desired.x, p.dest, p.forward), (200., Some(1), false));
}

#[test]
fn it_slows_for_the_end_of_its_way() {
    let (paths, sees) = (paths(), |_: Vec3, _: Vec3| true);
    let mut p = TrackPather::new(REACH, Vec3::ZERO, 0.);
    let v = view(&paths, 0., &sees);
    p.input(&v, "flytospecifictrackviapath", "c");
    p.update(&v);
    assert_eq!(p.current, Some(1));
    assert!((p.arrival_velocity(&paths) - Vec3::X).length() < 1e-4);
    p.update(&view(&paths, 1000., &sees));
    assert_eq!(p.arrival_velocity(&paths), Vec3::ZERO);
}

#[test]
fn a_track_leads_its_other_way_while_the_map_has_it_so() {
    let mut fork = track("b", "c", "1000 0 0");
    fork.properties.push(("altpath".into(), "side".into()));
    let world = World {
        entities: vec![
            track("a", "b", "0 0 0"),
            fork,
            track("c", "", "2000 0 0"),
            track("side", "", "1000 900 0"),
        ],
        ..Default::default()
    };
    let mut paths = Paths::new(&world);
    assert_eq!(paths.walk(0, true), [0, 1, 2]);
    assert_eq!(paths.walk(3, false), [3, 1, 0]);
    let mut trains = crate::trains::Trains::default();
    trains.path_alternate.insert(1, true);
    paths.refresh(&trains);
    assert_eq!(paths.walk(0, true), [0, 1, 3]);
    trains.path_alternate.insert(1, false);
    trains.path_enabled.insert(2, false);
    paths.refresh(&trains);
    assert_eq!(paths.walk(0, true), [0, 1]);
}
