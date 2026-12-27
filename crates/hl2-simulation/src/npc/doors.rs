//! Which entities of a map are doors, and what hangs on them.

use super::Controller;
use modkit_core::{Entity, World};

impl Controller {
    /// Doors that block a graph link do not invalidate it; NPCs open them on contact.
    pub fn set_doors(&mut self, world: &World) {
        self.doors = world
            .entities
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                matches!(
                    e.class(),
                    "prop_door_rotating" | "func_door" | "func_door_rotating"
                )
            })
            .map(|(id, _)| id)
            .collect();
        let names: Vec<_> = self
            .doors
            .iter()
            .filter_map(|&id| world.entities[id].get("targetname"))
            .collect();
        let hangs = |e: &Entity| e.get("parentname").is_some_and(|p| names.contains(&p));
        self.door_parts = (world.entities.iter().enumerate())
            .filter(|(_, e)| hangs(e))
            .map(|(id, _)| id)
            .collect();
    }
}
