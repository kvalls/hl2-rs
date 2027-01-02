use super::*;
use glam::Quat;
use rapier3d::prelude::SharedShape;

/// An upright drum of twelve sides, half as tall as wide, and how its corners lie.
fn drum(radius: f32) -> (SharedShape, Vec<Vec2>) {
    let around: Vec<Vec2> = (0..12)
        .map(|corner| Vec2::from_angle(corner as f32 * std::f32::consts::TAU / 12.) * radius)
        .collect();
    let corners: Vec<Vec3> = [-0.5, 0.5]
        .iter()
        .flat_map(|height| around.iter().map(move |at| at.extend(height * radius)))
        .collect();
    (SharedShape::convex_hull(&corners).unwrap(), around)
}

fn slab() -> SharedShape {
    SharedShape::cuboid(2., 2., 0.1)
}

/// A step of the contact stage for two shapes, the second at `pos12` against the first.
fn step(one: &SharedShape, two: &SharedShape, pos12: Pose, manifolds: &mut Vec<ContactManifold>) {
    WholeFaces
        .contact_manifolds(&pos12, &**one, &**two, 0.05, manifolds, &mut None)
        .unwrap();
}

/// The points between two shapes that have not touched before, the second upright at `place`.
fn points(one: &SharedShape, two: &SharedShape, place: Vec3) -> Vec<Point> {
    let mut manifolds = Vec::new();
    step(one, two, Pose::from_translation(place), &mut manifolds);
    manifolds
        .into_iter()
        .flat_map(|manifold| manifold.points)
        .collect()
}

/// Whether one of the points is at this place of the plane, with this gap.
fn has(points: &[Point], at: Vec2, gap: f32) -> bool {
    points.iter().any(|point| {
        point.local_p1.truncate().distance(at) < 1e-3 && (point.dist - gap).abs() < 1e-3
    })
}

#[test]
fn a_base_meets_the_floor_with_every_corner() {
    let (drum, around) = drum(0.4);
    let place = Pose::from_translation(Vec3::Z * (0.1 + 0.2 + 0.01));
    let across = [Vec3::X, Vec3::Y];
    let floor = Face::of(&*slab(), Vec3::Z, &Pose::IDENTITY, across).unwrap();
    let base = Face::of(&*drum, -Vec3::Z, &place, across).unwrap();
    for (one, two, axis) in [(&floor, &base, Vec3::Z), (&base, &floor, -Vec3::Z)] {
        let mut found = Vec::new();
        overlap(one, two, axis, |places, names| found.push((places, names)));
        assert_eq!(found.len(), 12);
        for corner in &around {
            let here = |places: &[Vec3; 2]| {
                let gap = (places[1] - places[0]).dot(axis);
                places[0].truncate().distance(*corner) < 1e-4 && (gap - 0.01).abs() < 1e-4
            };
            assert_eq!(
                found.iter().filter(|(places, _)| here(places)).count(),
                1,
                "{corner}"
            );
        }
    }
}

#[test]
fn four_corners_all_around_carry_it() {
    let (drum, _) = drum(0.4);
    let half = |far: Vec3| [Vec3::new(-9., -9., 0.1), Vec3::new(9., 9., 0.1), far];
    let (left, right) = (half(Vec3::new(-9., 9., 0.1)), half(Vec3::new(9., -9., 0.1)));
    let corners: Vec<Vec3> = left.into_iter().chain(right).collect();
    let mesh = SharedShape::trimesh(corners, vec![[0, 1, 2], [4, 3, 5]]).unwrap();
    for floor in [slab(), mesh] {
        let found = points(&floor, &drum, Vec3::Z * 0.31);
        // To every side there is ground at two thirds of the radius at least.
        for turn in 0..36 {
            let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 36.);
            let reach = found.iter().map(|point| point.local_p1.truncate().dot(way));
            assert!(reach.fold(0., f32::max) > 0.4 * 0.66, "{way} in {found:?}");
        }
    }
}

