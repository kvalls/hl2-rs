//! The entity I/O block of a same-map save (DESIGN 14z-z79). No file access or live load path.
//! A save slot here is an index in the saved entity table, including deleted entities.
use super::{Output, Pending, Scene};
use anyhow::{ensure, Context, Result};
use glam::Vec3;
use serde::{Deserialize, Serialize};

mod table;
pub mod triggers;
pub use table::EntitySnapshot;

const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IoSnapshot {
    version: u32,
    game: String,
    map: String,
    tick: u64,
    time: f64,
    outputs: Vec<Vec<Connection>>,
    sequence: u64,
    inputs: Vec<Input>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    delay: f64,
    sequence: u64,
    action: Action,
    caller: Participant,
    activator: Participant,
    opener: Option<Vec3>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Connection {
    name: String,
    action: Action,
    delay: f64,
    remaining: i32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    target: Target,
    input: String,
    parameter: String,
}

#[derive(Debug, Serialize, Deserialize)]
enum Target {
    Direct(Participant),
    Named(String),
}

/// The current queue represents the player by usize::MAX. Keep that value off disk.
#[derive(Debug, Serialize, Deserialize)]
enum Participant {
    Player,
    Entity(u32),
}

impl Participant {
    fn capture(id: usize, entities: u32) -> Result<Self> {
        if id == usize::MAX {
            return Ok(Self::Player);
        }
        ensure!(id < entities as usize, "missing input participant");
        Ok(Self::Entity(id as u32))
    }

    fn resolve(&self, slots: &[usize]) -> Result<usize> {
        match self {
            Self::Player => Ok(usize::MAX),
            Self::Entity(id) => slots
                .get(*id as usize)
                .copied()
                .context("missing saved entity"),
        }
    }
}

fn direct_target(target: &str) -> Option<usize> {
    target.strip_prefix('#')?.parse().ok()
}

impl Action {
    fn capture(target: &str, input: &str, parameter: &str, entities: u32) -> Result<Self> {
        let target = match direct_target(target) {
            Some(id) => Target::Direct(Participant::capture(id, entities)?),
            None => Target::Named(target.to_owned()),
        };
        Ok(Self {
            target,
            input: input.to_owned(),
            parameter: parameter.to_owned(),
        })
    }

    fn target(&self, slots: &[usize]) -> Result<String> {
        match &self.target {
            Target::Direct(id) => Ok(format!("#{}", id.resolve(slots)?)),
            Target::Named(name) => {
                ensure!(direct_target(name).is_none(), "unmapped direct input");
                Ok(name.clone())
            }
        }
    }
}

impl Connection {
    fn capture(o: &Output, entities: u32) -> Result<Self> {
        Ok(Self {
            name: o.name.clone(),
            action: Action::capture(&o.target, &o.input, &o.parameter, entities)?,
            delay: o.delay,
            remaining: o.remaining,
        })
    }

    fn resolve(&self, slots: &[usize]) -> Result<Output> {
        ensure!(
            self.delay.is_finite() && self.delay >= 0.,
            "invalid output delay"
        );
        Ok(Output {
            name: self.name.clone(),
            target: self.action.target(slots)?,
            input: self.action.input.clone(),
            parameter: self.action.parameter.clone(),
            delay: self.delay,
            remaining: self.remaining,
        })
    }
}

impl Input {
    fn capture(p: &Pending, time: f64, entities: u32) -> Result<Self> {
        Ok(Self {
            delay: p.due - time,
            sequence: p.sequence,
            action: Action::capture(&p.target, &p.input, &p.parameter, entities)?,
            caller: Participant::capture(p.caller, entities)?,
            activator: Participant::capture(p.activator, entities)?,
            opener: p.opener,
        })
    }

    fn resolve(&self, now: f64, slots: &[usize]) -> Result<Pending> {
        let due = now + self.delay;
        ensure!(due.is_finite(), "input deadline overflow");
        Ok(Pending {
            due,
            sequence: self.sequence,
            target: self.action.target(slots)?,
            input: self.action.input.clone(),
            parameter: self.action.parameter.clone(),
            caller: self.caller.resolve(slots)?,
            activator: self.activator.resolve(slots)?,
            opener: self.opener,
        })
    }
}

impl IoSnapshot {
    pub fn clock(&self) -> (u64, f64) {
        (self.tick, self.time)
    }

    /// Capture after the tick completes. The saved table has one slot per scene state.
    pub fn capture(scene: &Scene, game: &str, tick: u64) -> Result<Self> {
        let entities = u32::try_from(scene.states.len())?;
        let outputs = scene
            .states
            .iter()
            .map(|state| {
                state
                    .outputs
                    .iter()
                    .map(|o| Connection::capture(o, entities))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<_>>()?;
        let inputs = scene
            .queue
            .iter()
            .map(|p| Input::capture(p, scene.time, entities))
            .collect::<Result<_>>()?;
        let block = Self {
            version: VERSION,
            game: game.to_owned(),
            map: scene.map.clone(),
            tick,
            time: scene.time,
            outputs,
            sequence: scene.sequence,
            inputs,
        };
        block.validate()?;
        Ok(block)
    }

    fn validate(&self) -> Result<()> {
        ensure!(self.version == VERSION, "unknown input block version");
        ensure!(
            !self.game.is_empty() && !self.map.is_empty(),
            "missing game or map"
        );
        ensure!(self.time.is_finite(), "invalid saved clock");
        // Keep the high bit free on load. One input can enqueue many outputs, so
        // accepting a counter one short of wrapping would still break ordering.
        ensure!(self.sequence <= u64::MAX / 2, "input sequence exhausted");
        let mut previous = 0;
        for input in &self.inputs {
            ensure!(
                input.sequence > previous && input.sequence <= self.sequence,
                "invalid input order"
            );
            ensure!(
                input.delay.is_finite() && (self.time + input.delay).is_finite(),
                "invalid input delay"
            );
            ensure!(input.opener.is_none_or(Vec3::is_finite), "invalid opener");
            previous = input.sequence;
        }
        Ok(())
    }

    /// Restore into a staged scene after spawning its entities. The caller supplies one new index
    /// per saved slot. Check the entire block before replacing any startup inputs in the candidate.
    pub fn restore_into(&self, scene: &mut Scene, game: &str, slots: &[usize]) -> Result<()> {
        self.validate()?;
        ensure!(
            game == self.game && scene.map == self.map,
            "wrong game or map"
        );
        ensure!(scene.time.is_finite(), "invalid destination clock");
        ensure!(
            slots.len() == self.outputs.len() && slots.len() == scene.states.len(),
            "incomplete entity table"
        );
        let mut seen = vec![false; scene.states.len()];
        for &id in slots {
            let used = seen.get_mut(id).context("invalid destination entity")?;
            ensure!(!*used, "aliased destination entity");
            *used = true;
        }
        let queue = self
            .inputs
            .iter()
            .map(|input| input.resolve(scene.time, slots))
            .collect::<Result<_>>()?;
        // A fired connection may have no uses left while one of its delayed actions is pending.
        // Recreate each list in order, including runtime additions, before committing either half.
        let outputs = self
            .outputs
            .iter()
            .map(|list| {
                list.iter()
                    .map(|o| o.resolve(slots))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        for (&id, list) in slots.iter().zip(outputs) {
            scene.states[id].outputs = list;
        }
        scene.queue = queue;
        scene.sequence = self.sequence;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
