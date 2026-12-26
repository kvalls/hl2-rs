//! A made-up car (numbers like a buggy's) on boxes of ground, without any game files.
use super::*;
use modkit_core::{Brush, Plane, World};
use rapier3d::prelude::{ColliderBuilder, MassProperties, RigidBodyBuilder};
use source_assets::vehicle_script::{
    VehicleBody, VehicleEngine, VehicleSteering, VehicleSuspension, VehicleWheel,
};

const DT: f32 = 0.015;

fn slab(mins: Vec3, maxs: Vec3) -> Brush {
    let plane = |normal: Vec3, distance| Plane { normal, distance };
    Brush {
        planes: vec![
            plane(Vec3::X, maxs.x),
            plane(Vec3::NEG_X, -mins.x),
            plane(Vec3::Y, maxs.y),
            plane(Vec3::NEG_Y, -mins.y),
            plane(Vec3::Z, maxs.z),
            plane(Vec3::NEG_Z, -mins.z),
        ],
        contents: 1,
    }
}
fn ground() -> Brush {
    // Thick: against a thin one this wide the box of a car gets no reliable contact.
    slab(
        Vec3::new(-20000., -20000., -2000.),
        Vec3::new(20000., 20000., 0.),
    )
}
fn axle(torque_factor: f32, brake_factor: f32) -> VehicleAxle {
    VehicleAxle {
        wheel: VehicleWheel {
            radius: 20.,
            mass: 100.,
            ..Default::default()
        },
        suspension: VehicleSuspension {
            spring_constant: 40.,
            spring_damping: 0.7,
            stabilizer_constant: 10.,
            spring_damping_compression: 9.,
            max_body_force: 9.,
        },
        torque_factor,
        brake_factor,
        ..Default::default()
    }
}
fn params() -> VehicleParams {
    VehicleParams {
        wheels_per_axle: 2,
        body: VehicleBody {
            mass: 1000.,
            add_gravity: 0.5,
            counter_torque_factor: 0.9,
            max_angular_velocity: 720.,
            ..Default::default()
        },
        axles: vec![axle(0.3, 0.4), axle(0.7, 0.6)],
        engine: VehicleEngine {
            horsepower: 350.,
            max_speed: 35.,
            max_reverse_speed: 14.,
            max_rpm: 4200.,
            axle_ratio: 4.56,
            gears: vec![3.2, 2.4, 1.5, 1., 0.84],
            auto_transmission: true,
            shift_up_rpm: 3800.,
            shift_down_rpm: 1600.,
            autobrake_speed_gain: 1.1,
            autobrake_speed_factor: 3.,
            boost_force: 1.5,
            boost_duration: 3.,
            boost_delay: 3.,
            boost_max_speed: 50.,
            torque_boost: true,
            ..Default::default()
        },
        steering: VehicleSteering {
            degrees_slow: 50.,
            degrees_fast: 18.,
            degrees_boost: 11.,
            exponent: 1.4,
            speed_slow: 14.,
            speed_fast: 20.,
            skid_allowed: true,
            ..Default::default()
        },
    }
}
/// A car whose origin is `height` over the ground, facing +Y.
fn car(brushes: Vec<Brush>, height: f32) -> (Physics, Car) {
    let world = World {
        brushes,
        ..Default::default()
    };
    let mut physics = Physics::new(&world);
    let body = physics.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(Vec3::Z * height * METERS)
            .gravity_scale(0.)
            .ccd_enabled(true)
            .additional_mass_properties(MassProperties::new(
                Vec3::new(0., 0., 12.) * METERS,
                1400.,
                Vec3::new(1500., 500., 1700.),
            )),
    );
    let half = Vec3::new(28., 65., 12.) * METERS;
    physics.colliders.insert_with_parent(
        ColliderBuilder::cuboid(half.x, half.y, half.z)
            .translation(Vec3::Z * 26. * METERS)
            .density(0.),
        body,
        &mut physics.bodies,
    );
    physics.bodies[body].recompute_mass_properties_from_colliders(&physics.colliders);
    let wheel = |x: f32, y: f32| Wheel {
        anchor: Vec3::new(x, y, 10.),
        travel: 16.,
        ..Default::default()
    };
    let wheels = vec![
        wheel(-35., 55.),
        wheel(35., 55.),
        wheel(-35., -55.),
        wheel(35., -55.),
    ];
    let tires = vec![TireFriction([1.2, 0.9, 0.5]); 2];
    let car = Car::new(body, params(), 1000., wheels, tires);
    (physics, car)
}
fn run(physics: &mut Physics, car: &mut Car, controls: Controls, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        car.update(physics, &controls, DT, true);
        physics.tick(DT);
    }
}
fn position(physics: &Physics, car: &Car) -> Vec3 {
    physics.bodies[car.body].translation() / METERS
}

