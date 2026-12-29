//! env_spark (Source SDK `game/server/EnvSpark.cpp` CEnvSpark): electric sparks at the
//! entity, every 0.1 + RandomFloat(0, MaxDelay) s while sparking, each with the `DoSpark`
//! sound (unless SF_SPARK_SILENT), OnSpark and, with SF_SPARK_GLOW, a `sprites/glow01`
//! temp sprite. The bursts go to the host as [`Burst`]s for FX_ElectricSpark.
//!
//! The think follows CBaseEntity: a think pending when its function is cleared (StopSpark)
//! still runs out, so ToggleSpark right after StopSpark stops again; Spawn schedules a think
//! 0.1-1.6 s ahead even without SF_SPARK_START_ON, so an unstarted spark toggles to Stop.
use crate::entities::number;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

const START_ON: u32 = 64;
const GLOW: u32 = 128;
const SILENT: u32 = 256;
const DIRECTIONAL: u32 = 512;
/// What DoSpark plays, for the map's sound preload.
pub const SOUND: &str = "DoSpark";
/// The glow temp sprite (te GlowSprite: life 0.2 s, scale 1.5, brightness 25).
pub const GLOW_MATERIAL: &str = "sprites/glow01";
/// Bursts kept for the host, which reads those newer than the last serial it drew.
const KEEP: f64 = 0.25;

#[derive(Clone, Debug)]
struct Spark {
    max_delay: f32,
    magnitude: u32,
    trail: u32,
    flags: u32,
    sparking: bool,
    next_think: Option<f64>,
}

/// One FX_ElectricSpark the host draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub serial: u64,
    pub time: f64,
    pub position: Vec3,
    /// The entity's forward with SF_SPARK_DIRECTIONAL, else zero (the server always passes
    /// a direction, so the client normalizes it).
    pub direction: Vec3,
    pub magnitude: u32,
    pub trail: u32,
    pub glow: bool,
}

#[derive(Clone, Debug, Default)]
pub struct EnvSparks {
    sparks: BTreeMap<usize, Spark>,
    seed: u64,
    serial: u64,
    pub bursts: Vec<Burst>,
}

impl EnvSparks {
    fn random(&mut self, high: f32) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 40) as f32 / (1u64 << 24) as f32 * high
    }

    pub fn spawn(&mut self, world: &World, time: f64) {
        self.sparks.clear();
        self.bursts.clear();
        for id in 0..world.entities.len() {
            self.spawn_at(world, id, time);
        }
    }

    /// `spawn` for entity `id`, when it is an env_spark (one that came after the map loaded).
    pub(crate) fn spawn_at(&mut self, world: &World, id: usize, time: f64) {
        let e = &world.entities[id];
        if e.class() != "env_spark" {
            return;
        }
        let flags = number(e, "spawnflags", 0.) as u32;
        let spark = Spark {
            max_delay: number(e, "MaxDelay", 0.).max(0.),
            magnitude: number(e, "Magnitude", 1.).max(0.) as u32,
            trail: number(e, "TrailLength", 1.).max(0.) as u32,
            flags,
            sparking: flags & START_ON != 0,
            next_think: Some(time + 0.1 + f64::from(self.random(1.5))),
        };
        self.sparks.insert(id, spark);
    }

    /// StartSpark, StopSpark, ToggleSpark and SparkOnce; `Some` when the input sparks now.
    pub fn input(&mut self, id: usize, input: &str, time: f64) -> Option<bool> {
        let spark = self.sparks.get_mut(&id)?;
        match input {
            "startspark" => start(spark, time),
            "stopspark" => spark.sparking = false,
            "togglespark" if spark.next_think.is_none() => start(spark, time),
            "togglespark" => spark.sparking = false,
            "sparkonce" => {
                spark.next_think = None;
                return Some(true);
            }
            _ => return None,
        }
        Some(false)
    }

    /// Runs due thinks; `fired` gets each spark that sparked.
    pub fn think(&mut self, time: f64, mut fired: impl FnMut(usize)) {
        self.bursts.retain(|b| time - b.time < KEEP);
        let due: Vec<usize> = self
            .sparks
            .iter()
            .filter(|(_, s)| s.next_think.is_some_and(|at| at <= time))
            .map(|(&id, _)| id)
            .collect();
        for id in due {
            let Some(spark) = self.sparks.get_mut(&id) else {
                continue;
            };
            spark.next_think = None;
            if !spark.sparking {
                continue;
            }
            let delay = spark.max_delay;
            let next = time + 0.1 + f64::from(self.random(delay));
            if let Some(spark) = self.sparks.get_mut(&id) {
                spark.next_think = Some(next);
            }
            fired(id);
        }
    }

    /// SparkThink's effect for spark `id` at `position`, facing `forward`.
    pub fn burst(&mut self, id: usize, position: Vec3, forward: Vec3, time: f64) {
        let Some(spark) = self.sparks.get(&id) else {
            return;
        };
        self.serial += 1;
        self.bursts.push(Burst {
            serial: self.serial,
            time,
            position,
            direction: if spark.flags & DIRECTIONAL != 0 {
                forward
            } else {
                Vec3::ZERO
            },
            magnitude: spark.magnitude,
            trail: spark.trail,
            glow: spark.flags & GLOW != 0,
        });
    }

    /// One spark at `position` that no env_spark makes (DoSpark with magnitude and trail 1, all
    /// round); returns when a source of them sparks next (CBaseButton::ButtonSpark).
    pub(crate) fn single(&mut self, position: Vec3, time: f64) -> f64 {
        self.serial += 1;
        self.bursts.push(Burst {
            serial: self.serial,
            time,
            position,
            direction: Vec3::ZERO,
            magnitude: 1,
            trail: 1,
            glow: false,
        });
        time + 0.1 + f64::from(self.random(1.5))
    }

    /// Whether spark `id` plays `DoSpark`.
    pub fn sounds(&self, id: usize) -> bool {
        self.sparks.get(&id).is_some_and(|s| s.flags & SILENT == 0)
    }
}

