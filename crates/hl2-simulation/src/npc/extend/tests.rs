use super::*;
use crate::npc::tests::{cube, key, make_controller, pose, request, world};
use crate::physics::Physics;

/// A floor and a long wall with one doorway far to the side of the straight way across.
fn walled() -> Physics {
    Physics::new(&world(vec![
        cube(Vec3::new(-600., -600., -16.), Vec3::new(600., 600., 0.)),
        cube(Vec3::new(92., -600., 0.), Vec3::new(108., 224., 128.)),
        cube(Vec3::new(92., 288., 0.), Vec3::new(108., 600., 128.)),
    ]))
}

fn grid() -> Vec<Vec3> {
    let spots = (-1..=8).flat_map(|x| (-1..=8).map(move |y| (x, y)));
    spots
        .map(|(x, y)| Vec3::new(x as f32 * 56. - 40., y as f32 * 56. - 40., 0.))
        .chain([Vec3::new(64., 256., 0.), Vec3::new(136., 256., 0.)])
        .collect()
}

fn built(physics: &Physics, controller: &mut Controller) -> (usize, usize) {
    for _ in 0..400 {
        controller.extend_graph(physics);
    }
    let (added, done) = controller.nav_extension().expect("points");
    assert!(done);
    added
}

#[test]
fn linked_points_route_through_a_doorway_and_dropping_them_restores_the_graph() {
    let physics = walled();
    let mut controller = make_controller(None);
    let target = Vec3::new(200., 0., 0.);
    let start = |controller: &mut Controller| {
        controller.request(key(1), request(target), pose(Vec3::ZERO), &physics, &[])
    };
    assert!(!matches!(start(&mut controller), GoalState::Moving));
    controller.set_nav_points(&grid());
    let (nodes, links) = built(&physics, &mut controller);
    assert!(nodes > 50 && links > 100, "{nodes} nodes, {links} links");
    controller.forget(key(1));
    let mut controller = make_controller(None);
    controller.set_nav_points(&grid());
    built(&physics, &mut controller);
    assert_eq!(start(&mut controller), GoalState::Moving);
    let route = &controller.snapshots()[0].route_feet;
    assert!(route.iter().any(|p| p.y > 224.), "{route:?}");
    let extension = controller.extension.as_ref().expect("points");
    // Routes far from the added nodes keep to the map's graph.
    assert!(!extension.covers(Vec3::new(5000., 0., 0.)));
    controller.set_nav_points(&[]);
    assert!(controller.nav_extension().is_none());
}