#[test]
fn a_dropped_car_settles_on_its_springs() {
    let (mut physics, mut car) = car(vec![ground()], 40.);
    run(&mut physics, &mut car, Controls::default(), 6.);
    let body = &physics.bodies[car.body];
    assert!(body.linvel().length() < 0.02, "moves at {}", body.linvel());
    assert_eq!(car.operating.wheels_in_contact, 4);
    // Weight and a half of the body on four springs of 40 N/m per kg.
    let lift = 1.5 * GRAVITY / 4. / 40. / METERS;
    for wheel in &car.wheels {
        assert!((wheel.lift - lift).abs() < 0.3, "{} of {lift}", wheel.lift);
    }
    // The wheels stand on the ground: 20 of radius less 10 of their height and the spring's.
    let height = position(&physics, &car).z;
    assert!((height - (10. - lift)).abs() < 0.4, "{height}");
}
#[test]
fn full_throttle_reaches_the_scripts_top_speed_and_boost_goes_past_it() {
    let (mut physics, mut car) = car(vec![ground()], 5.);
    run(&mut physics, &mut car, Controls::default(), 1.);
    let gas = Controls {
        throttle: 1.,
        ..Default::default()
    };
    run(&mut physics, &mut car, gas, 1.);
    let early = car.operating.speed;
    assert!(early > 150. && early < 620., "{early} after a second");
    // From the top speed on a tenth of the throttle is left.
    let top = car.max_speed(false);
    let mut seconds = 1;
    while car.operating.speed < top && seconds < 10 {
        run(&mut physics, &mut car, gas, 1.);
        seconds += 1;
    }
    let speed = car.operating.speed;
    assert!(speed >= top && speed < top * 1.2, "{speed} of {top}");
    run(&mut physics, &mut car, gas, 1.);
    let gain = car.operating.speed - speed;
    assert!(gain > 0. && gain < early * 0.1, "{gain}");
    assert!(car.operating.gear > 0 && car.operating.engine_rpm < 4200.);
    let boost = Controls { boost: 1., ..gas };
    run(&mut physics, &mut car, boost, 2.5);
    assert!(car.is_boosting() && car.operating.boost_time_left < 100);
    assert!(car.operating.speed > top * 1.15, "{}", car.operating.speed);
    assert!(car.operating.speed < car.max_speed(true) * 1.2);
    // The way is straight.
    assert!(position(&physics, &car).x.abs() < 20.);
}
#[test]
fn the_brake_stops_the_car_and_reverse_is_slower() {
    let (mut physics, mut car) = car(vec![ground()], 5.);
    let gas = |throttle| Controls {
        throttle,
        ..Default::default()
    };
    run(&mut physics, &mut car, gas(1.), 6.);
    let (from, speed) = (position(&physics, &car).y, car.operating.speed);
    let brake = Controls {
        brake: 1.,
        ..Default::default()
    };
    run(&mut physics, &mut car, brake, 3.);
    assert!(car.operating.speed.abs() < 3., "{}", car.operating.speed);
    // At one g of brakes, if the tires hold: v^2 / 2g.
    let way = position(&physics, &car).y - from;
    let least = speed * speed / 1200.;
    assert!(way > least * 0.8 && way < least * 2., "{way} of {least}");
    run(&mut physics, &mut car, gas(-1.), 2.);
    let (top, speed) = (14. * MPH_TO_UNITS, -car.operating.speed);
    assert!(speed > top && speed < top * 1.4, "{speed} of {top}");
}
#[test]
fn a_turn_follows_the_steering_angle() {
    let (mut physics, mut car) = car(vec![ground()], 5.);
    let gentle = Controls {
        throttle: 0.05,
        steering: 0.5,
        ..Default::default()
    };
    run(&mut physics, &mut car, gentle, 4.);
    let body = &physics.bodies[car.body];
    let (speed, turn) = (body.linvel().length() / METERS, body.angvel().z);
    assert!(speed > 20. && turn < 0., "right is clockwise: {turn}");
    let wheelbase = 110.;
    let expected = wheelbase / car.operating.steering_angle.to_radians().tan();
    let radius = speed / -turn;
    assert!(
        (radius / expected - 1.).abs() < 0.2,
        "{radius} of {expected}"
    );
}
#[test]
fn the_steering_cone_narrows_with_speed() {
    let (_, car) = car(vec![ground()], 5.);
    let full = |mph| car.steering_degrees(mph, 1., false);
    assert_eq!((full(5.), full(25.)), (50., 18.));
    assert!((full(17.) - 34.).abs() < 0.01);
    assert!((full(50.) - 11.).abs() < 0.01);
    assert!((car.steering_degrees(0., -0.5, false) + 50. * 0.5f32.powf(1.4)).abs() < 1e-3);
    // An analog stick uses the slow cone and stops at the cone of the speed.
    assert_eq!(car.steering_degrees(25., 1., true), 18.);
    assert!(car.steering_degrees(25., 0.4, true) > car.steering_degrees(25., 0.4, false));
}
#[test]
fn it_climbs_a_ramp_and_the_handbrake_holds_it_there() {
    // A slope of 20 degrees from y = 300 on.
    let slope = 20f32.to_radians();
    let normal = Vec3::new(0., -slope.sin(), slope.cos());
    let mut ramp = slab(Vec3::new(-400., 300., -8.), Vec3::new(400., 4300., 2000.));
    ramp.planes[4] = Plane {
        normal,
        distance: normal.dot(Vec3::Y * 300.),
    };
    let (mut physics, mut car) = car(vec![ground(), ramp], 5.);
    let gas = Controls {
        throttle: 1.,
        ..Default::default()
    };
    run(&mut physics, &mut car, gas, 5.);
    let at = position(&physics, &car);
    assert!(at.y > 1000. && at.z > 200., "{at}");
    let hold = Controls {
        handbrake: true,
        ..Default::default()
    };
    run(&mut physics, &mut car, hold, 3.);
    let still = position(&physics, &car);
    run(&mut physics, &mut car, hold, 2.);
    let way = still.distance(position(&physics, &car));
    assert!(way < 2., "slides {way}");
}
#[test]
fn a_fall_does_not_go_through_the_floor() {
    let (mut physics, mut car) = car(vec![ground()], 1500.);
    let mut lowest = f32::MAX;
    for _ in 0..400 {
        car.update(&mut physics, &Controls::default(), DT, true);
        physics.tick(DT);
        lowest = lowest.min(position(&physics, &car).z);
    }
    // The middle of its box stays above it.
    assert!(lowest > -26., "{lowest}");
    assert!((position(&physics, &car).z - 5.).abs() < 6.);
}
