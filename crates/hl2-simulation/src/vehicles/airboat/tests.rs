use super::super::tests::BOAT;
use super::*;

const TICK: f32 = 0.015;

/// Flat ground or water at height 0, or nothing at all.
#[derive(Clone, Copy)]
enum Flat {
    Water,
    Ground,
    Air,
}

impl Surroundings for Flat {
    fn ray(&self, start: Vec3, end: Vec3) -> Option<Contact> {
        let surface = match self {
            Self::Water => Surface::Water,
            Self::Ground => Surface::Ground { friction: 0.8 },
            Self::Air => return None,
        };
        (start.z > 0. && end.z < 0.).then(|| Contact {
            point: start.lerp(end, start.z / (start.z - end.z)),
            normal: Vec3::Z,
            surface,
        })
    }

    fn depth(&self, point: Vec3) -> f32 {
        match self {
            Self::Water => (-point.z).max(0.),
            _ => 0.,
        }
    }
}

struct Trial {
    boat: Boat,
    hull: Hull,
    script: VehicleScript,
    motion: Motion,
    time: f64,
}

/// Radius of gyration squared about right, forward and up, square meters.
const GYRATION: Vec3 = Vec3::new(1.5, 0.5, 1.7);

impl Trial {
    fn new(height: f32) -> Self {
        let script = source_assets::vehicle_script::read(BOAT).unwrap();
        let points = [
            Vec3::new(-30., 40., 0.),
            Vec3::new(30., 40., 0.),
            Vec3::new(-30., -60., 0.),
            Vec3::new(30., -60., 0.),
        ];
        Self {
            boat: Boat::default(),
            hull: Hull::new(&script, points),
            script,
            motion: Motion {
                origin: Vec3::Z * height,
                rotation: Quat::IDENTITY,
                velocity: Vec3::ZERO,
                spin: Vec3::ZERO,
                center: Vec3::Z * height - Vec3::Y * 10.,
            },
            time: 0.,
        }
    }

    /// A plain integrator in the place of the physics engine.
    fn run(&mut self, around: Flat, keys: Keys, ticks: usize) -> &mut Self {
        for _ in 0..ticks {
            let speed = self.motion.speed();
            self.boat.controls.drive(keys, speed, &self.script, TICK);
            let push = (self.boat).step(&self.hull, &self.motion, &around, (self.time, TICK));
            self.time += f64::from(TICK);
            let motion = &mut self.motion;
            let mut velocity = motion.velocity * INCH - Vec3::Z * GRAVITY * TICK + push.center;
            let mut turn = push.turn;
            for (at, impulse) in push.at {
                velocity += impulse;
                turn += ((at - motion.center) * INCH).cross(impulse);
            }
            motion.velocity = velocity / INCH;
            let local = motion.rotation.inverse() * turn / GYRATION;
            motion.spin += motion.rotation * local;
            let step = motion.velocity * TICK;
            let turned = Quat::from_scaled_axis(motion.spin * TICK);
            let arm = motion.origin - motion.center;
            motion.center += step;
            motion.origin = motion.center + turned * arm;
            motion.rotation = (turned * motion.rotation).normalize();
        }
        self
    }
}

const NONE: Keys = Keys {
    forward: false,
    back: false,
    left: false,
    right: false,
    fire: false,
};
const FORWARD: Keys = Keys {
    forward: true,
    ..NONE
};

#[test]
fn the_boat_rests_where_its_springs_carry_its_own_gravity() {
    // 9.81 m/s² on four springs of 60 per kilogram: they give in 0.041 m of their reach.
    let mut water = Trial::new(8.);
    let height = water.run(Flat::Water, NONE, 1500).motion.origin.z;
    assert!((1.3..3.8).contains(&height), "over water {height}");
    let mut ground = Trial::new(16.);
    let height = ground.run(Flat::Ground, NONE, 1500).motion.origin.z;
    assert!((height - 12.17).abs() < 0.2, "over ground {height}");
    assert!(ground.motion.up().z > 0.999 && ground.motion.velocity.length() < 0.5);
}

#[test]
fn full_throttle_stops_growing_above_the_top_speed_of_the_script() {
    // From 30 mph (528 units/s) on a tenth of 11 m/s² meets the drag at 14.8 m/s.
    let mut boat = Trial::new(3.);
    let speed = boat.run(Flat::Water, FORWARD, 1500).motion.speed();
    assert!((528. ..585.).contains(&speed), "{speed}");
    // With the installed 34 mph the drag is stronger there, and that speed holds.
    let mut boat = Trial::new(3.);
    boat.hull.top_speed = 598.4;
    let speed = boat.run(Flat::Water, FORWARD, 1500).motion.speed();
    assert!((585. ..605.).contains(&speed), "{speed}");
    let back = Keys { back: true, ..NONE };
    let mut boat = Trial::new(3.);
    let speed = boat.run(Flat::Water, back, 1500).motion.speed();
    assert!((-490. ..-352.).contains(&speed), "{speed}");
}

