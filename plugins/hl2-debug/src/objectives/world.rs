//! What the runner sees each frame, filled by the host adapter.
use glam::{Quat, Vec3};

/// Session totals of monotonic facts. The adapter folds each frame's raw values in with
/// [`CounterFold`], so a map load that restarts the raw counters never goes negative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Counters {
    /// Player rounds (`Inventory::shots`).
    pub shots: u64,
    /// Every launch by kind (grenade, bolt, missile, ball), NPCs included.
    pub launches: [u64; 4],
    /// The player's launches by kind.
    pub player_launches: [u64; 4],
    pub gibs: u64,
    pub launch_impacts: u64,
}

/// Raw per-map values as the host reports them this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RawCounters {
    pub shots: u64,
    pub launches: [u64; 4],
    pub gibs: u64,
    pub launch_impacts: u64,
}

/// Turns raw per-map counters into session totals: each sample adds its increase over the last
/// one, and a decrease is a reset (a new map), after which the new value counts from zero.
#[derive(Clone, Debug, Default)]
pub struct CounterFold {
    last: Option<RawCounters>,
    pub totals: Counters,
}
impl CounterFold {
    pub fn fold(&mut self, raw: RawCounters) {
        let step = |total: &mut u64, now: u64, last: Option<u64>| {
            *total += match last {
                Some(last) if now >= last => now - last,
                Some(_) => now,
                None => 0,
            };
        };
        let last = self.last;
        step(&mut self.totals.shots, raw.shots, last.map(|l| l.shots));
        step(&mut self.totals.gibs, raw.gibs, last.map(|l| l.gibs));
        step(
            &mut self.totals.launch_impacts,
            raw.launch_impacts,
            last.map(|l| l.launch_impacts),
        );
        for kind in 0..4 {
            let previous = last.map(|l| l.launches[kind]);
            step(
                &mut self.totals.launches[kind],
                raw.launches[kind],
                previous,
            );
        }
        self.last = Some(raw);
    }
    /// Player launches seen this frame (new player-owned projectile ids), by kind.
    pub fn add_player_launches(&mut self, launches: [u64; 4]) {
        for (total, added) in self.totals.player_launches.iter_mut().zip(launches) {
            *total += added;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub origin: Vec3,
    pub rotation: Quat,
}

/// An entity named by a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityRef<'a> {
    Name(&'a str),
    Id(usize),
}

/// Live entity poses; the adapter resolves names once per map.
pub trait EntityPoses {
    fn pose(&self, entity: EntityRef<'_>) -> Option<Pose>;
    fn killed_by(&self, _victim: &str, _attacker: &str) -> bool {
        false
    }
    /// Living entities, optionally only of `classname` and only named `targetname`.
    fn alive_count(&self, _classname: Option<&str>, _targetname: Option<&str>) -> usize {
        0
    }
    /// Each live remain (gib) of an entity of `parent_classname`: its id, centre and whether the
    /// player holds it now.
    fn for_each_remain(&self, _parent_classname: &str, _visit: &mut dyn FnMut(usize, Vec3, bool)) {}
}
/// No entities (tests and frames without gameplay).
pub struct NoEntities;
impl EntityPoses for NoEntities {
    fn pose(&self, _entity: EntityRef<'_>) -> Option<Pose> {
        None
    }
}

/// One frame of the world.
pub struct WorldSnapshot<'a> {
    pub map: &'a str,
    /// The world runs for the player: not loading, paused, a menu background, in a transition,
    /// dead or held by a freezing camera, with no console or menu open.
    pub live: bool,
    pub eye: Vec3,
    /// Source degrees.
    pub yaw: f32,
    pub pitch: f32,
    pub flashlight: bool,
    pub active_weapon: &'a str,
    pub owned_weapons: usize,
    pub counters: Counters,
    /// Classes of the runtime entities created since the session started, in order.
    pub spawned: &'a [String],
    /// `(weapon class, victim class)` for each player bullet/melee kill since tracking began.
    pub kills: &'a [(String, String)],
    /// Rolling 1 s FPS from the HUD timer when positive and finite.
    pub fps: Option<f64>,
    pub entities: &'a dyn EntityPoses,
}

/// The profiler facts the runner uses, from the host's profiling status.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Profiling {
    /// `--profile` stage samples are being recorded (after their warm-up).
    pub stages_recording: bool,
    /// `--profile` runs (otherwise `after_profile_warmup` starts with gameplay).
    pub stages_present: bool,
    /// Time since stage samples started.
    pub stage_elapsed: std::time::Duration,
    /// Samples kept so far: the `pipeline_compiles` and `cpu_stages` join key.
    pub stage_sample: Option<usize>,
    pub trace: Option<TraceFacts>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TraceFacts {
    pub recording: bool,
    pub finished: bool,
    pub elapsed: std::time::Duration,
    pub bytes: Option<u64>,
}

/// When something happened: the runner never reads a clock itself. `now` is monotonic
/// virtual time (scene seconds accumulated by the adapter across maps), so deadlines and
/// holds measure game time and follow `--timescale`; it never advances while the world is
/// frozen, paused or loading because scene time does not either.
#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    pub now: std::time::Duration,
    pub unix_seconds: f64,
    /// Frames the adapter has seen.
    pub frame: u64,
}
