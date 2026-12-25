//! What measures how an object moves (Source SDK server/PointAngularVelocitySensor.cpp):
//! point_angularvelocitysensor tells when an object's spin has been over or under its threshold for
//! a while, point_velocitysensor tells how fast one moves along an axis. Not modeled: targets that
//! are no physics objects.

use super::constraints::{named, number};
use super::{Physics, SCALE};
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, Entity, World};
use std::cmp::Ordering;
use std::collections::BTreeMap;

pub(super) const CLASSES: [&str; 2] = ["point_angularvelocitysensor", "point_velocitysensor"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Test,
    TestWithInterval,
    Enable,
    Disable,
}

/// An output a sensor fires.
#[derive(Debug, PartialEq)]
pub(crate) struct Reading {
    pub id: usize,
    pub output: &'static str,
    pub value: Option<f32>,
}

struct Sensor {
    target: usize,
    /// The direction it measures along (world).
    axis: Option<Vec3>,
    /// The last value told.
    last: f32,
    kind: Kind,
}

enum Kind {
    Spin(Spin),
    /// Whether it measures.
    Speed(bool),
}

/// point_angularvelocitysensor's memory.
struct Spin {
    threshold: f32,
    interval: f64,
    /// How the object stood when it was last seen turning.
    stood: Quat,
    /// Spin against the threshold now, and as last told.
    seen: Option<Ordering>,
    told: Option<Ordering>,
    /// When what is seen has lasted long enough to be told.
    due: Option<f64>,
}

#[derive(Default)]
pub(super) struct Sensors {
    made: BTreeMap<usize, Sensor>,
    /// Test inputs that wait for an answer.
    tests: Vec<usize>,
    /// When they last looked.
    looked: f64,
}

/// FireCompareOutput.
fn outputs(compared: Ordering) -> &'static [&'static str] {
    match compared {
        Ordering::Less => &["OnLessThan", "OnLessThanOrEqualTo"],
        Ordering::Greater => &["OnGreaterThan", "OnGreaterThanOrEqualTo"],
        Ordering::Equal => &["OnEqualTo", "OnLessThanOrEqualTo", "OnGreaterThanOrEqualTo"],
    }
}

impl Spin {
    fn compare(&self, spin: f32) -> Ordering {
        spin.partial_cmp(&self.threshold).unwrap_or(Ordering::Less)
    }

    /// Think: a comparison is told once it has held for `fireinterval`; what the sensor sees
    /// first is not told, nor what it told last.
    fn think(&mut self, spin: f32, now: f64) -> Option<Ordering> {
        let compared = self.compare(spin);
        if self.seen != Some(compared) {
            if self.told == Some(compared) {
                self.due = None;
            } else if self.seen.is_some() {
                self.due = Some(now + self.interval);
            }
            self.seen = Some(compared);
            return None;
        }
        if self.due.is_none_or(|due| now < due) {
            return None;
        }
        (self.told, self.due) = (Some(compared), None);
        Some(compared)
    }
}

impl Physics {
    pub(super) fn add_sensors(&mut self, world: &World) {
        for id in 0..world.entities.len() {
            self.add_sensor(world, id);
        }
    }

    pub(super) fn add_sensor(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        if !CLASSES.contains(&e.class()) {
            return;
        }
        let name = e.get("target").map_or("", str::trim);
        let Some(target) = named(world, name).next() else {
            return;
        };
        let line = |e: &Entity| {
            let axis = e.get("axis").and_then(parse_vec3)? - e.origin();
            Some(axis.normalize_or_zero())
        };
        let (axis, kind) = if e.class() == "point_velocitysensor" {
            let axis = line(e).filter(|axis| *axis != Vec3::ZERO);
            (axis, Kind::Speed(number(e, "enabled") != 0.))
        } else {
            let axis = line(e).filter(|_| number(e, "usehelper") != 0.);
            let interval = e.get("fireinterval").map(|_| number(e, "fireinterval"));
            let spin = Spin {
                threshold: number(e, "threshold").abs(),
                interval: f64::from(interval.unwrap_or(0.2)),
                stood: Quat::IDENTITY,
                seen: None,
                told: None,
                due: None,
            };
            (axis, Kind::Spin(spin))
        };
        let sensor = Sensor {
            target,
            axis,
            last: 0.,
            kind,
        };
        self.sensors.made.insert(id, sensor);
    }

