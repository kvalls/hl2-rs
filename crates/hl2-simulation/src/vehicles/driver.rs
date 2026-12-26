//! An NPC at the wheel (SDK server/npc_vehicledriver.cpp). A marker runs ahead of the car on a
//! curve through the path_corners or path_tracks of his way; from it he takes how fast and where
//! he wants to go, and from that what his feet and hands do.

use crate::{
    entities::{named, number},
    physics::angles,
    view_control::angles_toward,
};
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, Entity, World};
use serde::Serialize;

/// Who can sit at the wheel.
pub const CLASSES: [&str; 2] = ["npc_vehicledriver", crate::apc::DRIVER_CLASS];
/// The inputs both take, in lower case.
pub const INPUTS: [&str; 9] = [
    "startforward",
    "stop",
    "setdriversmaxspeed",
    "setdriversminspeed",
    "gotopathcorner",
    "startfiring",
    "stopfiring",
    "enablefiring",
    "disablefiring",
];
/// NPCs think every 0.1 s: 7 ticks.
pub const THINK: f64 = 0.105;
/// SF_VEHICLEDRIVER_INACTIVE: he waits until the map sends him off.
const WAITS: u32 = 1 << 16;
/// SF_PATH_TELEPORT: the car jumps to such a path_track.
const TELEPORTS: u32 = 16;
/// He brakes only when he is this much too fast (in/s).
const TOO_FAST: f32 = 200.;
/// How far along its first piece the marker starts.
const HEAD_START: f32 = 0.2;
/// The straight pieces a curve is measured by.
const PIECES: usize = 10;
/// His own box (HULL_LARGE) around the middle of the car: he is at a point when it is in there.
const BOX: (Vec3, Vec3) = (Vec3::new(-40., -40., 0.), Vec3::new(40., 40., 100.));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Pedal {
    #[default]
    None,
    Forward,
    Reverse,
    Brake,
}

/// What he does with the car until his next think.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Hands {
    pub pedal: Pedal,
    /// -1 full left to 1 full right.
    pub steering: f32,
}

/// The car he drives, as he feels it.
#[derive(Clone, Copy, Debug)]
pub struct Ride {
    /// Its middle, where he sits.
    pub center: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    /// Its engine's top speed (in/s) and the degrees its wheels turn.
    pub top_speed: f32,
    pub steering: f32,
}

/// A path_corner or path_track.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corner {
    id: usize,
    at: Vec3,
    next: Option<usize>,
    /// The share of the top speed it asks for; 0 for none.
    speed: f32,
    teleports: bool,
}

impl Corner {
    fn find(world: &World, id: usize) -> Option<Self> {
        let entity = world.entities.get(id)?;
        let track = entity.class() == "path_track";
        (track || entity.class() == "path_corner").then(|| Self {
            id,
            at: entity.origin(),
            next: entity.get("target").and_then(|name| named(world, name)),
            speed: number(entity, "speed", 0.),
            teleports: track && number(entity, "spawnflags", 0.) as u32 & TELEPORTS != 0,
        })
    }

    /// The points after it, the last one again where the way ends.
    fn beyond(&self, world: &World) -> [Vec3; 2] {
        let next = self.next.and_then(|id| Self::find(world, id));
        let after = next.and_then(|corner| Self::find(world, corner.next?));
        let first = next.map_or(self.at, |corner| corner.at);
        [first, after.map_or(first, |corner| corner.at)]
    }
}

/// A smooth curve from the second to the third of four points (Catmull-Rom).
#[derive(Clone, Copy, Debug)]
struct Curve {
    points: [Vec3; 4],
    length: f32,
}

impl Curve {
    fn new(points: [Vec3; 4]) -> Self {
        let mut curve = Self { points, length: 0. };
        let steps = (0..=PIECES).map(|i| curve.at(i as f32 / PIECES as f32));
        let steps: Vec<Vec3> = steps.collect();
        curve.length = steps.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        curve
    }

    /// The factors of the third, second and first power of the share.
    fn powers(&self) -> [Vec3; 3] {
        let [a, b, c, d] = self.points;
        [(b - c) * 3. + d - a, a * 2. - b * 5. + c * 4. - d, c - a]
    }

    fn at(&self, share: f32) -> Vec3 {
        let [cubic, square, line] = self.powers();
        self.points[1] + (((cubic * share) + square) * share + line) * share * 0.5
    }

    /// Its direction there, as long as the way it covers per unit of the share.
    fn slope(&self, share: f32) -> Vec3 {
        let [cubic, square, line] = self.powers();
        ((cubic * 3. * share + square * 2.) * share + line) * 0.5
    }

