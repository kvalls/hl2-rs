use super::*;
use modkit_core::World;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

const DT: f32 = 0.015;

/// A floor at height 0 with friction, and boxes (kg, half size, position, velocity; units).
fn boxes(friction: f32, list: &[(f32, Vec3, Vec3, Vec3)]) -> (Physics, Vec<RigidBodyHandle>) {
    let world = World::default();
    let mut physics = Physics::new(&world);
    physics.colliders.insert(
        ColliderBuilder::cuboid(500. * SCALE, 500. * SCALE, 10. * SCALE)
            .translation(Vec3::Z * -10. * SCALE)
            .friction(friction),
    );
    let handles = list
        .iter()
        .enumerate()
        .map(|(i, &(mass, half, position, velocity))| {
            let body = physics.bodies.insert(
                RigidBodyBuilder::dynamic()
                    .translation(position * SCALE)
                    .linvel(velocity * SCALE),
            );
            // Two colliders side by side, as a prop of several convex pieces has.
            for x in [-0.5, 0.5] {
                let half = half * SCALE;
                physics.colliders.insert_with_parent(
                    ColliderBuilder::cuboid(half.x / 2., half.y, half.z)
                        .translation(Vec3::X * half.x * x)
                        .mass(mass / 2.)
                        .friction(friction)
                        .user_data(i as u128 + 1),
                    body,
                    &mut physics.bodies,
                );
            }
            body
        })
        .collect();
    (physics, handles)
}
/// Steps until an event between two sides (None is the world) is resolved; how many there were.
fn first_impact(physics: &mut Physics, sides: [Option<usize>; 2]) -> (PhysicsCollision, usize) {
    for _ in 0..200 {
        physics.tick(DT);
        let of = |e: &&PhysicsCollision| {
            e.entities == sides || (e.entities[0] == sides[1] && e.entities[1] == sides[0])
        };
        let events: Vec<_> = physics.resolved_collisions.iter().filter(of).collect();
        if let Some(event) = events.first() {
            return ((*event).clone(), events.len());
        }
    }
    panic!("no impact between {sides:?}");
}

#[test]
fn a_flat_landing_is_one_impact_that_takes_the_whole_fall() {
    let (mut physics, bodies) = boxes(
        0.5,
        &[(10., Vec3::splat(8.), Vec3::Z * 9.5, Vec3::Z * -200.)],
    );
    let (event, count) = first_impact(&mut physics, [Some(0), None]);
    assert_eq!(count, 1, "both pieces land in one impact");
    let side = usize::from(event.entities[0].is_none());
    assert!(event.pre_velocities[side].z < -190., "{event:?}");
    let left = physics.bodies[bodies[0]].linvel() / SCALE;
    // What the impact left is what the body has, but for the step's gravity.
    let apart = event.post_velocities[side] - left;
    assert!(apart.length() < 12., "{event:?} left with {left}");
}

#[test]
fn a_glancing_impact_counts_its_friction() {
    let start = (
        10.,
        Vec3::splat(8.),
        Vec3::Z * 9.5,
        Vec3::new(200., 0., -200.),
    );
    let lost = |friction: f32| {
        let (mut physics, _) = boxes(friction, &[start]);
        let event = first_impact(&mut physics, [Some(0), None]).0;
        let side = usize::from(event.entities[0].is_none());
        event.pre_velocities[side].x - event.post_velocities[side].x
    };
    assert!(lost(0.).abs() < 5., "{}", lost(0.));
    assert!(lost(0.5) > 60., "{}", lost(0.5));
}

#[test]
fn a_box_hit_against_a_wall_gets_what_the_hit_alone_would_give() {
    // 85 kg meet 5 kg that stand against a wall: the wall stops both in the same step.
    let (mut physics, _) = boxes(
        0.5,
        &[
            (
                85.,
                Vec3::splat(8.),
                Vec3::new(-17., 0., 8.),
                Vec3::X * 100.,
            ),
            (5., Vec3::splat(8.), Vec3::new(0., 0., 8.), Vec3::ZERO),
        ],
    );
    physics.colliders.insert(
        ColliderBuilder::cuboid(8. * SCALE, 100. * SCALE, 100. * SCALE)
            .translation(Vec3::X * 16. * SCALE),
    );
    let (event, _) = first_impact(&mut physics, [Some(0), Some(1)]);
    let side = usize::from(event.entities[0] != Some(1));
    let speed = event.post_velocities[side].length();
    assert!((50. ..220.).contains(&speed), "{speed}: {event:?}");
}

#[test]
fn an_impact_holds_only_what_its_two_objects_gave_each_other() {
    // A crate sliding over a rough floor meets a bottle: the floor's friction is not theirs.
    let (mut physics, _) = boxes(
        1.,
        &[
            (10., Vec3::splat(8.), Vec3::new(-14., 0., 8.), Vec3::X * 80.),
            (1., Vec3::splat(4.), Vec3::new(0., 0., 4.), Vec3::ZERO),
        ],
    );
    let (event, count) = first_impact(&mut physics, [Some(0), Some(1)]);
    assert_eq!(count, 1);
    let given: Vec<Vec3> = (0..2)
        .map(|i| (event.post_velocities[i] - event.pre_velocities[i]) * event.masses[i])
        .collect();
    assert!((given[0] + given[1]).length() < 0.1, "{given:?}");
    let crate_side = usize::from(event.entities[0] != Some(0));
    let speed = |v: [Vec3; 2]| v[crate_side].length();
    let lost = speed(event.pre_velocities) - speed(event.post_velocities);
    // An eleventh of the closing speed, or twice that when the bottle bounces off.
    assert!(
        (1. ..16.).contains(&lost),
        "the crate lost {lost}: {event:?}"
    );
}
