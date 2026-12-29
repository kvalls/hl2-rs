use super::*;
use crate::{
    physics::tests::native_prop_world,
    vehicles::tests::{block, entity},
};
use modkit_core::{movement::TICK, Brush, BrushModel, Plane};
use source_assets::vehicle_script::{
    StateSound, VehicleAxle, VehicleEngine, VehicleParams, VehicleSounds, VehicleSteering,
    VehicleSuspension, VehicleWheel,
};

pub(crate) mod owned;

pub(crate) const CAR: usize = 0;
pub(crate) const DRIVER: usize = 1;

fn ground() -> Brush {
    let plane = |normal: Vec3, distance| Plane { normal, distance };
    let far = 20_000.;
    let sides = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y];
    let ends = [plane(Vec3::Z, 0.), plane(Vec3::NEG_Z, 2000.)];
    Brush {
        planes: sides
            .map(|n| plane(n, far))
            .into_iter()
            .chain(ends)
            .collect(),
        contents: 1,
    }
}

/// The numbers of the installed cars, roughly.
fn script() -> VehicleScript {
    let axle = |torque_factor| VehicleAxle {
        wheel: VehicleWheel {
            radius: 10.,
            mass: 20.,
            ..VehicleWheel::default()
        },
        suspension: VehicleSuspension {
            spring_constant: 80.,
            spring_damping: 4.,
            spring_damping_compression: 4.,
            ..VehicleSuspension::default()
        },
        torque_factor,
        brake_factor: 0.5,
        ..VehicleAxle::default()
    };
    let idles = StateSound {
        sound: "idles".into(),
        min_time: 0.,
    };
    VehicleScript {
        params: VehicleParams {
            wheels_per_axle: 2,
            body: VehicleBody {
                mass: 400.,
                ..VehicleBody::default()
            },
            axles: vec![axle(0.5), axle(0.5)],
            engine: VehicleEngine {
                horsepower: 12.,
                max_speed: 20.,
                max_reverse_speed: 15.,
                max_rpm: 3000.,
                axle_ratio: 3.,
                gears: vec![2.],
                ..VehicleEngine::default()
            },
            steering: VehicleSteering {
                degrees_slow: 60.,
                degrees_fast: 60.,
                ..VehicleSteering::default()
            },
        },
        sounds: VehicleSounds {
            states: [("SS_IDLE".to_owned(), idles)].into(),
            ..VehicleSounds::default()
        },
    }
}

/// A ridge 40 units high across the street, 500 to 900 units ahead.
fn ridge() -> BrushModel {
    let mut ridge = block(Vec3::new(-200., 500., -10.), Vec3::new(200., 900., 40.));
    for (rises, from) in [(-0.2, 500.), (0.2, 900.)] {
        let normal = Vec3::new(0., rises, 1.).normalize();
        let distance = normal.y * from;
        ridge.brushes[0].planes.push(Plane { normal, distance });
    }
    ridge
}

/// A box of 40 units on four wheels at the origin, its driver, and a corner 1,500 units ahead.
pub(crate) struct Street {
    pub world: World,
    pub scene: Scene,
    pub physics: Physics,
}

impl Street {
    pub fn new() -> Self {
        Self::across(&[], None)
    }