#[test]
fn they_stay_the_same_until_another_corner_lies_lower() {
    let (drum, _) = drum(0.4);
    let mut manifolds = Vec::new();
    // Lean toward `way` by so many degrees, about the middle of the base.
    let lean = |way: f32, degrees: f32| {
        let axis = Vec2::from_angle(way).perp().extend(0.);
        let turn = Quat::from_axis_angle(axis, degrees.to_radians());
        Pose::from_parts(Vec3::Z * 0.12 + turn * (Vec3::Z * 0.2), turn)
    };
    step(&slab(), &drum, lean(0., 0.), &mut manifolds);
    let names = |manifolds: &[ContactManifold]| {
        let mut names: Vec<_> = manifolds[0].points.iter().map(|point| point.fid2).collect();
        names.sort_by_key(|name| format!("{name:?}"));
        names
    };
    let first = names(&manifolds);
    assert_eq!(first.len(), 4);
    for turn in 0..24 {
        step(
            &slab(),
            &drum,
            lean(turn as f32 * std::f32::consts::TAU / 24., 0.3),
            &mut manifolds,
        );
        assert_eq!(names(&manifolds), first);
    }
    for turn in 0..12 {
        let way = turn as f32 * std::f32::consts::TAU / 12.;
        step(&slab(), &drum, lean(way, 8.), &mut manifolds);
        let lowest = manifolds[0]
            .points
            .iter()
            .min_by(|a, b| a.dist.total_cmp(&b.dist))
            .unwrap();
        let along = lowest.local_p1.truncate().dot(Vec2::from_angle(way));
        assert!(along > 0.39, "{turn}: {along}");
    }
}

#[test]
fn what_stands_on_a_lid_has_ground_up_to_its_rim() {
    let (drum, _) = drum(0.4);
    let small = SharedShape::cuboid(0.03, 0.03, 0.05);
    for turn in 0..24 {
        let middle = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 24.) * 0.33;
        let found = points(&drum, &small, middle.extend(0.2 + 0.05 + 0.01));
        for corner in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
            let corner = middle + Vec2::from(corner) * 0.03;
            assert!(
                has(&found, corner, 0.01),
                "{corner} of {middle} in {found:?}"
            );
        }
    }
    // Half over the rim, the outline of the lid bounds it.
    let found = points(&drum, &small, Vec3::new(0.4, 0.01, 0.26));
    assert!(found.len() > 2);
    assert!(
        found
            .iter()
            .all(|point| point.local_p1.truncate().length() < 0.401),
        "{found:?}"
    );
}

#[test]
fn boxes_keep_the_librarys_points() {
    let (one, two) = (
        SharedShape::cuboid(1., 1., 0.5),
        SharedShape::cuboid(0.3, 0.2, 0.1),
    );
    let corners: Vec<Vec3> = (0..8)
        .map(|corner| Vec3::from([0, 1, 2].map(|axis| (corner >> axis & 1) as f32 - 0.5)))
        .collect();
    let hull = SharedShape::convex_hull(&corners).unwrap();
    assert!(!has_round_face(&*hull) && has_round_face(&*drum(0.4).0));
    for (one, two, place) in [(&one, &two, 0.61), (&one, &hull, 1.01)] {
        let pos12 = Pose::from_translation(Vec3::new(0.1, 0.2, place));
        let (mut ours, mut theirs) = (Vec::new(), Vec::new());
        step(one, two, pos12, &mut ours);
        DefaultQueryDispatcher
            .contact_manifolds(&pos12, &**one, &**two, 0.05, &mut theirs, &mut None)
            .unwrap();
        let places = |manifolds: &[ContactManifold]| -> Vec<Vec3> {
            manifolds
                .iter()
                .flat_map(|m| m.points.iter().map(|point| point.local_p1))
                .collect()
        };
        assert_eq!(places(&ours), places(&theirs));
        assert!(places(&ours).len() >= 4);
    }
}