    /// Test, TestWithInterval, Enable, Disable.
    pub fn sensor_input(&mut self, id: usize, input: Input, now: f64) {
        let Some(sensor) = self.sensors.made.get_mut(&id) else {
            return;
        };
        match (&mut sensor.kind, input) {
            (Kind::Spin(_), Input::Test) => self.sensors.tests.push(id),
            (Kind::Spin(spin), Input::TestWithInterval) => {
                (spin.told, spin.seen) = (None, None);
                spin.due = Some(now + spin.interval);
            }
            (Kind::Speed(on), Input::Enable) => *on = true,
            (Kind::Speed(on), Input::Disable) => *on = false,
            _ => {}
        }
    }

    /// The Think of every sensor.
    pub(crate) fn sense(&mut self, now: f64) -> Vec<Reading> {
        let mut readings = Vec::new();
        let passed = (now - self.sensors.looked) as f32;
        let passed = if passed > 0. { passed } else { 0.1 };
        self.sensors.looked = now;
        let tests = std::mem::take(&mut self.sensors.tests);
        for (&id, sensor) in &mut self.sensors.made {
            let body = self.dynamic.get(&sensor.target);
            let Some(body) = body.and_then(|body| self.bodies.get(*body)) else {
                continue;
            };
            let mut tell = |output, value| readings.push(Reading { id, output, value });
            match &mut sensor.kind {
                Kind::Speed(false) => {}
                Kind::Speed(true) => {
                    let speed = |axis: Vec3| body.linvel().dot(axis) / SCALE;
                    let speed = sensor.axis.map_or(1., speed);
                    if speed != sensor.last {
                        tell("Velocity", Some(speed));
                        sensor.last = speed;
                    }
                }
                Kind::Spin(spin) => {
                    let spinning = body.angvel();
                    let turned = body.rotation().angle_between(spin.stood).to_degrees();
                    // An object that spins in name only (it hardly turned) stands still.
                    let now_spin = if turned / passed < spinning.length().to_degrees() * 0.01 {
                        0.
                    } else {
                        spin.stood = *body.rotation();
                        let along = sensor.axis.map(|axis| spinning.dot(axis));
                        along.unwrap_or_else(|| spinning.length()).to_degrees()
                    };
                    if tests.contains(&id) {
                        let compared = spin.compare(now_spin);
                        outputs(compared)
                            .iter()
                            .for_each(|output| tell(output, None));
                    }
                    if now_spin != sensor.last {
                        tell("AngularVelocity", Some(now_spin));
                        sensor.last = now_spin;
                    }
                    if let Some(compared) = spin.think(now_spin, now) {
                        outputs(compared)
                            .iter()
                            .for_each(|output| tell(output, None));
                    }
                }
            }
        }
        readings
    }

    pub(super) fn sensor_ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.sensors.made.keys().copied()
    }

    pub(super) fn remove_sensor(&mut self, id: usize) {
        self.sensors.made.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spin_is_told_when_it_has_held_for_the_interval() {
        let mut spin = Spin {
            threshold: 400.,
            interval: 0.2,
            stood: Quat::IDENTITY,
            seen: None,
            told: None,
            due: None,
        };
        // What it sees first is not told.
        assert_eq!(spin.think(0., 0.), None);
        assert_eq!(spin.think(0., 5.), None);
        assert_eq!(spin.think(500., 6.), None);
        assert_eq!(spin.think(500., 6.1), None);
        assert_eq!(spin.think(500., 6.21), Some(Ordering::Greater));
        assert_eq!(spin.think(500., 7.), None);
        // A short stop does not count, and coming back is no news.
        assert_eq!(spin.think(0., 8.), None);
        assert_eq!(spin.think(500., 8.1), None);
        assert_eq!(spin.think(500., 9.), None);
        assert_eq!(spin.think(0., 10.), None);
        assert_eq!(spin.think(0., 10.3), Some(Ordering::Less));
        assert_eq!(spin.think(400., 11.), None);
        assert_eq!(spin.think(400., 11.3), Some(Ordering::Equal));
    }
}
