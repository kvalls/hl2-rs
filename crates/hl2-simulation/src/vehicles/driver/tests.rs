use super::*;

fn entity(pairs: &[(&str, &str)]) -> Entity {
    let pair = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
    Entity {
        properties: pairs.iter().map(pair).collect(),
    }
}

/// A driver (entity 0) with a way of three corners: ahead, around to the right, and back.
fn road() -> World {
    let mut world = World::default();
    let driver = [
        ("classname", "npc_vehicledriver"),
        ("vehicle", "car"),
        ("target", "a"),
    ];
    let corner = |name: &str, origin: &str, next: &str| {
        entity(&[
            ("classname", "path_corner"),
            ("targetname", name),
            ("origin", origin),
            ("target", next),
        ])
    };
    world.entities = vec![
        entity(&driver),
        corner("a", "0 1000 0", "b"),
        corner("b", "1200 2000 0", "c"),
        corner("c", "2400 2000 0", ""),
    ];
    world
}

fn driver(world: &World) -> Driver {
    Driver::new(world, &world.entities[0], 9)
}

/// A car without a weight: it goes where its wheels look.
#[derive(Clone, Copy, Default)]
struct Toy {
    at: Vec3,
    /// Clockwise from +Y, radians.
    heading: f32,
    speed: f32,
}

impl Toy {
    fn ride(&self) -> Ride {
        let rotation = Quat::from_rotation_z(-self.heading);
        Ride {
            center: self.at,
            rotation,
            velocity: rotation * Vec3::Y * self.speed,
            top_speed: 600.,
            steering: 60.,
        }
    }

    fn go(&mut self, hands: Hands, dt: f32) {
        self.speed += dt
            * match hands.pedal {
                Pedal::None => 0.,
                Pedal::Forward => 300.,
                Pedal::Reverse => -300.,
                Pedal::Brake => -(self.speed / dt).clamp(-600., 600.),
            };
        self.heading += hands.steering * self.speed / 120. * dt;
        self.at += self.ride().velocity * dt;
    }

    /// Drives for `seconds`; what he passed.
    fn drive(&mut self, world: &World, driver: &mut Driver, seconds: f32) -> Vec<Passing> {
        let mut passed = Vec::new();
        let start = driver.next_think;
        for think in 0..(seconds / THINK as f32) as usize {
            passed.extend(driver.think(world, &self.ride(), start + think as f64 * THINK));
            self.go(driver.hands, THINK as f32);
        }
        passed
    }
}

#[test]
fn he_keeps_his_foot_on_the_brake_until_the_map_sends_him_off() {
    let world = road();
    let (mut toy, mut him) = (Toy::default(), driver(&world));
    assert!(toy.drive(&world, &mut him, 1.).is_empty());
    assert!(!him.awake && him.hands.pedal == Pedal::Brake && toy.at == Vec3::ZERO);
    assert!(him.input(&world, "startforward", ""));
    assert!(!him.input(&world, "kill", ""));
    toy.drive(&world, &mut him, 1.);
    assert!(him.awake && toy.at.y > 50., "{}", toy.at);
}

#[test]
fn he_drives_over_every_corner_and_brakes_at_the_last() {
    let world = road();
    let (mut toy, mut him) = (Toy::default(), driver(&world));
    him.input(&world, "startforward", "");
    let passed = toy.drive(&world, &mut him, 25.);
    assert_eq!(passed, [1, 2, 3].map(Passing::Corner));
    assert_eq!(him.hands.pedal, Pedal::Brake);
    assert!(
        toy.speed.abs() < 1. && toy.at.x > 2300.,
        "{} {}",
        toy.at,
        toy.speed
    );
}

#[test]
fn he_turns_a_car_that_looks_the_other_way() {
    let world = road();
    let mut toy = Toy {
        heading: 170f32.to_radians(),
        ..Toy::default()
    };
    let mut him = driver(&world);
    him.input(&world, "startforward", "");
    him.think(&world, &toy.ride(), 0.);
    toy.speed = 0.1;
    him.think(&world, &toy.ride(), THINK);
    assert_eq!(him.hands.pedal, Pedal::Reverse);
}

#[test]
fn stop_lasts_until_another_order() {
    let world = road();
    let (mut toy, mut him) = (Toy::default(), driver(&world));
    him.input(&world, "startforward", "");
    toy.drive(&world, &mut him, 1.5);
    assert!(toy.speed > 200., "{}", toy.speed);
    him.input(&world, "stop", "");
    toy.drive(&world, &mut him, 3.);
    let stood = toy.at;
    assert!(toy.speed.abs() < 1., "{}", toy.speed);
    // A new top speed lets him go on with it.
    him.input(&world, "setdriversmaxspeed", "0.25");
    toy.drive(&world, &mut him, 3.);
    assert!(toy.at.distance(stood) > 100., "{}", toy.at);
    let most = him.max_speed(&toy.ride()) + 100.;
    assert!(toy.speed < most, "{} {most}", toy.speed);
}

#[test]
fn a_corner_changes_his_top_speed_and_another_one_can_be_his_goal() {
    let mut world = road();
    world.entities[1]
        .properties
        .push(("speed".into(), "0.5".into()));
    let (mut toy, mut him) = (Toy::default(), driver(&world));
    him.input(&world, "startforward", "");
    toy.drive(&world, &mut him, 6.);
    assert_eq!(him.limits.0, 0.5);
    him.input(&world, "gotopathcorner", "nowhere");
    assert_eq!(him.goal.map(|c| c.id), Some(2));
    him.input(&world, "gotopathcorner", "C");
    assert_eq!(him.goal.map(|c| c.id), Some(3));
}

#[test]
fn a_track_can_take_the_car_somewhere_else() {
    let mut world = road();
    world.entities[2] = entity(&[
        ("classname", "path_track"),
        ("targetname", "b"),
        ("origin", "5000 0 100"),
        ("target", "c"),
        ("spawnflags", "16"),
    ]);
    world.entities[3] = entity(&[
        ("classname", "path_track"),
        ("targetname", "c"),
        ("origin", "6000 0 100"),
    ]);
    let (mut toy, mut him) = (Toy::default(), driver(&world));
    him.input(&world, "startforward", "");
    let passed = toy.drive(&world, &mut him, 5.);
    let [Passing::Corner(1), Passing::Jump { to, rotation }, Passing::Corner(2), ..] = passed[..]
    else {
        panic!("{passed:?}");
    };
    assert_eq!(to, Vec3::new(5000., 0., 100.));
    let front = rotation * Vec3::Y;
    assert!(front.distance(Vec3::X) < 1e-5, "{front}");
}