fn start(spark: &mut Spark, time: f64) {
    spark.sparking = true;
    spark.next_think = Some(time);
}

impl crate::entities::Scene {
    /// env_spark thinks: bursts, `DoSpark` and OnSpark.
    pub(crate) fn think_sparks(&mut self) {
        let mut fired = Vec::new();
        self.env_sparks.think(self.time, |id| fired.push(id));
        for id in fired {
            self.spark_now(id);
        }
    }

    /// DoSpark at the spark's center, then OnSpark.
    pub(crate) fn spark_now(&mut self, id: usize) {
        let Some(state) = self.states.get(id).filter(|s| !s.killed) else {
            return;
        };
        let (origin, forward) = (state.origin, state.rotation * Vec3::X);
        self.env_sparks.burst(id, origin, forward, self.time);
        if self.env_sparks.sounds(id) {
            self.sounds.push(crate::sounds::SoundRequest {
                origin: Some(origin),
                emitter: Some(crate::sounds::entity_emitter(id)),
                ..SOUND.into()
            });
        }
        self.fire(id, "OnSpark", id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    fn world(flags: &str, delay: &str) -> World {
        World {
            entities: vec![Entity {
                properties: [
                    ("classname", "env_spark"),
                    ("spawnflags", flags),
                    ("MaxDelay", delay),
                    ("Magnitude", "2"),
                ]
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            }],
            ..Default::default()
        }
    }

    fn fires(sparks: &mut EnvSparks, time: f64) -> usize {
        let mut n = 0;
        sparks.think(time, |_| n += 1);
        n
    }

    #[test]
    fn start_on_sparks_after_the_spawn_delay_then_every_max_delay() {
        let mut sparks = EnvSparks::default();
        sparks.spawn(&world("64", "2"), 0.);
        let first = sparks.sparks[&0].next_think.unwrap();
        assert!((0.1..=1.6).contains(&first));
        assert_eq!(fires(&mut sparks, first), 1);
        let next = sparks.sparks[&0].next_think.unwrap() - first;
        assert!((0.1..=2.1).contains(&next));
        assert_eq!(sparks.input(0, "stopspark", first), Some(false));
        assert_eq!(fires(&mut sparks, first + 3.), 0);
    }

    #[test]
    fn toggle_on_an_unstarted_spark_stops_first_like_retail() {
        let mut sparks = EnvSparks::default();
        sparks.spawn(&world("0", "0"), 0.);
        assert_eq!(fires(&mut sparks, 0.05), 0);
        sparks.input(0, "togglespark", 0.05);
        assert_eq!(fires(&mut sparks, 2.), 0, "the spawn think runs out");
        sparks.input(0, "togglespark", 2.);
        assert_eq!(fires(&mut sparks, 2.), 1);
    }

    #[test]
    fn spark_once_sparks_without_scheduling() {
        let mut sparks = EnvSparks::default();
        sparks.spawn(&world("64", "0"), 0.);
        assert_eq!(sparks.input(0, "sparkonce", 0.), Some(true));
        assert_eq!(fires(&mut sparks, 5.), 0);
        assert_eq!(sparks.input(0, "bogus", 0.), None);
    }

    #[test]
    fn bursts_carry_magnitude_direction_and_glow() {
        let mut sparks = EnvSparks::default();
        sparks.spawn(&world("640", "0"), 0.);
        sparks.burst(0, Vec3::ONE, Vec3::Y, 1.);
        let burst = sparks.bursts[0];
        assert_eq!(
            (burst.magnitude, burst.direction, burst.glow),
            (2, Vec3::Y, true)
        );
        assert!(sparks.sounds(0));
        sparks.think(2., |_| {});
        assert!(sparks.bursts.is_empty(), "old bursts are dropped");
    }
}

#[cfg(test)]
mod scene_tests {
    use crate::entities::Scene;
    use glam::Vec3;
    use modkit_core::{Entity, World};

    #[test]
    fn spark_once_plays_do_spark_and_fires_on_spark() {
        let world = World {
            entities: vec![Entity {
                properties: [
                    ("classname", "env_spark"),
                    ("targetname", "zap"),
                    ("OnSpark", "zap,Kill,,0,-1"),
                ]
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.send_named("zap", "SparkOnce", "", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert_eq!(scene.env_sparks.bursts.len(), 1);
        assert!(scene.sounds.iter().any(|s| s.name == "DoSpark"));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert!(scene.states[0].killed, "OnSpark fired");
    }
}