    /// With a brush entity on the way.
    fn across(keys: &[(&str, &str)], brush: Option<BrushModel>) -> Self {
        let mut world = native_prop_world();
        let instance = &mut world.model_instances[0];
        (instance.kind, instance.entity) = (apc::CLASS.into(), Some(CAR));
        (instance.origin, instance.angles) = (Vec3::Z * 32., Vec3::ZERO);
        let place = ("origin", "0 0 32");
        world.entities = vec![
            entity(&[("classname", apc::CLASS), ("targetname", "car"), place]),
            entity(&[
                ("classname", "npc_vehicledriver"),
                ("targetname", "driver"),
                ("vehicle", "car"),
                ("target", "corner"),
            ]),
            entity(&[
                ("classname", "path_corner"),
                ("targetname", "corner"),
                ("origin", "0 1500 0"),
                ("OnPass", "car,HandBrakeOn,,0,-1"),
            ]),
        ];
        world.brushes = vec![ground()];
        if brush.is_some() {
            let keys: Vec<_> = keys.iter().copied().chain([("model", "*7")]).collect();
            world.entities.push(entity(&keys));
        }
        world.brush_models.extend(brush);
        let mut scene = Scene::new(&world);
        let wheel = |x: f32, y: f32| Wheel::new(Vec3::new(x, y, -24.), 8.);
        let car = Driven {
            script: script(),
            wheels: vec![
                wheel(-20., 48.),
                wheel(20., 48.),
                wheel(-20., -48.),
                wheel(20., -48.),
            ],
            drops: [4.; 4],
            frictions: vec![TireFriction([0.8; 3]); 2],
            car: None,
            handbrake: true,
            locked: false,
            driver: None,
            hands: Hands::default(),
            looks: CarLooks::default(),
            noise: EngineSound::default(),
        };
        scene.vehicles.cars.all.insert(CAR, car);
        Self {
            physics: Physics::new(&world),
            scene,
            world,
        }
    }

    pub fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / TICK) as usize {
            self.scene.follow_objects(&self.physics);
            self.scene.tick(&self.world, Vec3::ZERO, TICK);
            self.scene
                .drive_vehicles(&self.world, &mut self.physics, TICK);
            self.physics.tick(TICK);
        }
    }

    fn car(&self) -> &Driven {
        self.scene.vehicles.cars.get(CAR).unwrap()
    }

    fn at(&self) -> Vec3 {
        self.physics.entity_pose(CAR).unwrap().0
    }
}

#[test]
fn a_driver_takes_his_car_to_the_corner_and_stops_there() {
    let mut street = Street::new();
    street.run(10.);
    let (_, asleep) = street.physics.vehicle_motion(CAR).unwrap();
    assert!(asleep, "at rest it sleeps with its driver too");
    let stood = street.at();
    assert_eq!(street.car().driver, Some(DRIVER));
    assert!(stood.truncate().length() < 2., "{stood}");
    street.scene.send_named("driver", "StartForward", "", 0.);
    street.scene.send_named("car", "HandBrakeOff", "", 0.);
    street.run(4.);
    assert!(!street.car().handbrake);
    let looks = street.scene.parts.cars[&CAR];
    assert!(street.at().y > 200., "{}", street.at());
    assert!(looks.wheels.iter().any(|w| w.1 != 0.), "{looks:?}");
    street.run(8.);
    let arrived = street.at();
    assert!((1400. ..1800.).contains(&arrived.y), "{arrived}");
    assert!(arrived.x.abs() < 60., "{arrived}");
    // The corner's OnPass.
    assert!(street.car().handbrake);
    let reports = street.scene.vehicles.cars.reports(&street.physics);
    assert!(reports[0].speed.abs() < 5., "{reports:?}");
    assert!(reports[0].wheels.iter().all(|w| w.1), "{reports:?}");
}

/// d1_canals_01a: such a ridge takes the first APC over what is left of a wall.
#[test]
fn wheels_climb_what_only_vehicles_meet() {
    let clip = [("classname", "func_vehicleclip")];
    let mut street = Street::across(&clip, Some(ridge()));
    street.scene.send_named("driver", "StartForward", "", 0.);
    let mut highest = 0f32;
    for _ in 0..120 {
        street.run(0.1);
        highest = highest.max(street.at().z);
    }
    assert!((60. ..100.).contains(&highest), "{highest}");
    assert!(street.at().y > 1400., "{}", street.at());
}

