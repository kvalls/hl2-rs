//! A template NPC that something else than a maker puts into the world (MapEntity_ParseEntity of
//! its template's data): a dropship lets its soldiers out.

use super::entity_makers::Copy;
use crate::entities::Scene;
use glam::{Quat, Vec3};

/// What becomes of the template asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brought {
    /// The map's own one, there now.
    Here(usize),
    /// It is out already: the host makes a copy.
    Copied,
    /// The map has none of that name.
    Missing,
}

impl Scene {
    /// Puts the template NPC of this name there. He stands where he is put: no floor drop.
    pub fn bring_template(&mut self, name: &str, (origin, rotation): (Vec3, Quat)) -> Brought {
        let Some(&id) = self.makers.templates.get(&name.to_lowercase()) else {
            return Brought::Missing;
        };
        if !self.makers.held.remove(&id) {
            self.makers.copies.push(Copy {
                source: id,
                origin,
                rotation,
            });
            return Brought::Copied;
        }
        self.makers.started.insert(id);
        self.makers.diagnostics.spawned += 1;
        let state = &mut self.states[id];
        (state.killed, state.visible, state.enabled) = (false, true, true);
        (state.origin, state.rotation) = (origin, rotation);
        Brought::Here(id)
    }
}
