//! Isolated save and reload decisions (DESIGN 14z-z79). These issue requests only.
//! Source SDK game/server/logicentities.cpp, triggers.cpp, gameinterface.cpp and player.cpp.

use crate::entities::number;
use crate::player_damage::{ScreenFade, FFADE_OUT};
use anyhow::{ensure, Context, Result};
use modkit_core::{movement::TICK, Entity};

#[cfg(test)]
mod tests;

/// One logic_autosave. SetMinHitpointsThreshold changes only the capture threshold.
#[derive(Clone, Copy, Debug)]
pub struct Autosave {
    pub minimum_hit_points: i32,
    commit_health: i32,
    new_level_unit: bool,
}

impl Autosave {
    pub fn from_entity(entity: &Entity) -> Option<Self> {
        (entity.class() == "logic_autosave").then(|| Self::settings(entity))
    }

    fn settings(entity: &Entity) -> Self {
        Self {
            minimum_hit_points: number(entity, "MinimumHitPoints", 0.) as i32,
            commit_health: number(entity, "MinHitPointsToCommit", 0.) as i32,
            new_level_unit: number(entity, "NewLevelUnit", 0.) != 0.,
        }
    }

    /// Ordinary Save has no trigger-level health check.
    pub fn save(self) -> Vec<Request> {
        let mut requests = Vec::new();
        self.begin_unit(&mut requests);
        requests.push(Request::Save);
        requests
    }

    fn begin_unit(self, requests: &mut Vec<Request>) {
        if self.new_level_unit {
            requests.push(Request::NewLevelUnit);
        }
    }
}

/// Single-player trigger_autosave. The caller supplies eligible touches while enabled.
#[derive(Debug)]
pub struct TouchAutosave {
    settings: Autosave,
    delay: f64,
    consumed: bool,
}

impl TouchAutosave {
    pub fn from_entity(entity: &Entity) -> Option<Self> {
        (entity.class() == "trigger_autosave").then(|| Self {
            settings: Autosave::settings(entity),
            delay: number(entity, "DangerousTimer", 0.) as f64,
            consumed: false,
        })
    }

    pub fn consumed(&self) -> bool {
        self.consumed
    }

    /// None denotes a non-player contact. Remove a consumed trigger even if health blocked capture.
    pub fn touch(
        &mut self,
        state: &mut DangerousSave,
        player: Option<Player>,
        now: f64,
    ) -> Result<Vec<Request>> {
        let Some(player) = player.filter(|_| !self.consumed) else {
            return Ok(Vec::new());
        };
        let requests = if self.delay == 0. {
            self.settings.save()
        } else {
            // This brush sets only the shared deadline. A logic_autosave can have
            // supplied a commit threshold for the previous, still pending candidate.
            let mut settings = self.settings;
            settings.commit_health = state.pending.map_or(0, |p| p.commit_health);
            state.request(settings, player, now, self.delay)?
        };
        self.consumed = true;
        Ok(requests)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub health: i32,
    /// The SDK uses zero for no recorded death.
    pub death_time: f64,
    pub ending: bool,
}

impl Player {
    fn alive(self, now: f64) -> bool {
        self.death_time == 0. || self.death_time > now
    }
}

/// A promotion identifies the earlier candidate even when a new one follows immediately.
/// A writer may publish only a successfully staged candidate of the same generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Start a fresh transition history in this game's own save data.
    NewLevelUnit,
    Save,
    Stage {
        generation: u64,
    },
    Promote(u64),
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    generation: u64,
    deadline: f64,
    commit_health: i32,
}

/// All logic_autosave and trigger_autosave entities share a single pending safety check.
#[derive(Debug, Default)]
pub struct DangerousSave {
    generation: u64,
    pending: Option<Candidate>,
}

impl DangerousSave {
    /// SaveDangerous can declare a previous candidate safe even when the new
    /// request cannot capture. The order of the returned requests matters.
    pub fn request(
        &mut self,
        trigger: Autosave,
        player: Player,
        now: f64,
        delay: f64,
    ) -> Result<Vec<Request>> {
        let deadline = now + delay;
        ensure!(deadline.is_finite(), "invalid autosave deadline");
        let capture = player.health >= trigger.minimum_hit_points;
        ensure!(
            !capture || self.generation < u64::MAX,
            "autosave generation exhausted"
        );
        let mut requests = Vec::new();
        if let Some(old) = self.pending {
            if now <= old.deadline && player.alive(now) {
                requests.push(Request::Promote(old.generation));
                self.pending = None;
            }
        }
        trigger.begin_unit(&mut requests);
        if capture {
            self.generation += 1;
            requests.push(Request::Stage {
                generation: self.generation,
            });
            // A zero absolute deadline is the server's inactive sentinel.
            self.pending = (deadline != 0.).then_some(Candidate {
                generation: self.generation,
                deadline,
                commit_health: trigger.commit_health,
            });
        }
        Ok(requests)
    }

    /// Normal expiry is strictly after the deadline and consumes the check
    /// even if the player is missing, dead, ending the game or below threshold.
    pub fn expire(&mut self, now: f64, player: Option<Player>) -> Option<Request> {
        let due = self.pending.filter(|p| p.deadline < now)?;
        self.pending = None;
        let player = player?;
        (player.alive(now) && !player.ending && player.health >= due.commit_health)
            .then_some(Request::Promote(due.generation))
    }

    pub fn write_failed(&mut self, generation: u64) {
        if self.pending.is_some_and(|p| p.generation == generation) {
            self.pending = None;
        }
    }
}

/// One timer per player_loadsaved entity, including entities with the same name.
#[derive(Debug, Default)]
pub struct Reload {
    due: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReloadStart {
    pub fade: ScreenFade,
    /// Suppress control, saving and AI targeting without pausing the simulation.
    pub freeze_player: bool,
}

impl Reload {
    /// A repeated Reload replaces this entity's think and starts a fresh fade.
    /// The caller supplies the current render color, including any earlier inputs.
    pub fn begin(
        &mut self,
        entity: &Entity,
        color: [u8; 4],
        tick: u64,
        local_player: bool,
        autosave: &mut DangerousSave,
    ) -> Result<ReloadStart> {
        ensure!(entity.class() == "player_loadsaved", "wrong reload entity");
        // SetNextThink uses the nearest tick. Fade and hold are independent durations.
        let delay = (number(entity, "loadtime", 0.) / TICK).round();
        ensure!(
            delay.is_finite() && delay < u64::MAX as f32,
            "invalid reload delay"
        );
        let due = tick
            .checked_add(delay as u64)
            .context("reload tick overflow")?;
        self.due = Some(due);
        if local_player {
            autosave.pending = None;
        }
        Ok(ReloadStart {
            fade: ScreenFade::new(
                color,
                number(entity, "duration", 0.),
                number(entity, "holdtime", 0.),
                FFADE_OUT,
            ),
            freeze_player: local_player,
        })
    }

    /// Request the last committed usable save once. Deathmatch consumes the
    /// timer without requesting a reload.
    pub fn take_due(&mut self, tick: u64, deathmatch: bool) -> bool {
        self.due.take_if(|due| *due <= tick).is_some() && !deathmatch
    }
}