#[test]
fn over_the_top_speed_a_tenth_of_the_thrust_is_left() {
    let (mut boat, hull) = (Boat::default(), Trial::new(0.).hull);
    boat.controls.throttle = 1.;
    assert_eq!(boat.thrust(&hull, 100.), 11.);
    assert!((boat.thrust(&hull, 540.) - 1.1).abs() < 1e-5);
    assert_eq!(boat.thrust(&hull, 600.), 0.);
    boat.controls.throttle = -1.;
    assert_eq!(boat.thrust(&hull, -100.), -7.5);
    assert!((boat.thrust(&hull, -360.) + 0.75).abs() < 1e-5);
    boat.controls.handbrake = true;
    assert_eq!(boat.thrust(&hull, 0.), 0.);
}

#[test]
fn the_rudder_turns_a_standing_boat_and_works_backwards_in_reverse() {
    let turning = |keys: Keys| {
        let mut boat = Trial::new(3.);
        boat.run(Flat::Water, keys, 200);
        boat.motion.spin.z
    };
    let right = Keys {
        right: true,
        ..NONE
    };
    // Where the rudder's 0.00225 meets the drag 0.001 ω + 0.00004 ω²: 2.1 rad/s.
    let spin = turning(right);
    assert!((-2.15..-1.95).contains(&spin), "{spin}");
    let left = turning(Keys {
        left: true,
        ..FORWARD
    });
    assert!(left > 1.7, "{left}");
    let reverse = turning(Keys {
        back: true,
        ..right
    });
    assert!(reverse > 1.7, "{reverse}");
}

#[test]
fn a_released_throttle_stops_at_once_but_the_boat_glides_on() {
    let mut boat = Trial::new(3.);
    boat.run(Flat::Water, FORWARD, 1200)
        .run(Flat::Water, NONE, 1);
    assert_eq!(boat.boat.controls.throttle, 0.);
    let before = boat.motion.speed();
    let left = boat.run(Flat::Water, NONE, 200).motion.speed() / before;
    assert!((0.75..0.9).contains(&left), "after 3 s on water {left}");
    boat.motion.origin.z += 10.;
    boat.motion.center.z += 10.;
    let speed = boat.run(Flat::Ground, NONE, 200).motion.speed();
    assert!(speed.abs() < 60., "after 3 s on concrete {speed}");
}

#[test]
fn water_holds_the_boat_sideways_far_more_than_ahead() {
    let slowed = |velocity: Vec3| {
        let mut boat = Trial::new(1.7);
        boat.motion.velocity = velocity;
        boat.run(Flat::Water, NONE, 20)
            .motion
            .velocity
            .dot(velocity.normalize())
    };
    let (ahead, sideways) = (slowed(Vec3::Y * 300.), slowed(Vec3::X * 300.));
    assert!(ahead > 290. && sideways < 130., "{ahead} {sideways}");
}

#[test]
fn the_bow_rises_with_the_speed() {
    let mut boat = Trial::new(3.);
    let slow = boat.run(Flat::Water, NONE, 400).motion.forward().z;
    let fast = boat.run(Flat::Water, FORWARD, 800).motion.forward().z;
    assert!(slow.abs() < 0.03 && fast > 0.05, "{slow} {fast}");
}

#[test]
fn a_jump_levels_the_boat_with_the_bow_up() {
    let mut boat = Trial::new(400.);
    boat.motion.velocity = Vec3::Y * 600.;
    boat.motion.rotation = Quat::from_rotation_x(-0.5);
    boat.run(Flat::Air, FORWARD, 400);
    let nose = boat.motion.forward().z.asin().to_degrees();
    assert!((5. ..15.).contains(&nose), "{nose}");
    // Off the ground slowly it is helped less, and has half the thrust.
    let jump = |speed: f32| {
        let mut boat = Trial::new(400.);
        boat.motion.velocity = Vec3::Y * speed;
        boat.motion.rotation = Quat::from_rotation_x(-0.15);
        boat.run(Flat::Air, NONE, 10);
        (boat.boat.weak_jump, boat.motion.spin.x)
    };
    let ((weak, slow), (strong, fast)) = (jump(100.), jump(600.));
    assert!(weak && !strong);
    assert!(fast > slow * 1.3 && slow > 0., "{fast} {slow}");
}

#[test]
fn a_boat_pushed_under_comes_up_again() {
    let mut boat = Trial::new(-20.);
    let height = boat.run(Flat::Water, NONE, 1200).motion.origin.z;
    assert!((0. ..5.).contains(&height), "{height}");
}

#[test]
fn keys_set_the_throttle_at_once_and_move_the_rudder_at_the_scripts_rate() {
    let script = Trial::new(0.).script;
    let mut controls = Controls::default();
    let right = Keys {
        right: true,
        ..FORWARD
    };
    controls.drive(right, 0., &script, 0.05);
    assert_eq!((controls.throttle, controls.steering), (1., 0.4));
    controls.drive(NONE, 0., &script, 0.05);
    assert_eq!(controls.throttle, 0.);
    assert!((controls.steering - 0.1).abs() < 1e-5, "{controls:?}");
    let both = Keys {
        back: true,
        ..FORWARD
    };
    controls.drive(both, 0., &script, 0.05);
    assert_eq!(controls.throttle, 1., "forward comes before back");
}
