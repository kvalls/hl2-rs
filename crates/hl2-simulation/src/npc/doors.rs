//! The doors of a map: what hangs on them, and which of them open for somebody who walks up to one.

use super::Controller;
use modkit_core::{Entity, World};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Doors {
    /// Entities that routes may pass through by opening them.
    all: BTreeSet<usize>,
    /// What hangs on a door, such as its window panes, and that door.
    parts: BTreeMap<usize, usize>,
    /// The doors that stay as they are.
    stay: Vec<usize>,
}
impl Doors {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    pub fn contains(&self, entity: usize) -> bool {
        self.all.contains(&entity)
    }
    /// Whether a walk goes on up to `entity`: a door that will open, or what hangs on one. Any
    /// other door is an obstacle to walk around, such as the leaf of an open sliding door.
    pub fn will_open(&self, entity: usize) -> bool {
        let door = self.parts.get(&entity).copied().unwrap_or(entity);
        self.contains(door) && !self.stay.contains(&door)
    }
    pub fn with_parts(&self) -> Vec<usize> {
        self.all.iter().chain(self.parts.keys()).copied().collect()
    }
}

impl Controller {
    /// Doors that block a graph link do not invalidate it; NPCs open them on contact.
    pub fn set_doors(&mut self, world: &World) {
        let is_door = |e: &Entity| {
            matches!(
                e.class(),
                "prop_door_rotating" | "func_door" | "func_door_rotating"
            )
        };
        let entities = || world.entities.iter().enumerate();
        let all: BTreeSet<_> = entities()
            .filter(|(_, e)| is_door(e))
            .map(|(id, _)| id)
            .collect();
        let named = |name: &str| {
            let is = |id: &&usize| world.entities[**id].get("targetname") == Some(name);
            all.iter().find(is).copied()
        };
        let parts = entities()
            .filter_map(|(id, e)| Some((id, named(e.get("parentname")?)?)))
            .collect();
        self.doors = Doors {
            all,
            parts,
            stay: Vec::new(),
        };
    }

    /// Before the goals move: the doors that will not open for somebody who walks up to them.
    pub fn see_doors(&mut self, stays: impl Fn(usize) -> bool) {
        let Doors { all, stay, .. } = &mut self.doors;
        stay.clear();
        stay.extend(all.iter().copied().filter(|door| stays(*door)));
    }
}