/// The maps take the drivers away behind triggers for physics objects (d1_canals_06).
#[test]
fn it_sets_off_triggers_for_physics_objects() {
    for (flags, stops) in [("8", true), ("3", false)] {
        let trigger = [
            ("classname", "trigger_once"),
            ("spawnflags", flags),
            ("OnTrigger", "driver,Kill,,0,-1"),
        ];
        let mut street = Street::across(&trigger, Some(ridge()));
        street.scene.send_named("driver", "StartForward", "", 0.);
        street.run(12.);
        assert_eq!(
            street.scene.states[DRIVER].killed, stops,
            "spawnflags {flags}"
        );
    }
}

#[test]
fn the_player_finds_it_locked() {
    let mut street = Street::new();
    street.scene.use_entity(&street.world, CAR);
    let locked = |s: &SoundRequest| s.name == apc::LOCKED && s.origin.is_some();
    assert!(street.scene.sounds.iter().any(locked));
    let names: Vec<&str> = street.scene.vehicles.cars.sound_names().collect();
    assert!(names.contains(&"idles") && names.contains(&apc::FIRE_ROCKET));
}

#[test]
fn an_engine_sounds_while_somebody_drives() {
    let mut street = Street::new();
    street.run(1.);
    let idles = |s: &SoundRequest| s.name == "idles" && s.origin.is_some();
    assert!(street.scene.sounds.iter().any(idles));
    street.scene.send_named("car", "TurnOff", "", 0.);
    street.run(0.1);
    assert!(!street.car().noise.runs());
}

#[test]
fn a_driver_without_a_car_leaves_and_so_does_the_one_of_a_killed_car() {
    let mut street = Street::new();
    let lost = entity(&[("classname", "npc_vehicledriver"), ("vehicle", "none")]);
    let lost = street.scene.spawn_entity(&mut street.world, lost);
    street.run(0.1);
    assert!(street.scene.states[lost].killed && !street.scene.states[DRIVER].killed);
    street.scene.send_named("car", "Kill", "", 0.);
    street.run(0.2);
    assert!(street.scene.states[DRIVER].killed);
    assert!(street.car().driver.is_none());
}

/// d1_canals_01a's first APC and its driver come out of a point_template together.
#[test]
fn a_driver_who_comes_into_the_world_later_takes_his_car() {
    let mut street = Street::new();
    for id in [CAR, DRIVER] {
        street.scene.states[id].killed = true;
    }
    street.run(0.5);
    assert!(street.car().driver.is_none());
    for id in [CAR, DRIVER] {
        street.scene.states[id].killed = false;
    }
    street.run(0.1);
    assert_eq!(street.car().driver, Some(DRIVER));
}

#[test]
fn a_car_without_a_driver_stands_on_its_handbrake_and_sleeps() {
    let mut street = Street::new();
    street.scene.send_named("driver", "Kill", "", 0.);
    street.run(10.);
    assert!(street.car().driver.is_none() && street.car().handbrake);
    let (_, asleep) = street.physics.vehicle_motion(CAR).unwrap();
    assert!(
        asleep && street.at().truncate().length() < 2.,
        "{}",
        street.at()
    );
    street.scene.send_named("car", "HandBrakeOff", "", 0.);
    street.run(0.1);
    assert!(!street.car().handbrake);
}

#[test]
fn wheels_weigh_where_they_hang() {
    let mut street = Street::new();
    street.run(0.1);
    let car = street.car();
    let (own, axles) = (&car.script.params.body, &car.script.params.axles);
    let wheels: f32 = axles.iter().map(|a| a.wheel.mass * 2.).sum();
    let body = street.physics.entity_body(CAR).unwrap();
    let props = street.physics.bodies[body].mass_properties().local_mprops;
    assert!((props.mass() - own.mass - wheels).abs() < 0.1);
    // Lower than the middle of the body alone by the wheels' share.
    let hub = car.wheels[0].anchor.z;
    let middle = props.local_com.z / 0.0254;
    let alone = middle + (middle - hub) * wheels / own.mass;
    assert!(hub < middle && middle < alone, "{hub} {middle} {alone}");
}
