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
    let volume = crate::building::outline::volume(
        Aabb {
            min: Vec3::splat(-64.),
            max: Vec3::splat(64.),
        },
        &points,
    )
    .unwrap();
    assert_eq!(pose.carve(&mut world, &volume), 1);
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
    let opening = crate::arch::hole(
        Vec3::new(8., 0., 96.),
        Facing { axis: 0, sign: 1. },
        glam::Vec2::new(64., 80.),
        12.,
        (0., 16.),
    )
    .unwrap();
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
    assert_eq!(pose.carve(&mut world, &hole.brush(1)), 1);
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
    for _ in 0..190 {
        player.step(input, &world, 0.015);
    }
    let p = pose.rotation.conjugate() * (player.feet - pose.origin);
    assert!(p.z >= 127. && p.x > 330., "stopped at {p}");
}
