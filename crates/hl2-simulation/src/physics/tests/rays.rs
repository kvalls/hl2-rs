use super::*;

#[test]
fn sun_sight_stops_at_sky_and_passes_through_prop_gaps() {
    let world = native_prop_world();
    let physics = Physics::new(&world);
    let center = world.model_instances[0].origin + Vec3::Z * 10.;
    let start = center - Vec3::Y * 40.;
    assert!(!physics.sight_blocked(start, start + Vec3::Y * 10., &[]));
    assert!(physics.sight_blocked(start, center, &[]));
    assert!(!physics.sight_blocked(center - Vec3::X * 40., center + Vec3::X * 40., &[]));
}

#[test]
fn a_spawned_npc_hull_blocks_rays_and_follows_its_state() {
    let world = World::default();
    let mut physics = Physics::new(&world);
    physics.add_entity_hull(
        7,
        Vec3::new(-13., -13., 0.),
        Vec3::new(13., 13., 72.),
        Vec3::new(100., 0., 0.),
    );
    physics.refresh_entity_queries();
    let hit = physics.projectile_ray(Vec3::new(0., 0., 36.), Vec3::new(200., 0., 36.), &[]);
    assert_eq!(hit.map(|h| h.entity), Some(7));
    assert!(
        (hit.unwrap().position.x - 87.).abs() < 0.5,
        "front face at 100 - 13"
    );
    physics.set_entity(7, Vec3::new(100., 200., 0.), Quat::IDENTITY, true);
    physics.refresh_entity_queries();
    assert!(physics
        .projectile_ray(Vec3::new(0., 0., 36.), Vec3::new(200., 0., 36.), &[])
        .is_none());
}

#[test]
fn ray_blocked_matches_projectile_ray_presence() {
    let mut world = World::default();
    world.brushes.push(bounds_brush(
        Vec3::new(100., -32., -32.),
        Vec3::new(120., 32., 32.),
    ));
    let mut physics = Physics::new(&world);
    physics.add_entity_hull(
        3,
        Vec3::new(-10., -10., -10.),
        Vec3::new(10., 10., 10.),
        Vec3::new(50., 0., 0.),
    );
    physics.refresh_entity_queries();
    let queries = [
        (Vec3::ZERO, Vec3::X * 30., &[][..]),
        (Vec3::ZERO, Vec3::X * 80., &[]),
        (Vec3::ZERO, Vec3::X * 80., &[3]),
        (Vec3::ZERO, Vec3::X * 150., &[3]),
        // The player shares the world's id; who leaves him out still meets the walls.
        (Vec3::ZERO, Vec3::X * 150., &[3, usize::MAX]),
    ];
    for (start, end, excluded) in queries {
        assert_eq!(
            physics.ray_blocked(start, end, excluded),
            physics.projectile_ray(start, end, excluded).is_some(),
            "mismatch for {start} -> {end} excluding {excluded:?}"
        );
        assert_eq!(
            physics.sight_blocked(start, end, excluded),
            physics.sight_ray(start, end, excluded).is_some(),
            "sight mismatch for {start} -> {end} excluding {excluded:?}"
        );
    }
}
