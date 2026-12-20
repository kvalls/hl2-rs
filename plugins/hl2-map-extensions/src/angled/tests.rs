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
