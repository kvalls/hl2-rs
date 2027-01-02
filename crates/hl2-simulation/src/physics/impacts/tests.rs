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
fn a_narrow_gap_widens_slowly_after_the_impact() {
    // It meets the floor a quarter of a unit too low and then gains what it lacks at 1/s.
    let mut physics = floor((0.8, 0.));
    let start = (Vec3::Z * 10., Vec3::ZERO);
    let body = object(&mut physics, (0, 5.), (ball(8.), (0.8, 0.)), start);
    while physics.collisions.is_empty() {
        physics.tick(DT);
    }
    let mut gap = |ticks: usize| {
        (0..ticks).for_each(|_| physics.tick(DT));
        height(&physics, body) - 8.
    };
    let gaps: [f32; 4] = [gap(4), gap(10), gap(10), gap(60)];
    assert!((0.25..0.34).contains(&gaps[0]), "{gaps:?}");
    assert!(gaps.is_sorted() && gaps[3] < 0.5, "{gaps:?}");
    assert!((0.02..0.06).contains(&(gaps[2] - gaps[0])), "{gaps:?}");
}

#[test]
fn a_corner_that_lands_later_is_an_impact_of_its_own() {
    let mut physics = floor((0.8, 0.25));
    let start = (Vec3::Z * 20., Vec3::ZERO);
    let body = object(&mut physics, (0, 20.), (cube(8.), (0.8, 0.25)), start);
    let lean = glam::Quat::from_rotation_y(6f32.to_radians());
    physics.bodies[body].set_rotation(lean, true);
    let mut hits = Vec::new();
    for _ in 0..40 {
        physics.tick(DT);
        let met = physics.collisions.iter().map(|c| c.position.x);
        hits.extend(met);
    }
    // The edge at +x is the lower one.
    let first = hits.iter().position(|x| *x > 4.);
    let second = hits.iter().position(|x| *x < -4.);
    assert!(first.is_some() && second > first, "{hits:?}");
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
fn a_box_rests_on_a_slope_that_is_not_too_steep() {
    // Friction 0.64 holds it on a slope of 20 degrees (0.36) and not on one of 40 (0.84).
    for (degrees, holds) in [(20f32, true), (40., false)] {
        let mut physics = Physics::new(&World::default());
        physics.air_density = 0.;
        let tilt = Quat::from_rotation_y(degrees.to_radians());
        let shape = SharedShape::cuboid(500. * SCALE, 500. * SCALE, 10. * SCALE);
        let pose = Pose::from_parts(tilt * (Vec3::Z * -10. * SCALE), tilt);
        physics
            .colliders
            .insert(solid(shape, (0.8, 0.2)).position(pose));
        let start = (tilt * (Vec3::Z * 8.5), Vec3::ZERO);
        let body = object(&mut physics, (0, 20.), (cube(8.), (0.8, 0.2)), start);
        let turned = Pose::from_parts(physics.bodies[body].translation(), tilt);
        physics.bodies[body].set_position(turned, true);
        for _ in 0..200 {
            physics.tick(DT);
        }
        let way = physics.bodies[body].translation().distance(start.0 * SCALE) / SCALE;
        assert_eq!(way < 0.5, holds, "{degrees} degrees: {way}");
        assert_eq!(physics.bodies[body].is_sleeping(), holds, "{degrees}");
    }
}

#[test]
fn friction_pulls_a_box_back_over_the_last_of_its_slide() {
    let mut physics = floor((0.8, 0.2));
    let start = (Vec3::Z * 8.5, Vec3::ZERO);
    let body = object(&mut physics, (0, 20.), (cube(8.), (0.8, 0.2)), start);
    for _ in 0..20 {
        physics.tick(DT);
    }
    physics.bodies[body].set_linvel(Vec3::X * 20. * SCALE, true);
    let mut farthest = 0f32;
    for _ in 0..60 {
        physics.tick(DT);
        farthest = farthest.max(physics.bodies[body].translation().x / SCALE);
    }
    let rests = physics.bodies[body].translation().x / SCALE;
    // The installed game pulled a bottle back by 0.9 units after it had slid on a drum.
    assert!((0.2..0.6).contains(&farthest), "{farthest}");
    assert!(
        (0.2..0.5).contains(&(farthest - rests)),
        "{farthest} {rests}"
    );
    assert!(physics.bodies[body].is_sleeping());
}

#[test]
fn what_starts_inside_something_else_is_pushed_out_of_it() {
    // A light box 6 units deep in a heavy one: four times gravity's speed for it in every step.
    let mut physics = floor((0.8, 0.2));
    let boxes = [(0, 30., 0.), (1, 10., 10.)].map(|(id, mass, x)| {
        let start = (Vec3::new(x, 0., 8.5), Vec3::ZERO);
        object(&mut physics, (id, mass), (cube(8.), (0.8, 0.2)), start)
    });
    physics.tick(DT);
    let [heavy, light] = boxes.map(|body| speed(&physics, body).x);
    assert!((light - 36.).abs() < 1., "{light}");
    assert!((heavy + 12.).abs() < 1., "{heavy}");
    for _ in 0..200 {
        physics.tick(DT);
    }
    let [heavy, light] = boxes.map(|body| physics.bodies[body].translation().x / SCALE);
    assert!(light - heavy > 16.4, "{heavy} {light}");
    assert!(boxes.iter().all(|body| physics.bodies[*body].is_sleeping()));
}

#[test]
fn two_objects_that_cannot_part_go_to_sleep() {
    // Both in a pit that is narrower than the two.
    let mut physics = floor((0.8, 0.2));
    for x in [-1., 1.] {
        let wall = SharedShape::cuboid(10. * SCALE, 50. * SCALE, 50. * SCALE);
        let wall = solid(wall, (0.8, 0.2)).translation(Vec3::new(x * 23., 0., 50.) * SCALE);
        physics.colliders.insert(wall);
    }
    let boxes = [(0, -4.), (1, 4.)].map(|(id, x)| {
        let start = (Vec3::new(x, 0., 8.5), Vec3::ZERO);
        object(&mut physics, (id, 10.), (cube(8.), (0.8, 0.2)), start)
    });
    let asleep = |physics: &Physics| boxes.iter().all(|b| physics.bodies[*b].is_sleeping());
    for _ in 0..190 {
        physics.tick(DT);
        assert!(!asleep(&physics));
    }
    for _ in 0..60 {
        physics.tick(DT);
    }
    assert!(asleep(&physics));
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
        // Each lies between a quarter and half a unit above the one below.
        let place = physics.bodies[body].translation() / SCALE;
        let [low, high] = [16.25, 16.5].map(|step| step * (level + 1) as f32 - 8.);
        assert!((low..high + 0.05).contains(&place.z), "{level}: {place}");
        // What was hit may shift, by less than half its width.
        assert!(place.truncate().length() < 5., "{level}: {place}");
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
        let mut hit: Option<(PhysicsCollision, f32)> = None;
        for _ in 0..60 {
            physics.tick(DT);
            let first = physics.resolved_collisions.first().cloned();
            hit = hit.or(first.map(|first| (first, speed(&physics, body).x)));
            let x = physics.bodies[body].translation().x / SCALE;
            assert!(x < 100., "{velocity} {spin}: at {x}");
        }
        let (hit, after) = hit.expect("it meets the wall");
        assert!(hit.speed > velocity * 0.8, "{velocity} {spin}: {hit:?}");
        assert!(after < 0., "{velocity} {spin}: {after} after {hit:?}");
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

/// A prop that `prop_physics_create` dropped upright on the tiles of d1_trainstation_02 in the
/// retail game.
struct Dropped {
    model: &'static str,
    /// Of its origin above the floor.
    start: f32,
    /// Ticks after the landing, the origin's height and how far it leans over (degrees).
    seen: [(usize, f32, f32); 3],
}

const DROPPED: [Dropped; 3] = [
    Dropped {
        model: "models/props_junk/popcan01a.mdl",
        start: 120.47,
        seen: [(1, 5.375, 21.6), (5, 8.09, 67.7), (9, 8.62, 113.8)],
    },
    Dropped {
        model: "models/props_c17/oildrum001.mdl",
        start: 116.34,
        seen: [(1, 2.06, 5.7), (8, 8.41, 29.2), (16, 11.91, 55.8)],
    },
    Dropped {
        model: "models/props_junk/wood_crate001a.mdl",
        start: 123.94,
        seen: [(1, 21.16, 0.6), (5, 22.34, 2.9), (9, 21.53, 2.8)],
    },
];

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_props_that_land_upright_tip_over_as_in_the_retail_game() {
    let vfs = source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
    for Dropped { model, start, seen } in DROPPED {
        let mut world = World {
            surface_materials: source_assets::surfaceprops::read(&vfs).unwrap(),
            ..Default::default()
        };
        source_assets::models::append_model_physics(&mut world, &vfs, model).unwrap();
        // Tiles, and air.
        let mut physics = floor((0.8, 0.3));
        physics.air_density = crate::drag::AIR_DENSITY;
        let (key, start) = (format!("{model}#0"), Vec3::Z * start);
        let (still, upright) = (Vec3::ZERO, glam::Quat::IDENTITY);
        let body = physics.add_prop_body(&world, &key, still, start, upright, still, still);
        while physics.resolved_collisions.is_empty() {
            physics.tick(DT);
        }
        let mut row = 0;
        for (at, height, lean) in seen {
            while row < at {
                physics.tick(DT);
                row += 1;
            }
            let pose = physics.bodies[body].position();
            let up = (pose.rotation * Vec3::Z).z.clamp(-1., 1.);
            let own = (pose.translation.z / SCALE, up.acos().to_degrees());
            println!("{model} after {at} ticks: {own:?}, retail {height} {lean}");
            assert!((own.0 - height).abs() < 0.6, "{model} {at}: {own:?}");
            assert!((own.1 - lean).abs() < 5., "{model} {at}: {own:?}");
        }
    }
}

/// Loose things of the first map that start above or inside each other: where each starts, where it
/// lies in a recording of the retail game after five seconds, and how near ours has to be.
const LOOSE: [(&str, [f32; 3], [f32; 3], f32); 5] = [
    // Slides from a luggage cart, over an edge and on along the floor.
    (
        "suitcase",
        [-3630.98, 140.43, -3.31],
        [-3552.25, 159.16, -25.47],
        15.,
    ),
    // Two crates part.
    (
        "crate",
        [-3314.9, 140.36, -11.],
        [-3304.69, 141.63, -11.53],
        2.,
    ),
    (
        "crate",
        [-3377., 135., -11.],
        [-3380.06, 133.88, -11.56],
        1.,
    ),
    ("crate", [-3661., -98., 30.], [-3661.13, -98.06, 28.66], 1.),
    // Stands still on its base.
    (
        "oildrum",
        [-3200., -104., -63.],
        [-3200.13, -103.97, -64.13],
        0.5,
    ),
];

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_loose_things_come_to_rest_where_they_do_in_the_retail_game() {
    let world = crate::physics::tests::owned_map("d1_trainstation_01");
    let mut physics = Physics::new(&world);
    for _ in 0..330 {
        physics.tick(DT);
    }
    for (model, start, retail, near) in LOOSE {
        let (start, retail) = (Vec3::from(start), Vec3::from(retail));
        let is_it = |e: &modkit_core::Entity| {
            e.origin().distance(start) < 0.1
                && e.get("model")
                    .is_some_and(|m| m.to_lowercase().contains(model))
        };
        let id = world
            .entities
            .iter()
            .position(is_it)
            .unwrap_or_else(|| panic!("{model} {start}"));
        let body = &physics.bodies[physics.dynamic[&id]];
        let place = body.translation() / SCALE;
        println!("{model} {id}: {place}, retail {retail}");
        assert!(place.distance(retail) < near, "{model} {id}: {place}");
        assert!(body.is_sleeping(), "{model} {id}");
    }
}
