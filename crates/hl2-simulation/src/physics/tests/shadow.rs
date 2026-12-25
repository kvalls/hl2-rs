//! Player physics shadow sleep and wake tests.

use super::super::{vector, Physics, ShadowMove, SCALE};
use super::{npc_floor_world, shadow_scene};
use glam::Vec3;
use modkit_core::movement::TICK;

fn still() -> ShadowMove {
    ShadowMove {
        old_feet: Vec3::ZERO,
        feet: Vec3::ZERO,
        velocity: Vec3::ZERO,
        swept: Vec3::ZERO,
        crouched: false,
        grounded: true,
        step_height: 0.,
        wish_velocity: Vec3::ZERO,
        held: None,
    }
}

#[test]
fn stationary_player_shadow_sleeps_and_stops_reporting_changes() {
    let mut physics = Physics::new(&npc_floor_world());
    for _ in 0..200 {
        physics.update_player_shadow(&still(), TICK);
        physics.tick(TICK);
    }
    let (shadow, _) = physics.player_shadow.expect("player shadow created");
    assert!(
        physics.bodies[shadow].is_sleeping(),
        "stationary player shadow should fall asleep"
    );
    assert_eq!(physics.awake_bodies(), 0);
    let settled = physics.bodies[shadow].translation();
    physics.update_player_shadow(&still(), TICK);
    physics.tick(TICK);
    assert!(
        physics.bodies[shadow].is_sleeping(),
        "stationary player shadow should stay asleep across stationary updates"
    );
    assert_eq!(physics.awake_bodies(), 0);
    assert_eq!(physics.bodies[shadow].translation(), settled);
}

#[test]
fn sleeping_player_shadow_wakes_on_move_and_on_prop_impact() {
    let mut physics = Physics::new(&npc_floor_world());
    for _ in 0..200 {
        physics.update_player_shadow(&still(), TICK);
        physics.tick(TICK);
    }
    let (shadow, _) = physics.player_shadow.expect("player shadow created");
    assert!(physics.bodies[shadow].is_sleeping());

    // Zero-velocity update preserves the stationary position and keeps the body asleep.
    physics.update_player_shadow(&still(), TICK);
    assert!(physics.bodies[shadow].is_sleeping());
    let pos = physics.bodies[shadow].translation() / SCALE;
    assert!(
        (Vec3::new(pos.x, pos.y, pos.z) - Vec3::new(0., 0., 36.)).length() < 1e-3,
        "unexpected shadow drift: {pos:?}"
    );

    // Moving the player wakes the shadow and drives it to the new position.
    let moved_feet = Vec3::new(3., 0., 0.);
    physics.update_player_shadow(
        &ShadowMove {
            feet: moved_feet,
            wish_velocity: Vec3::new(200., 0., 0.),
            ..still()
        },
        TICK,
    );
    assert!(!physics.bodies[shadow].is_sleeping());
    physics.tick(TICK);
    let after_move = physics.bodies[shadow].translation().x / SCALE;
    assert!(
        after_move > 1.,
        "player shadow did not follow moved feet: x={after_move}"
    );

    // A stationary sleeping shadow wakes and blocks an incoming prop on impact.
    let (mut physics, prop) = shadow_scene(10., true, 8.);
    for _ in 0..200 {
        physics.update_player_shadow(&still(), TICK);
        physics.tick(TICK);
    }
    let (shadow, _) = physics.player_shadow.expect("player shadow created");
    assert!(physics.bodies[shadow].is_sleeping());

    physics.bodies[prop].set_linvel(vector(Vec3::new(-400., 0., 0.)), true);
    let mut woke = false;
    for _ in 0..20 {
        physics.update_player_shadow(&still(), TICK);
        physics.tick(TICK);
        if !physics.bodies[shadow].is_sleeping() {
            woke = true;
        }
    }
    assert!(woke, "prop impact should wake the sleeping player shadow");
    let prop_x = physics.bodies[prop].translation().x / SCALE;
    assert!(
        prop_x > 10.,
        "woken shadow should block the prop instead of letting it tunnel: x={prop_x}"
    );
}

