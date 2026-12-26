use modkit_core::{movement::CollisionWorld, movement::TICK, Brush, BrushModel, Plane};

use super::ride::Passenger;
use super::*;
use crate::physics::tests::native_prop_world;
use source_assets::vehicle_script::VehicleBody;

/// A small script of our own in the format of the installed ones.
pub(super) const BOAT: &str = r#"
    "vehicle"
    {
        "wheelsperaxle" "2"
        "body" { "massCenterOverride" "0 4 -8" "massoverride" "400" }
        "engine" { "maxspeed" "30" "maxReverseSpeed" "20" "gear" "3" "gear" "2" "autotransmission" "1" }
        "steering"
        {
            "slowcarspeed" "0" "fastcarspeed" "30" "degreesSlow" "60" "slowSteeringRate" "8" "fastSteeringRate" "4"
            "steeringRestRateSlow" "6" "steeringRestRateFast" "6"
            "brakeSteeringRateFactor" "1" "throttleSteeringRestRateFactor" "1"
        }
        "axle"
        {
            "wheel" { "radius" "10" "material" "tire" }
            "suspension" { "springConstant" "60" "springDamping" "4" "springDampingCompression" "5" }
            "torquefactor" "0.5"
        }
        "axle" { "wheel" { "radius" "11" } "suspension" { "springConstant" "50" } }
    }
    "vehicle_sounds"
    {
        "crashsound" { "min_speed" "400" "min_speed_change" "300" "sound" "Boat.Crash" "gear_limit" "1" }
        "skid_lowfriction" "Boat.Skid"
    }
"#;

#[test]
fn approach_stops_at_the_target() {
    assert_eq!(approach(1., 0., 0.25), 0.25);
    assert_eq!(approach(1., 0.9, 0.25), 1.);
    assert_eq!(approach(-1., 0., 0.25), -0.25);
}

#[test]
fn a_remapped_value_stops_at_both_ends() {
    assert_eq!(remap_clamped(5., (0., 10.), (0., 2.)), 1.);
    assert_eq!(remap_clamped(-5., (0., 10.), (0., 2.)), 0.);
    assert_eq!(remap_clamped(50., (0., 10.), (0., 2.)), 2.);
    assert_eq!(remap_clamped(1., (0., 0.), (3., 4.)), 4.);
}

#[test]
fn a_waves_length_is_read_from_its_header() {
    let mut wave = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
    wave.extend([1, 0, 1, 0, 0x44, 0xac, 0, 0]);
    wave.extend(44_100u32.to_le_bytes());
    wave.extend([1, 0, 8, 0]);
    wave.extend(b"data");
    wave.extend(66_150u32.to_le_bytes());
    assert_eq!(wave_seconds(&wave), Some(1.5));
    assert_eq!(wave_seconds(&wave[..30]), None);
}

pub(super) fn entity(pairs: &[(&str, &str)]) -> Entity {
    let pair = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
    Entity {
        properties: pairs.iter().map(pair).collect(),
    }
}

pub(super) fn block(mins: Vec3, maxs: Vec3) -> BrushModel {
    let planes = Vec3::AXES.into_iter().enumerate().flat_map(|(axis, unit)| {
        let plane = |normal, distance| Plane { normal, distance };
        [plane(unit, maxs[axis]), plane(-unit, -mins[axis])]
    });
    let brush = Brush {
        planes: planes.collect(),
        contents: 0x1_0000,
    };
    BrushModel {
        id: 7,
        surfaces: Vec::new(),
        brushes: vec![brush],
        mins,
        maxs,
    }
}

/// A box of 40 units at (100, 200, 20) as an object of `class`, and a vehicle clip across its
/// way at x 200.
fn before_a_clip(class: &str) -> (World, Physics) {
    let mut world = native_prop_world();
    world.model_instances[0].kind = class.into();
    world.model_instances[0].entity = Some(0);
    world.entities.push(entity(&[("classname", class)]));
    let clip = [("classname", "func_vehicleclip"), ("model", "*7")];
    world.entities.push(entity(&clip));
    let (mins, maxs) = (Vec3::new(200., 0., -50.), Vec3::new(210., 400., 300.));
    world.brush_models.push(block(mins, maxs));
    let physics = Physics::new(&world);
    (world, physics)
}

