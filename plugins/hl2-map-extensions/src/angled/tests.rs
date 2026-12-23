use super::Pose;
use crate::MapExtensions;
use crate::geometry::Aabb;
use glam::Vec3;
use modkit_core::{
    World,
    movement::{Input, Player},
    world_extension::WorldExtension,
};

#[test]
fn only_new_grass_exclusions_follow_the_building() {
    let mut world = World::default();
    let patch = [Vec3::ZERO, Vec3::new(2., 4., 1.)];
    world.bare.push(patch);
    let start = super::Start::new(&world, &[]);
    world.bare.push(patch);
    Pose::new([10., 20., 90.]).finish(start, &mut world, &mut []);
    assert_eq!(world.bare[0], patch);
    assert!(world.bare[1][0].abs_diff_eq(Vec3::new(6., 20., 0.), 0.001));
    assert!(world.bare[1][1].abs_diff_eq(Vec3::new(10., 22., 1.), 0.001));
}

#[test]
fn octagonal_cut_has_one_joint_per_corner_and_keeps_the_floor() {
    let pose = Pose::new([137., -80., 22.5]);
    let mut world = World::default();
    let mut solid = Aabb {
        min: Vec3::splat(-128.),
        max: Vec3::splat(128.),
    }
    .brush(1);
    pose.solid(&mut solid);
    world.brushes.push(solid);
    let points: Vec<_> = (0..8)
        .map(|i| glam::Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * 64.)
        .collect();
    let volume = crate::building::outline::volumes(
        Aabb {
            min: Vec3::splat(-64.),
            max: Vec3::splat(64.),
        },
        &points,
    )
    .remove(0);
    assert_eq!(pose.carve(&mut world, &volume), [0]);
    assert_eq!(world.brushes.len(), 10);
    let centre = pose.point(Vec3::ZERO);
    for direction in points
        .iter()
        .map(|p| p.extend(0.))
        .chain([Vec3::Z * 64., Vec3::NEG_Z * 64.])
    {
        let end = pose.point(direction * 1.5);
        let hit = world.trace(centre, end, Vec3::ZERO, Vec3::ZERO);
        assert!((hit.fraction - 2. / 3.).abs() < 0.005);
    }
}

#[test]
fn eight_arch_wedges_stay_local_and_leave_the_window_open() {
    use crate::geometry::Facing;
    let pose = Pose::new([0.; 3]);
    let mut world = World::default();
    let wall = Aabb {
        min: Vec3::new(0., -160., 0.),
        max: Vec3::new(16., 160., 320.),
    };
    world.brushes.push(wall.brush(1));
    let hole = crate::wall::sides::Hole {
        rect: crate::geometry::Rect {
            min: glam::Vec2::new(-32., 56.),
            max: glam::Vec2::new(32., 136.),
        },
        rise: Some(12.),
    };
    let front = Facing { axis: 0, sign: 1. };
    let wall = crate::wall::sides::Wall::flat(front, 16., 0.);
    let opening = wall.volume(hole, 16.).unwrap();
    pose.carve(&mut world, &opening);
    let wedges: Vec<_> = world
        .brushes
        .iter()
        .filter(|b| {
            b.planes.iter().any(|p| {
                p.normal.z < -0.1
                    && p.normal.y.abs() > 0.01
                    && (p.distance - p.normal.dot(Vec3::new(8., 0., 136.))).abs() < 20.
            })
        })
        .collect();
    assert_eq!(wedges.len(), 8);
    for part in wedges {
        for p in super::carve::brush_vertices(part) {
            assert!(p.z <= 152.01 && p.y.abs() <= 48.01);
        }
    }
    for y in -31..32 {
        let start = Vec3::new(-10., y as f32, 100.);
        assert_eq!(
            world
                .trace(start, start + Vec3::X * 40., Vec3::ZERO, Vec3::ZERO)
                .fraction,
            1.
        );
    }
}

#[test]
fn local_frame_preserves_a_wall_while_cutting_the_door() {
    let pose = Pose::new([100., -40., 45.]);
    let wall = Aabb {
        min: Vec3::new(0., -64., 0.),
        max: Vec3::new(20., 64., 160.),
    };
    let mut b = wall.brush(1);
    pose.solid(&mut b);
    let mut world = World::default();
    world.brushes.push(b);
    let hole = Aabb {
        min: Vec3::new(0., -32., 0.),
        max: Vec3::new(20., 32., 112.),
    };
    assert_eq!(pose.carve(&mut world, &hole.brush(1)), [0]);
    let open = |y, z| {
        world
            .trace(
                pose.point(Vec3::new(-16., y, z)),
                pose.point(Vec3::new(48., y, z)),
                Vec3::ZERO,
                Vec3::ZERO,
            )
            .fraction
            == 1.
    };
    assert!(open(0., 60.));
    assert!(!open(40., 60.));
    assert!(!open(0., 120.));
}