/// A standing player held at `feet` who walks toward +x.
fn walking(feet: Vec3, speed: f32, held: Option<usize>) -> ShadowMove {
    ShadowMove {
        old_feet: feet,
        feet,
        velocity: Vec3::ZERO,
        swept: Vec3::new(speed, 0., 0.),
        crouched: false,
        grounded: true,
        step_height: 0.,
        wish_velocity: Vec3::new(speed, 0., 0.),
        held,
    }
}
#[test]
fn player_shadow_shoves_light_props_but_not_heavy_ones() {
    for (mass, moves) in [(20., true), (500., false)] {
        let (mut physics, body) = shadow_scene(mass, true, 8.);
        // The player stands against the box (hull edge x 16, box edge x 32) and
        // keeps walking into it; movement leaves the feet where they are.
        let feet = Vec3::new(15.9, 0., 0.);
        for _ in 0..40 {
            physics.update_player_shadow(&walking(feet, 190., None), TICK);
            physics.tick(TICK);
        }
        let x = physics.bodies[body].translation().x * 39.37;
        assert_eq!(x > 41., moves, "{mass} kg box at x {x}");
        // The shadow follows the player and never wanders into the world.
        let (shadow, _) = physics.player_shadow.unwrap();
        let s = physics.bodies[shadow].translation() * 39.37;
        assert!((s.z - 36.).abs() < 1. && s.x < 20., "{s:?}");
    }
}
#[test]
fn player_shadow_does_not_push_the_held_object_or_sink_the_prop_it_stands_on() {
    let (mut physics, body) = shadow_scene(20., true, 8.);
    physics.dynamic.insert(7, body);
    let feet = Vec3::new(15.9, 0., 0.);
    for _ in 0..40 {
        physics.update_player_shadow(&walking(feet, 190., Some(7)), TICK);
        physics.tick(TICK);
    }
    assert!(physics.bodies[body].translation().x * 39.37 < 40.5);
    // Landing on and standing on a light box on the floor: the shadow neither rams
    // it into the floor nor lifts it into the player's hull (owner report: stuck on
    // top of props). Feet fall onto the box top (z 16) and stay there.
    let (mut physics, body) = shadow_scene(5., true, 8.);
    for tick in 0..80 {
        let z = (40. - tick as f32 * 6.).max(16.);
        let feet = Vec3::new(40., 0., z);
        let old = Vec3::new(40., 0., (46. - tick as f32 * 6.).max(16.));
        let standing = ShadowMove {
            old_feet: old,
            grounded: z <= 16.,
            ..walking(feet, 0., None)
        };
        physics.update_player_shadow(&standing, TICK);
        physics.tick(TICK);
    }
    let z = physics.bodies[body].translation().z * 39.37;
    assert!((z - 8.).abs() < 0.2, "box sank or rose to z {z}");
    let feet = Vec3::new(40., 0., 16.);
    assert!(
        physics.hull_contacts(feet, 72.).iter().all(|c| c.2 < 0.05),
        "{:?}",
        physics.hull_contacts(feet, 72.)
    );
}

#[test]
fn player_shadow_ccd_stays_off_at_walk_speed_and_enables_when_fast() {
    let mut physics = Physics::new(&npc_floor_world());
    physics.update_player_shadow(
        &ShadowMove {
            old_feet: Vec3::ZERO,
            feet: Vec3::new(3., 0., 0.),
            velocity: Vec3::new(190., 0., 0.),
            swept: Vec3::new(190., 0., 0.),
            crouched: false,
            grounded: true,
            step_height: 0.,
            wish_velocity: Vec3::new(190., 0., 0.),
            held: None,
        },
        0.015,
    );
    let (handle, _) = physics.player_shadow.expect("player shadow created");
    physics.tick(0.015);
    assert!(
        !physics.bodies[handle].is_ccd_enabled(),
        "normal walk speed should not enable CCD and force per-tick QBVH rebuilds"
    );
    physics.bodies[handle].set_linvel(Vec3::new(4000. * SCALE, 0., 0.), true);
    physics.tick(0.015);
    assert!(
        physics.bodies[handle].is_ccd_enabled(),
        "extreme velocity (> hull thickness per tick) should still enable CCD"
    );
}
