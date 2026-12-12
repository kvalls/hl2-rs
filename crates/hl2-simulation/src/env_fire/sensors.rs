//! env_firesource (CEnvFireSource: every 0.25 s, `firedamage · 0.25` heat to every env_fire,
//! lit or not, within `fireradius`) and env_firesensor (CEnvFireSensor: OnHeatLevelStart once
//! the burning fires within `fireradius` held `heatlevel` for `heattime`, OnHeatLevelEnd when
//! they drop below it or the sensor is disabled), Source SDK `game/server/fire.cpp`.
use super::{Event, FireWorld};
use crate::entities::number;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// FIRESOURCE_THINK_TIME.
const SOURCE_THINK: f64 = 0.25;
const START_ON: u32 = 1;

#[derive(Clone, Debug)]
struct Source {
    radius: f32,
    damage: f32,
    position: Vec3,
    next_think: Option<f64>,
}

#[derive(Clone, Debug)]
struct Sensor {
    radius: f32,
    level: f32,
    time: f32,
    position: Vec3,
    at_level: bool,
    level_time: f32,
    next_think: Option<f64>,
}

impl Sensor {
    /// The think interval: a quarter of `heattime`, at least 0.1 s.
    fn interval(&self) -> f32 {
        (self.time * 0.25).max(0.1)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sensors {
    sources: BTreeMap<usize, Source>,
    sensors: BTreeMap<usize, Sensor>,
    /// The time of this tick's think, for [`Sensors::due_spheres`].
    now: f64,
}

impl Sensors {
    pub(super) fn spawn(&mut self, world: &World) {
        self.sources.clear();
        self.sensors.clear();
        for (id, e) in world.entities.iter().enumerate() {
            let on = number(e, "spawnflags", 0.) as u32 & START_ON != 0;
            let position =
                modkit_core::parse_vec3(e.get("origin").unwrap_or("0 0 0")).unwrap_or_default();
            let next_think = on.then_some(0.);
            match e.class() {
                "env_firesource" => {
                    let source = Source {
                        radius: number(e, "fireradius", 0.),
                        damage: number(e, "firedamage", 0.),
                        position,
                        next_think,
                    };
                    self.sources.insert(id, source);
                }
                "env_firesensor" => {
                    let sensor = Sensor {
                        radius: number(e, "fireradius", 0.),
                        level: number(e, "heatlevel", 0.),
                        time: number(e, "heattime", 0.),
                        position,
                        at_level: false,
                        level_time: 0.,
                        next_think,
                    };
                    self.sensors.insert(id, sensor);
                }
                _ => {}
            }
        }
    }

    /// Enable (TurnOn) and Disable (TurnOff) of a source or sensor.
    pub(super) fn input(
        &mut self,
        id: usize,
        input: &str,
        time: f64,
        events: &mut Vec<Event>,
    ) -> bool {
        if let Some(source) = self.sources.get_mut(&id) {
            match input {
                "enable" if source.next_think.is_none() => source.next_think = Some(time),
                "enable" => {}
                "disable" => source.next_think = None,
                _ => return false,
            }
            return true;
        }
        let Some(sensor) = self.sensors.get_mut(&id) else {
            return false;
        };
        match input {
            "enable" if sensor.next_think.is_none() => {
                sensor.next_think = Some(time);
                sensor.at_level = false;
                sensor.level_time = 0.;
            }
            "enable" => {}
            "disable" => {
                if sensor.next_think.take().is_some() && sensor.at_level {
                    sensor.at_level = false;
                    events.push(Event::Output(id, "OnHeatLevelEnd"));
                }
            }
            _ => return false,
        }
        true
    }

    /// Whether a source or sensor is on.
    pub(super) fn active(&self) -> bool {
        self.sources.values().any(|s| s.next_think.is_some())
            || self.sensors.values().any(|s| s.next_think.is_some())
    }

    pub(super) fn follow(&mut self, world: &impl FireWorld) {
        self.sources
            .retain(|&id, s| world.origin(id).map(|o| s.position = o).is_some());
        self.sensors
            .retain(|&id, s| world.origin(id).map(|o| s.position = o).is_some());
    }

    /// The sources due now: (origin, radius, heat) for FireSystem_GetFiresInSphere.
    pub(super) fn think_sources(&mut self, now: f64) -> Vec<(Vec3, f32, f32)> {
        self.now = now;
        let mut heat = Vec::new();
        for source in self.sources.values_mut() {
            if source.next_think.is_some_and(|at| at <= now) {
                source.next_think = Some(now + SOURCE_THINK);
                heat.push((
                    source.position,
                    source.radius,
                    source.damage * SOURCE_THINK as f32,
                ));
            }
        }
        heat
    }

    /// The sensors due this tick: (id, origin, radius).
    pub(super) fn due_spheres(&self) -> impl Iterator<Item = (usize, Vec3, f32)> + '_ {
        let now = self.now;
        self.sensors
            .iter()
            .filter(move |(_, s)| s.next_think.is_some_and(|at| at <= now))
            .map(|(&id, s)| (id, s.position, s.radius))
    }

    /// CEnvFireSensor::Think for each due sensor given its summed heat.
    pub(super) fn think_sensors(
        &mut self,
        now: f64,
        levels: Vec<(usize, f32)>,
        events: &mut Vec<Event>,
    ) {
        for (id, heat) in levels {
            let Some(sensor) = self.sensors.get_mut(&id) else {
                continue;
            };
            let interval = sensor.interval();
            sensor.next_think = Some(now + f64::from(interval));
            if heat >= sensor.level {
                sensor.level_time += interval;
                if sensor.level_time >= sensor.time && !sensor.at_level {
                    sensor.at_level = true;
                    events.push(Event::Output(id, "OnHeatLevelStart"));
                }
            } else {
                sensor.level_time = 0.;
                if sensor.at_level {
                    sensor.at_level = false;
                    events.push(Event::Output(id, "OnHeatLevelEnd"));
                }
            }
        }
    }
}
