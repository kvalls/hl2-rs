//! `info_particle_system`: the particle systems that maps place and their logic starts and stops
//! (Source SDK server/particle_system.cpp, client/c_particle_system.cpp). The runtime is
//! [`crate::pcf_runtime`].
use crate::entities::{number, Scene};
use crate::pcf_runtime::{ControlPoints, Playing, Point};
use modkit_core::World;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const CLASS: &str = "info_particle_system";
/// Keys of placed systems in the runtime: this bit, the entity and which of its starts it is, so
/// that a new start is a new system while the last one's particles finish.
const OWNER: usize = 1 << 61;
/// The SDK's kMAXCONTROLPOINTS: `cpoint1` to `cpoint63`.
const POINTS: usize = 63;

#[derive(Clone, Debug, Default)]
pub struct PlacedSystems {
    systems: BTreeMap<usize, Placed>,
}

#[derive(Clone, Debug)]
struct Placed {
    /// `effect_name`, in small letters.
    system: Arc<str>,
    active: bool,
    starts: usize,
    /// The entities that are its control points, read when it starts.
    points: Vec<(usize, usize)>,
    /// It stands in the miniature sky.
    sky: bool,
}

/// The systems that a map's entities name.
pub fn names(world: &World) -> BTreeSet<String> {
    let placed = world.entities.iter().filter(|e| e.class() == CLASS);
    placed
        .filter_map(|e| e.get("effect_name"))
        .filter(|name| !name.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

impl Scene {
    /// CParticleSystem::Spawn and Activate. One without a name does nothing, as in the original.
    pub(crate) fn spawn_placed_system(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        let Some(name) = e.get("effect_name").filter(|name| !name.is_empty()) else {
            return;
        };
        let placed = Placed {
            system: name.to_ascii_lowercase().into(),
            active: false,
            starts: 0,
            points: Vec::new(),
            sky: world.background_entities.contains(&id),
        };
        self.placed_systems.systems.insert(id, placed);
        if number(e, "start_active", 0.) != 0. {
            self.start_placed_system(world, id);
        }
    }

    /// Start and Stop; false for any other input.
    pub(crate) fn placed_system_input(&mut self, world: &World, id: usize, input: &str) -> bool {
        match input {
            "start" => self.start_placed_system(world, id),
            "stop" => {
                if let Some(placed) = self.placed_systems.systems.get_mut(&id) {
                    placed.active = false;
                }
            }
            _ => return false,
        }
        true
    }

    /// StartParticleSystem: nothing when it runs already.
    fn start_placed_system(&mut self, world: &World, id: usize) {
        let off = |p: &&Placed| !p.active;
        if self.placed_systems.systems.get(&id).filter(off).is_none() {
            return;
        }
        let e = &world.entities[id];
        let points: Vec<_> = (1..=POINTS)
            .filter_map(|n| {
                let name = e.get(&format!("cpoint{n}"))?;
                Some((n, self.named_alive_entity(world, name)?))
            })
            .collect();
        if let Some(placed) = self.placed_systems.systems.get_mut(&id) {
            placed.active = true;
            placed.starts += 1;
            placed.points = points;
        }
    }

    /// The placed systems of this frame, at their entities' places. A stopped one is still
    /// followed until its particles are gone.
    pub fn placed_systems(&self) -> impl Iterator<Item = Playing<'_>> + '_ {
        let started = self.placed_systems.systems.iter();
        let started = started.filter(|(_, placed)| placed.starts > 0);
        started.filter_map(|(&id, placed)| {
            let at = |id: usize| {
                let state = self.states.get(id).filter(|s| !s.killed)?;
                Some(Point::new(state.origin, state.rotation))
            };
            let mut points = ControlPoints::placed(at(id)?);
            for &(number, entity) in &placed.points {
                if let Some(point) = at(entity) {
                    points.set(number, point);
                }
            }
            let key = OWNER | id << 16 | (placed.starts & 0xffff);
            Some(Playing {
                stopped: !placed.active,
                placed: true,
                sky: placed.sky,
                ..Playing::new(key, &placed.system, points)
            })
        })
    }
}

#[cfg(test)]
mod tests;
