use super::*;
use crate::physics::PhysicsCollision;
use modkit_core::World;
use rapier3d::prelude::{
    ActiveHooks, CoefficientCombineRule, ColliderBuilder, RigidBodyBuilder, SharedShape,
};

const DT: f32 = 0.015;

/// Friction and elasticity of a surface.
type Surface = (f32, f32);

fn solid(shape: SharedShape, (friction, elasticity): Surface) -> ColliderBuilder {
    ColliderBuilder::new(shape)
        .friction(friction)
        .restitution(elasticity)
        .friction_combine_rule(CoefficientCombineRule::Multiply)
        .restitution_combine_rule(CoefficientCombineRule::Multiply)
}

/// A map with nothing but a floor at height 0, and no air.
fn floor(surface: Surface) -> Physics {
    let mut physics = Physics::new(&World::default());
    physics.air_density = 0.;
    let shape = SharedShape::cuboid(500. * SCALE, 500. * SCALE, 10. * SCALE);
    let floor = solid(shape, surface).translation(Vec3::Z * -10. * SCALE);
    physics.colliders.insert(floor);
    physics
}

/// An object as props are made: with its margin and the contact hook.
fn object(
    physics: &mut Physics,
    (id, mass): (usize, f32),
    (shape, surface): (SharedShape, Surface),
    (place, velocity): (Vec3, Vec3),
) -> RigidBodyHandle {
    let body = RigidBodyBuilder::dynamic()
        .translation(place * SCALE)
        .linvel(velocity * SCALE);
    let body = physics.bodies.insert(body);
    let collider = solid(shape, surface)
        .mass(mass)
        .contact_skin(RESTS)
        .active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS)
        .user_data(id as u128 + 1);
    let bodies = &mut physics.bodies;
    physics.colliders.insert_with_parent(collider, body, bodies);
    physics.ccd_gated.insert(body, 0.);
    body
}

fn ball(radius: f32) -> SharedShape {
    SharedShape::ball(radius * SCALE)
}

fn cube(half: f32) -> SharedShape {
    SharedShape::cuboid(half * SCALE, half * SCALE, half * SCALE)
}

fn height(physics: &Physics, body: RigidBodyHandle) -> f32 {
    physics.bodies[body].translation().z / SCALE
}

fn speed(physics: &Physics, body: RigidBodyHandle) -> Vec3 {
    physics.bodies[body].linvel() / SCALE
}

#[test]
fn a_fall_rises_again_by_the_share_that_the_materials_give() {
    // A can (0.99) on concrete (0.2), and wood (0.1) on it: straight hits on something fixed
    // leave with a fifth of the speed at least.
    for (elasticity, share) in [(0.99, 0.198), (0.1, 0.04)] {
        let mut physics = floor((0.8, 0.2));
        let start = (Vec3::Z * 72., Vec3::ZERO);
        let body = object(&mut physics, (0, 5.), (ball(8.), (0.8, elasticity)), start);
        let mut heights = Vec::new();
        for _ in 0..80 {
            physics.tick(DT);
            heights.push(height(&physics, body) - 8.5);
        }
        let lowest = heights.iter().position(|h| *h < 1.).expect("it lands");
        let highest = heights[lowest..].iter().copied().fold(0., f32::max);
        let wanted = 64. * share;
        assert!(
            (highest - wanted).abs() < 0.1 + 0.05 * wanted,
            "{elasticity}: {highest} instead of {wanted}"
        );
    }
}

#[test]
fn an_impact_tells_what_it_did_and_when() {
    let mut physics = floor((0.8, 0.2));
    let start = (Vec3::Z * 20., Vec3::new(50., 0., -300.));
    let body = object(&mut physics, (3, 5.), (ball(8.), (0., 0.45)), start);
    for _ in 0..10 {
        physics.tick(DT);
        if physics.collisions.is_empty() {
            continue;
        }
        let [event] = &physics.resolved_collisions[..] else {
            panic!("{:?}", physics.resolved_collisions);
        };
        assert_eq!(physics.collisions.len(), 1);
        let side = usize::from(event.entities[1] == Some(3));
        assert_eq!(event.entities[side], Some(3));
        let [pre, post] = [event.pre_velocities[side], event.post_velocities[side]];
        assert!(
            (event.speed + pre.z).abs() < 0.1 && pre.z < -300.,
            "{event:?}"
        );
        assert!((post.z + pre.z * 0.3).abs() < 1., "{event:?}");
        assert!((post.x - 50.).abs() < 0.1, "no friction: {event:?}");
        assert!(speed(&physics, body).distance(post) < 0.1, "{event:?}");
        assert!(event.position.z.abs() < 0.3, "{event:?}");
        assert_eq!(event.masses[1 - side], 0.);
        return;
    }
    panic!("no impact");
}