#[test]
#[ignore = "needs the owned installation"]
fn owned_square_stairs_reach_the_landing() {
    use source_assets::{bsp::Bsp, install, vpk::Vfs};
    let install = install::discover().unwrap();
    let vfs = Vfs::mount_game(&install, "hl2").unwrap();
    let map = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
    let mut world = Bsp::parse(&map)
        .unwrap()
        .world("d1_trainstation_02")
        .unwrap();
    let ext = MapExtensions::builtin().unwrap();
    ext.extend("hl2", "d1_trainstation_02", &mut world, &crate::NO_MODELS);
    // World brushes only: the opening is clear of the movable door.
    let pose = Pose::new([-1409.84, -1030.49, 45.]);
    let mut player = Player::new(pose.point(Vec3::new(-60., 0., 64.1)));
    let input = Input {
        forward: 1.,
        yaw: 45f32.to_radians(),
        ..Input::default()
    };
    for _ in 0..260 {
        player.step(input, &world, 0.015);
    }
    let p = pose.rotation.conjugate() * (player.feet - pose.origin);
    assert!(p.z >= 191. && p.x > 475., "stopped at {p}");

    let path = [
        Vec3::new(224., 0., 64.1),
        Vec3::new(224., -119., 64.1),
        Vec3::new(100., -119., 64.1),
        Vec3::new(100., -265., 64.1),
        Vec3::new(90., -335., 64.1),
        Vec3::new(90., -447., 64.1),
    ];
    let hull_min = Vec3::new(-16., -16., 0.);
    let hull_max = Vec3::new(16., 16., 72.);
    for (i, seg) in path.windows(2).enumerate() {
        let (a, b) = (seg[0], seg[1]);
        let (start, end) = (pose.point(a), pose.point(b));
        let hit = world.trace(start, end, hull_min, hull_max);
        assert!(
            hit.fraction == 1. && !hit.start_solid,
            "segment {i} {a} -> {b} blocked at fraction {} (world {start} -> {end})",
            hit.fraction
        );
        let length = a.distance(b);
        let steps = (length / 8.).ceil() as usize;
        for step in 0..=steps {
            let distance = (step as f32 * 8.).min(length);
            let local = a.lerp(b, distance / length);
            let start = pose.point(local);
            let down = start + Vec3::NEG_Z * 8.;
            let hit = world.trace(start, down, Vec3::ZERO, Vec3::ZERO);
            let floor = start + (down - start) * hit.fraction;
            assert!(
                (floor.z - 64.).abs() <= 1.,
                "segment {i} floor at {local} (world {start}) was z {} (fraction {})",
                floor.z,
                hit.fraction
            );
        }
    }

    // The brick between the square's window and the bay stays closed.
    for y in (-366..-310).step_by(4) {
        let start = Vec3::new(-120., y as f32, 100.);
        let end = start + Vec3::X * 300.;
        let hit = world.trace(pose.point(start), pose.point(end), Vec3::ZERO, Vec3::ZERO);
        let reach = start.x + hit.fraction * 300.;
        assert!(reach < 52., "y {y}: open to {reach}");
    }

    // From the middle of the round room its wall is as far everywhere, but for the way in
    // and the two windows.
    let middle = Vec3::new(73.77, -449.26, 100.);
    let openings = [50..=100, 120..=168, 200..=236];
    for degrees in (0..360).filter(|d| !openings.iter().any(|o| o.contains(d))) {
        let (sin, cos) = (degrees as f32).to_radians().sin_cos();
        let end = middle + Vec3::new(cos, sin, 0.) * 200.;
        let hit = world.trace(pose.point(middle), pose.point(end), Vec3::ZERO, Vec3::ZERO);
        let reach = hit.fraction * 200.;
        assert!((73. ..100.).contains(&reach), "{degrees}: wall at {reach}");
    }
}

/// A face in the plane of a hole's side goes with the solid it was on, and stays on what is
/// left around the hole.
#[test]
fn faces_flush_with_a_hole_go_with_their_solid() {
    use crate::format::Panel;
    let panel: Panel =
        serde_json::from_str(r#"{ "id": "w", "material": "m", "thickness": 8, "repeat": 64 }"#)
            .unwrap();
    let hole = Aabb {
        min: Vec3::new(-8., -32., 0.),
        max: Vec3::new(8., 32., 64.),
    };
    for yaw in [0., 45.] {
        let pose = Pose::new([500., -900., yaw]);
        let mut world = World::default();
        for sign in [1., -1.] {
            let facing = crate::geometry::Facing { axis: 1, sign };
            let mut face = panel.box_face(facing, 32., hole);
            pose.surface(&mut face);
            world.surfaces.push(face);
        }
        pose.carve(&mut world, &hole.brush(1));
        assert!(
            world.surfaces[0].indices.is_empty(),
            "{yaw}: it looked out of the hole"
        );
        let stays = &world.surfaces[1];
        let corner = |i: u32| stays.vertices[i as usize].position;
        let triangles = stays.indices.as_chunks::<3>().0.iter();
        let area: f32 = triangles
            .map(|t| hl2_map_edit::polygon::area(t.map(corner)))
            .sum();
        assert!((area - 16. * 64.).abs() < 1., "{yaw}: {area}");
    }
}

/// A side that leans a hair is no bevel, so a piece with one still gets its box.
#[test]
fn a_piece_that_leans_a_hair_still_has_its_box() {
    let pose = Pose::new([0., 0., 0.005]);
    let whole = Aabb {
        min: Vec3::splat(-64.),
        max: Vec3::splat(64.),
    };
    let mut solid = whole.brush(1);
    pose.solid(&mut solid);
    let mut world = World::default();
    world.brushes.push(solid);
    let hole = Aabb {
        min: Vec3::new(-16., -16., -65.),
        max: Vec3::new(16., 16., 65.),
    };
    assert_eq!(pose.carve(&mut world, &hole.brush(1)), [0]);
    assert!(world.brushes.len() > 1);
    assert!(world.brushes.iter().all(|b| Aabb::enclosing(b).is_some()));
}