    /// Whether his box is on the plane at its end, square to the way there.
    fn ends_in(&self, center: Vec3) -> bool {
        let [_, from, to, _] = self.points;
        let normal = (to - from).normalize_or_zero();
        let (low, high) = (center + BOX.0 - to, center + BOX.1 - to);
        let near = Vec3::select(normal.cmpge(Vec3::ZERO), low, high);
        let far = Vec3::select(normal.cmpge(Vec3::ZERO), high, low);
        normal.dot(far) >= 0. && normal.dot(near) < 0.
    }
}

/// His way: the piece he is on, the one after it, and the marker, 0 to 1 on the first and up to
/// 2 on the second.
#[derive(Clone, Copy, Debug)]
struct Way {
    pieces: [Curve; 2],
    /// Where he was when he passed the last point.
    passed: Vec3,
    marker: f32,
}

#[derive(Clone, Debug)]
pub struct Driver {
    pub vehicle: usize,
    waits: bool,
    /// The most he drives, and the least in a turn: shares of the car's top speed.
    limits: (f32, f32),
    /// Stop holds him until the next StartForward or change of speed.
    stopped: bool,
    /// He is no longer idle: the map sent him off, or he fights.
    pub awake: bool,
    goal: Option<Corner>,
    way: Option<Way>,
    /// Where he wants to go, and how fast (in/s).
    wanted: Vec3,
    pub hands: Hands,
    last_think: f64,
    pub next_think: f64,
}

/// What a think of his did to the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Passing {
    /// He passed a corner (InPass).
    Corner(usize),
    /// The car goes to a track and lies there like this.
    Jump { to: Vec3, rotation: Quat },
}

impl Driver {
    /// `entity` at the wheel of `vehicle`.
    pub fn new(world: &World, entity: &Entity, vehicle: usize) -> Self {
        let goal = entity.get("target").and_then(|name| named(world, name));
        Self {
            vehicle,
            waits: number(entity, "spawnflags", 0.) as u32 & WAITS != 0,
            limits: (
                number(entity, "drivermaxspeed", 1.),
                number(entity, "driverminspeed", 0.),
            ),
            stopped: false,
            awake: false,
            goal: goal.and_then(|id| Corner::find(world, id)),
            way: None,
            wanted: Vec3::ZERO,
            hands: Hands::default(),
            last_think: 0.,
            next_think: 0.,
        }
    }

    /// True for the inputs about his way.
    pub fn input(&mut self, world: &World, input: &str, parameter: &str) -> bool {
        let share = || parameter.trim().parse().unwrap_or(0.);
        match input {
            "startforward" => {}
            "stop" => {
                self.stopped = true;
                return true;
            }
            "setdriversmaxspeed" => self.limits.0 = share(),
            "setdriversminspeed" => self.limits.1 = share(),
            "gotopathcorner" => {
                let corner = named(world, parameter).and_then(|id| Corner::find(world, id));
                if corner.is_none() {
                    return true;
                }
                (self.goal, self.way) = (corner, None);
            }
            _ => return false,
        }
        self.stopped = false;
        if matches!(input, "startforward" | "gotopathcorner") {
            (self.waits, self.awake) = (false, true);
        }
        true
    }

    fn max_speed(&self, ride: &Ride) -> f32 {
        if self.stopped {
            0.
        } else {
            ride.top_speed * self.limits.0
        }
    }

    /// One think: his hands do what he wanted at the last one, then he looks where to go on.
    pub fn think(&mut self, world: &World, ride: &Ride, now: f64) -> Vec<Passing> {
        let passed_time = (now - self.last_think).clamp(0., 1.) as f32;
        (self.last_think, self.next_think) = (now, now + THINK);
        if !self.awake {
            self.hands.pedal = Pedal::Brake;
            return Vec::new();
        }
        self.drive(ride);
        if self.waits || self.max_speed(ride) == 0. {
            return Vec::new();
        }
        self.look_ahead(world, ride, passed_time)
    }

