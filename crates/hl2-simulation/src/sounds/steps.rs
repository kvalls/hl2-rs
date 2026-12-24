//! Footsteps the server plays: the animations of a few characters step with NPC_EVENT_LEFTFOOT and
//! NPC_EVENT_RIGHTFOOT instead of client events (SDK HandleAnimEvent in
//! npc_vortigaunt_episodic.cpp, npc_citizen17.cpp, npc_monk.cpp, npc_barney.cpp, npc_stalker.cpp).

use super::footstep_name;
use modkit_core::{animation::ClipEvent, World};
use std::collections::BTreeSet;

/// Whether the event is a step, by number or by name: with the left foot?
pub(super) fn foot(event: &ClipEvent) -> Option<bool> {
    match (event.id, event.name.as_str()) {
        (2050, _) | (_, "AE_NPC_LEFTFOOT") => Some(true),
        (2051, _) | (_, "AE_NPC_RIGHTFOOT") => Some(false),
        _ => None,
    }
}

/// What a step of the entity's class sounds like.
pub(super) fn name(world: &World, entity: usize, left: bool) -> Option<String> {
    let prefix = match world.entities.get(entity)?.class() {
        "npc_vortigaunt" => "NPC_Vortigaunt",
        "npc_citizen" | "npc_monk" => "NPC_Citizen",
        "npc_barney" => "NPC_Barney",
        "npc_stalker" => "NPC_Stalker",
        _ => return None,
    };
    Some(footstep_name(prefix, left, 0.))
}

/// The steps the map's characters can take, to load them with the map.
pub fn names(world: &World) -> BTreeSet<String> {
    let steps = world.model_instances.iter().filter_map(|instance| {
        let entity = instance.entity?;
        let clips = world.rigs.get(&instance.asset_key())?.clips.values();
        let feet: BTreeSet<bool> = clips.flat_map(|c| &c.events).filter_map(foot).collect();
        Some(
            feet.into_iter()
                .filter_map(move |left| name(world, entity, left)),
        )
    });
    steps.flatten().collect()
}