#[test]
fn only_a_vehicle_runs_into_a_vehicle_clip() {
    let slides_to = |class: &str, on: bool| {
        let (_, mut physics) = before_a_clip(class);
        if class == AIRBOAT {
            assert!(physics.set_up_vehicle(0, &VehicleBody::default(), airboat::GRAVITY));
        }
        physics.set_entity(1, Vec3::ZERO, Quat::IDENTITY, on);
        let body = physics.entity_body(0).unwrap();
        for _ in 0..100 {
            physics.set_body_velocity(body, Vec3::X * 300., Vec3::ZERO);
            physics.tick(TICK);
        }
        physics.entity_pose(0).unwrap().0.x
    };
    let stopped = slides_to(AIRBOAT, true);
    assert!((170. ..185.).contains(&stopped), "{stopped}");
    assert!(
        slides_to(AIRBOAT, false) > 400.,
        "a disabled one is not there"
    );
    assert!(slides_to("prop_physics", true) > 400.);
}

#[test]
fn nobody_on_foot_and_no_ray_meets_a_vehicle_clip() {
    let (_, mut physics) = before_a_clip(AIRBOAT);
    physics.refresh_queries();
    let (from, to) = (Vec3::new(160., 100., 40.), Vec3::new(260., 100., 40.));
    let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));
    let walked = physics.trace_hull(from, to, mins, maxs);
    assert!(walked.fraction == 1. && !walked.start_solid, "{walked:?}");
    assert!(physics.filtered_ray(from, to, &|_| true).is_none());
}

#[test]
fn the_script_sets_the_mass_its_center_and_the_boat_falls_slower() {
    let (_, mut physics) = before_a_clip(AIRBOAT);
    let script = VehicleBody {
        mass: 500.,
        mass_center: Vec3::new(0., 5., -10.),
        ..VehicleBody::default()
    };
    assert!(
        !physics.set_up_vehicle(1, &script, airboat::GRAVITY),
        "no body"
    );
    assert!(physics.set_up_vehicle(0, &script, airboat::GRAVITY));
    let mass = physics.entity_mass(0).unwrap();
    assert!((mass - 500.).abs() < 0.01, "{mass}");
    let body = physics.entity_body(0).unwrap();
    let (origin, turned) = physics.entity_pose(0).unwrap();
    let center = turned.inverse() * (physics.center_of_mass(body).unwrap() - origin);
    assert!(
        (center - Vec3::new(0., 5., -10.)).length() < 1e-3,
        "{center}"
    );
    assert!(physics.place_body(0, Vec3::Z * 5000., Vec3::ZERO, Vec3::ZERO));
    physics.drag_disabled.insert(body);
    for _ in 0..10 {
        physics.tick(TICK);
    }
    let speed = physics.body_state(body).unwrap().velocity.z;
    // 9.81 m/s² for 0.15 s, not the map's 15.24.
    assert!((speed + 57.9).abs() < 1., "{speed}");
}

#[test]
fn a_boat_without_its_script_is_left_alone() {
    let mut world = World::default();
    world.entities.push(entity(&[("classname", AIRBOAT)]));
    let mut scene = Scene::new(&world);
    scene.vehicles.boarding = Some(0);
    let player = Passenger {
        eye: Vec3::ZERO,
        angles: Vec3::ZERO,
        turned: (0., 0.),
        dead: false,
    };
    assert_eq!(scene.ride(&world, &mut Physics::default(), player), None);
    assert!(!scene.vehicles.occupied() && !scene.vehicles.use_from_seat());
}

#[test]
fn a_boats_own_outputs_reach_the_map() {
    let mut world = World::default();
    let boat = [("classname", AIRBOAT), ("PlayerOn", "gate,Kill,,0,1")];
    world.entities.push(entity(&boat));
    let gate = [("classname", "func_brush"), ("targetname", "gate")];
    world.entities.push(entity(&gate));
    let mut scene = Scene::new(&world);
    scene.fire(0, "PlayerOn", usize::MAX);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.states[1].killed);
}

#[test]
fn a_vehicle_clip_takes_enable_and_disable() {
    let mut world = World::default();
    let clip = [("classname", "func_vehicleclip"), ("targetname", "clip")];
    world.entities.push(entity(&clip));
    let mut scene = Scene::new(&world);
    for (input, solid) in [("Disable", false), ("Enable", true)] {
        scene.send_named("clip", input, "", 0.);
        scene.tick(&world, Vec3::ZERO, TICK);
        assert_eq!(scene.states[0].collides(), solid, "{input}");
    }
}

pub(super) mod owned;