    /// DriveVehicle.
    fn drive(&mut self, ride: &Ride) {
        let speed = ride.velocity.length();
        if self.way.is_none() || self.max_speed(ride) == 0. {
            if speed > 1. {
                self.hands.pedal = Pedal::Brake;
            }
            return;
        }
        let (goal_speed, to) = (self.wanted.length(), self.wanted.normalize_or_zero());
        let behind = (ride.rotation * Vec3::Y).dot(to) < 0.;
        self.hands.pedal = if ride.velocity.dot(to) < 0. || speed < goal_speed {
            if behind {
                Pedal::Reverse
            } else {
                Pedal::Forward
            }
        } else if speed - TOO_FAST > goal_speed {
            Pedal::Brake
        } else {
            Pedal::None
        };
        let right = (ride.rotation * Vec3::X).dot(to) * if behind { -1. } else { 1. };
        self.hands.steering = right * ride.steering / 90.;
    }

    /// OverridePathMove: the points he passed, the marker, and the speed he wants toward it.
    fn look_ahead(&mut self, world: &World, ride: &Ride, dt: f32) -> Vec<Passing> {
        let mut out = Vec::new();
        let Some(goal) = self.goal else {
            self.way = None;
            return out;
        };
        if self.way.is_none() {
            if goal.teleports {
                self.jump(world, goal, &mut out);
                return out;
            }
            let [next, after] = goal.beyond(world);
            let here = ride.center;
            self.way = Some(Way {
                pieces: [
                    Curve::new([here, here, goal.at, next]),
                    Curve::new([here, goal.at, next, after]),
                ],
                passed: here,
                marker: HEAD_START,
            });
        }
        // He may have come past a point without a think on it: then he is at the next one.
        for piece in 0..2 {
            let at = self
                .way
                .is_some_and(|w| w.pieces[piece].ends_in(ride.center));
            if at && !self.reached(world, ride, &mut out) {
                return out;
            }
        }
        let Some(way) = &mut self.way else {
            return out;
        };
        let on = |marker: f32| (usize::from(marker > 1.), marker - f32::from(marker > 1.));
        let speed = ride.velocity.length();
        let length = way.pieces[on(way.marker).0].length.max(1.);
        way.marker = (way.marker + dt * speed / length).clamp(0., 2.);
        let (piece, share) = on(way.marker);
        let (point, slope) = (way.pieces[piece].at(share), way.pieces[piece].slope(share));
        let (to_point, ahead) = (point - ride.center, slope.normalize_or_zero());
        let (far, pace) = (to_point.length(), slope.length());
        let toward = to_point.normalize_or_zero();
        let direction = if far > pace * 0.75 {
            toward
        } else {
            // The nearer the marker, the more he follows its direction instead of it.
            ahead.lerp(toward * pace, far / (pace * 0.5).max(1e-3))
        };
        let direction = direction.normalize_or_zero();
        let sideways = (ride.rotation * Vec3::X).dot(direction).abs();
        let share = (1. - sideways).max(self.limits.1);
        self.wanted = direction * share * ride.top_speed * self.limits.0;
        out
    }

    /// WaypointReached; false when his way ends or the car jumps.
    fn reached(&mut self, world: &World, ride: &Ride, out: &mut Vec<Passing>) -> bool {
        let Some(corner) = self.goal else {
            return false;
        };
        out.push(Passing::Corner(corner.id));
        let next = corner.next.and_then(|id| Corner::find(world, id));
        let Some((goal, way)) = next.zip(self.way.as_mut()) else {
            (self.goal, self.way, self.wanted) = (None, None, Vec3::ZERO);
            return false;
        };
        if corner.speed > 0. && corner.speed <= 1. {
            self.limits.0 = corner.speed;
        }
        self.goal = Some(goal);
        let [then, after] = goal.beyond(world);
        way.passed = ride.center;
        way.pieces = [
            way.pieces[1],
            Curve::new([way.passed, goal.at, then, after]),
        ];
        way.marker = (way.marker - 1.).max(0.);
        if goal.teleports {
            self.jump(world, goal, out);
            return false;
        }
        true
    }

    /// CheckForTeleport: from there on the way starts anew.
    fn jump(&mut self, world: &World, to: Corner, out: &mut Vec<Passing>) {
        let next = to.next.and_then(|id| Corner::find(world, id));
        // A car's front is its Y axis: along the way from there, or as the last track lies.
        let turned = if let Some(next) = next {
            let (pitch, yaw) = angles_toward(next.at - to.at);
            Vec3::new(pitch, yaw - 90., 0.)
        } else {
            let own = world.entities[to.id].get("angles").and_then(parse_vec3);
            own.unwrap_or_default()
        };
        out.push(Passing::Jump {
            to: to.at,
            rotation: angles(turned),
        });
        out.push(Passing::Corner(to.id));
        (self.goal, self.way) = (next, None);
    }
}

#[cfg(test)]
mod tests;
