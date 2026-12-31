use super::super::tests::{floor, free_box, place, standing_at, tick, walk};
use super::*;
use modkit_core::movement::{Input, TICK};
use rapier3d::prelude::ActiveHooks;

/// Which share of the walk a cube of `half` and `mass` takes, for a player who starts `behind` its
/// middle, over the ticks in which he walks faster than 60 units/s and stands within `off` of it.
fn share(half: f32, mass: f32, behind: f32, off: std::ops::Range<f32>) -> f32 {
    let mut physics = floor();
    let at = Vec3::new(0., 0., half + 0.5);
    let body = free_box(&mut physics, Vec3::splat(half), mass, at);
    // As on every prop of the game.
    let collider = physics.bodies[body].colliders()[0];
    physics.colliders[collider].set_active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
    for _ in 0..60 {
        physics.tick(TICK);
    }
    let top = place(&physics, body).z + half + 0.5;
    let mut player = standing_at(Vec3::new(-behind, 0., top));
    for _ in 0..40 {
        tick(&mut physics, &mut player, Input::default());
    }
    let (mut walked, mut carried) = (0., 0.);
    for _ in 0..14 {
        let before = (player.feet.x, place(&physics, body).x);
        tick(&mut physics, &mut player, walk(0.));
        let after = (player.feet.x, place(&physics, body).x);
        let (step, went) = (after.0 - before.0, after.1 - before.1);
        if step > 60. * TICK && off.contains(&(before.0 - before.1).abs()) {
            walked += step;
            carried += went;
        }
    }
    assert!(walked > 2., "walked {walked} of the way there");
    carried / walked
}

#[test]
fn a_light_box_goes_along_under_a_walking_player() {
    // A cube is moved by 0.4 of a pull at its top, the rest turns it. Installed game: 0.41 of the
    // walk while the player is over the middle of a cardboard box, nothing ten units off it.
    let middle = share(16., 3., 8., 0. ..4.);
    assert!((0.33..0.47).contains(&middle), "over the middle {middle}");
    let edge = share(16., 3., -8., 10. ..16.);
    assert!(edge.abs() < 0.06, "near its edge {edge}");
}

#[test]
fn a_heavy_crate_goes_along_no_faster_than_the_feet_can_pull_it() {
    // Installed game: a 40 kg crate went along at up to 16 units/s.
    let share = share(20., 40., 8., 0. ..4.);
    assert!((0.05..0.25).contains(&share), "{share}");
}

#[test]
fn only_what_the_feet_stand_on_is_carried() {
    let handle = |n| RigidBodyHandle::from_raw_parts(n, 0);
    let collider = |n| ColliderHandle::from_raw_parts(n, 0);
    let side = ShadowSide {
        colliders: vec![collider(9)],
        carried: Some((handle(1), Vec3::X)),
        ..Default::default()
    };
    let pull = |colliders: [u32; 2], bodies: [Option<u32>; 2]| {
        side.pull(colliders.map(collider), bodies.map(|b| b.map(handle)))
    };
    assert_eq!(pull([1, 2], [None, Some(1)]), Some(Vec3::X));
    assert_eq!(pull([2, 1], [Some(1), None]), Some(-Vec3::X));
    assert_eq!(pull([1, 2], [None, Some(2)]), None);
    assert_eq!(pull([9, 2], [Some(3), Some(1)]), None, "the feet");
}