#[test]
fn what_falls_comes_to_rest_and_sleeps() {
    for shape in [cube(8.), SharedShape::cuboid(0.4, 0.1, 0.25)] {
        let mut physics = floor((0.8, 0.25));
        let start = (Vec3::Z * 60., Vec3::new(40., 10., 0.));
        let body = object(&mut physics, (0, 20.), (shape, (0.8, 0.25)), start);
        physics.bodies[body].set_angvel(Vec3::new(2., 3., 1.), true);
        let mut told = 0;
        for tick in 0..600 {
            physics.tick(DT);
            told += usize::from(tick > 300 && !physics.collisions.is_empty());
        }
        let left = &physics.bodies[body];
        assert!(
            left.is_sleeping(),
            "{:?} {:?}",
            left.linvel(),
            left.angvel()
        );
        assert_eq!(told, 0, "it lies still without a sound");
    }
}

#[test]
fn a_stack_stays_up_when_something_drops_on_it() {
    let mut physics = floor((0.8, 0.25));
    let mut boxes = Vec::new();
    for level in 0..4 {
        let start = (Vec3::Z * (8.5 + 16.5 * level as f32), Vec3::ZERO);
        let shape = (cube(8.), (0.8, 0.1));
        boxes.push(object(&mut physics, (level, 20.), shape, start));
    }
    for _ in 0..100 {
        physics.tick(DT);
    }
    let start = (Vec3::Z * 110., Vec3::ZERO);
    let last = object(&mut physics, (4, 20.), (cube(8.), (0.8, 0.1)), start);
    for _ in 0..400 {
        physics.tick(DT);
    }
    boxes.push(last);
    for (level, body) in boxes.into_iter().enumerate() {
        let place = physics.bodies[body].translation() / SCALE;
        let wanted = 8.5 + 16.5 * level as f32;
        assert!((place.z - wanted).abs() < 0.5, "{level}: {place}");
        assert!(place.truncate().length() < 1., "{level}: {place}");
    }
}

#[test]
fn a_thrown_box_does_not_pass_a_thin_wall() {
    for (velocity, spin) in [(300., 0.), (900., 20.), (1900., 40.)] {
        let mut physics = floor((0.8, 0.25));
        let wall = SharedShape::cuboid(0.5 * SCALE, 200. * SCALE, 200. * SCALE);
        let wall = solid(wall, (0.8, 0.25)).translation(Vec3::X * 100. * SCALE);
        physics.colliders.insert(wall);
        let start = (Vec3::new(0., 0., 60.), Vec3::X * velocity);
        let body = object(&mut physics, (0, 10.), (cube(6.), (0.8, 0.25)), start);
        physics.bodies[body].set_angvel(Vec3::new(1., 2., 0.5) * spin, true);
        let mut hit: Option<PhysicsCollision> = None;
        for _ in 0..60 {
            physics.tick(DT);
            hit = hit.or(physics.resolved_collisions.first().cloned());
            let x = physics.bodies[body].translation().x / SCALE;
            assert!(x < 100., "{velocity} {spin}: at {x}");
        }
        let hit = hit.expect("it meets the wall");
        assert!(hit.speed > velocity * 0.8, "{velocity} {spin}: {hit:?}");
        assert!(speed(&physics, body).x < 0., "{velocity} {spin}");
    }
}

#[test]
fn a_ball_hands_its_speed_on_to_one_that_waits() {
    let mut physics = floor((0., 0.25));
    let shape = || (ball(8.), (0., 1.));
    let first = (Vec3::new(-60., 0., 8.5), Vec3::X * 200.);
    let first = object(&mut physics, (0, 10.), shape(), first);
    let second = (Vec3::Z * 8.5, Vec3::ZERO);
    let second = object(&mut physics, (1, 10.), shape(), second);
    for _ in 0..40 {
        physics.tick(DT);
    }
    let [first, second] = [first, second].map(|body| speed(&physics, body).x);
    assert!(
        first.abs() < 4. && (second - 200.).abs() < 4.,
        "{first} {second}"
    );
}
