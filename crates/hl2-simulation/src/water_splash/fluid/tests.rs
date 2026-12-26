use super::*;
use crate::entities::Scene;
use crate::projectiles::detonation::tests::box_brush;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

fn crate_body(velocity_z: f32, half: f32) -> FluidBody {
    FluidBody {
        min: Vec3::splat(-half),
        max: Vec3::splat(half),
        velocity: Vec3::Z * velocity_z,
        mass: 50.,
        axes: [Vec3::X, Vec3::Y],
        extents: [half, half],
    }
}

#[test]
fn the_guard_remembers_the_first_touch_for_two_seconds_without_refreshing_it() {
    let mut touches = FluidTouches::default();
    let body = RigidBodyHandle::from_raw_parts(1, 0);
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), false, 0.),
        None,
        "first sight: dry"
    );
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), true, 0.),
        Some(true),
        "first entry"
    );
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), true, 0.1),
        None,
        "still inside"
    );
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), false, 0.2),
        None,
        "out within 0.5 s"
    );
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), true, 0.3),
        None,
        "back within 0.5 s"
    );
    // The first touch's time stays: 1 s after it the exit splashes.
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), false, 1.),
        Some(false)
    );
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), true, 1.2),
        Some(true)
    );
    touches.update(2.5);
    assert!(touches.events.is_empty(), "forgotten after FLUID_TIME_MAX");
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), false, 2.5),
        Some(false),
        "a new memory"
    );
    assert_eq!(touches.touch(body, FluidKey::Body(body), true, 2.6), None);
}

#[test]
fn pressure_decides_between_splash_ripple_and_nothing() {
    let mut splashes = crate::water_splash::EnvSplashes::default();
    // 50 kg, 32 units across at 300 u/s: speed 4.6, a splash of 8.86 plus up to 2.
    let fast = crate_body(-300., 16.);
    assert!((splash_speed(&fast) - 4.608).abs() < 0.01);
    let effects = splashes.physics_splash(&fast, Vec3::ZERO);
    assert_eq!(effects.len(), 1, "256 square units: no corner splashes");
    let (_, scale, ripple_only) = effects[0];
    assert!(!ripple_only && (8.85..10.86).contains(&scale), "{scale}");
    // Rising out at the same speed splashes the same.
    assert!((splash_speed(&crate_body(300., 16.)) - 4.608).abs() < 0.01);
    let slow = splashes.physics_splash(&crate_body(-60., 16.), Vec3::ZERO);
    assert!(
        matches!(slow[..], [(_, _, true)]),
        "speed 0.18 only ripples"
    );
    let still = splashes.physics_splash(&crate_body(-30., 16.), Vec3::ZERO);
    assert!(still.is_empty(), "speed 0.05 does nothing");
    // Wider than 500 square units: one to four more at the corners.
    let wide = splashes.physics_splash(&crate_body(-300., 32.), Vec3::ZERO);
    assert!((2..=5).contains(&wide.len()), "{wide:?}");
    for (position, _, _) in &wide[1..] {
        let off = position.abs() - Vec3::new(32., 32., 0.);
        assert!(
            off.x.abs() <= 4. && off.y.abs() <= 4. && position.z == 0.,
            "{position}"
        );
    }
}

/// A 32-unit box of `mass` falling at 400 u/s, 20 units above a pool whose surface is z 0.
fn falling_box(physics: &mut Physics) -> RigidBodyHandle {
    let body = RigidBodyBuilder::dynamic()
        .translation(Vec3::new(0., 0., 20.) * SCALE)
        .linvel(Vec3::new(0., 0., -400.) * SCALE)
        .build();
    let handle = physics.bodies.insert(body);
    let half = 16. * SCALE;
    let collider = ColliderBuilder::cuboid(half, half, half).mass(50.).build();
    physics
        .colliders
        .insert_with_parent(collider, handle, &mut physics.bodies);
    handle
}

fn pool_scene() -> Scene {
    let mut pool = box_brush(Vec3::new(-256., -256., -128.), Vec3::new(256., 256., 0.));
    pool.contents = super::super::CONTENTS_WATER;
    let mut scene = Scene::default();
    scene.trains.water = modkit_core::BrushSet::new(vec![pool]);
    scene
}

fn move_down(physics: &mut Physics, handle: RigidBodyHandle, z: f32) {
    let body = &mut physics.bodies[handle];
    body.set_translation(Vec3::new(0., 0., z) * SCALE, true);
}

#[test]
fn objects_first_seen_in_water_do_not_splash() {
    let mut touches = FluidTouches::default();
    let body = RigidBodyHandle::from_raw_parts(2, 0);
    assert_eq!(touches.touch(body, FluidKey::Body(body), true, 0.), None);
    assert_eq!(touches.touch(body, FluidKey::Body(body), true, 1.), None);
    assert_eq!(
        touches.touch(body, FluidKey::Body(body), false, 1.),
        Some(false),
        "lifted out"
    );
}

#[test]
fn a_falling_box_splashes_once_at_the_surface_and_ragdoll_parts_never() {
    let mut scene = pool_scene();
    let mut physics = Physics::default();
    let handle = falling_box(&mut physics);
    scene.fluid_splashes(&mut physics);
    assert!(scene.env_splashes.splashes.is_empty(), "dry above the pool");
    move_down(&mut physics, handle, 10.);
    scene.time = 0.015;
    scene.fluid_splashes(&mut physics);
    let splash = scene
        .env_splashes
        .splashes
        .last()
        .copied()
        .expect("a splash");
    let on_surface = splash.position.distance(Vec3::ZERO) < 0.1;
    assert!(
        on_surface,
        "the bounds' center on the surface: {}",
        splash.position
    );
    assert!(!splash.ripple_only && !splash.slime);
    assert_eq!(scene.env_splashes.fluid.splashes, 1);
    let immersed = &scene.env_splashes.fluid.immersed;
    assert!(matches!(&immersed[..], [i] if i.body == handle && i.surface.abs() < 0.1));
    assert!(
        (immersed[0].shape.hull.volume - 0.537).abs() < 0.01,
        "hull volume {}",
        immersed[0].shape.hull.volume
    );
    assert_eq!(scene.sounds.len(), 1);
    move_down(&mut physics, handle, -40.);
    scene.time = 0.03;
    scene.fluid_splashes(&mut physics);
    assert_eq!(scene.env_splashes.fluid.splashes, 1, "once while inside");

    let mut scene = pool_scene();
    let mut physics = Physics::default();
    let handle = falling_box(&mut physics);
    physics
        .world_sides
        .ragdoll_bodies
        .insert(handle, (1, false));
    move_down(&mut physics, handle, 10.);
    scene.fluid_splashes(&mut physics);
    assert!(
        scene.env_splashes.splashes.is_empty(),
        "ragdoll parts make none"
    );
}
