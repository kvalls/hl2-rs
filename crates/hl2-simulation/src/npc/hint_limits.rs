//! Hint-group navigation limiting (SDK ai_basenpc_movement.cpp CAI_BaseNPC::IsUnusableNode):
//! an NPC with `hintlimiting` and a non-empty `hintgroup` may only use graph nodes that are
//! hints of its group. The pathfinder skips other nodes when they leave the open set and
//! refuses one as the destination (ai_pathfinder.cpp), and the nearest-node choice passes them
//! over (ai_network.cpp), so routes never start, end or pass through them. The group is read at
//! spawn and changed by SetHintGroup (ai_changehintgroup); npc_antlion's own override is not
//! modeled. Limited or not, it hides and shoots only from its group's hints (IsValidCover,
//! IsValidShootPosition).
use super::Controller;
use crate::entities::number;
use modkit_core::World;
use std::collections::BTreeSet;

/// The nodes of an NPC's hint group.
#[derive(Clone, Debug)]
pub(super) struct HintGroup {
    pub nodes: BTreeSet<usize>,
    /// It walks over no others.
    limits: bool,
}

impl Controller {
    /// The spawn limit of `entity` from its `hintgroup` and `hintlimiting` keyvalues.
    pub fn set_hint_limit(&mut self, entity: usize, world: &World) {
        let Some(e) = world.entities.get(entity) else {
            return;
        };
        let group = e.get("hintgroup").map_or("", str::trim);
        let limited = number(e, "hintlimiting", 0.) != 0.;
        self.set_hint_group(entity, world, group, limited);
    }
    /// SetHintGroup: `entity` belongs to `group` (none: an empty name) and may limit its ways to it.
    pub fn set_hint_group(&mut self, entity: usize, world: &World, group: &str, limits: bool) {
        let ids = self.graph.as_ref().map(|g| g.hammer_ids.as_slice());
        let group = (!group.is_empty()).then(|| HintGroup {
            nodes: hint_nodes(world, ids, group),
            limits,
        });
        if let Some(actor) = self.actors.get_mut(&entity) {
            actor.hint_group = group;
        }
    }
    /// The nodes `entity` may hide at or shoot from: all (`None`) unless it is in a hint group.
    pub fn own_places(&self, entity: usize) -> Option<&BTreeSet<usize>> {
        let group = self.actors.get(&entity)?.hint_group.as_ref();
        group.map(|group| &group.nodes)
    }
}

/// The graph nodes whose hint (info_node_hint / info_node_air_hint, `nodeid` the node's editor
/// id) belongs to `group`: an NPC's key is `hintgroup`, a hint's is `Group`.
fn hint_nodes(world: &World, hammer_ids: Option<&[i32]>, group: &str) -> BTreeSet<usize> {
    let Some(hammer_ids) = hammer_ids else {
        return BTreeSet::new();
    };
    (world.entities.iter())
        .filter(|e| matches!(e.class(), "info_node_hint" | "info_node_air_hint"))
        .filter(|e| e.get("Group").map(str::trim) == Some(group))
        .filter_map(|e| e.get("nodeid")?.trim().parse::<i32>().ok())
        .filter_map(|id| hammer_ids.iter().position(|h| *h == id))
        .collect()
}

/// Whether `actor` may use graph node `node` (IsUnusableNode's negation).
pub(super) fn usable(actor: &super::Actor, node: usize) -> bool {
    (actor.hint_group.as_ref()).is_none_or(|group| !group.limits || group.nodes.contains(&node))
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn hint_limiting_keeps_only_the_hints_of_the_npcs_group() {
        let ids = [10, 11, 12, 13];
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "info_node_hint"),
                    ("nodeid", "11"),
                    ("Group", "canal_a"),
                ]),
                entity(&[
                    ("classname", "info_node_air_hint"),
                    ("nodeid", "13"),
                    ("Group", "canal_a"),
                ]),
                entity(&[
                    ("classname", "info_node_hint"),
                    ("nodeid", "12"),
                    ("Group", "canal_b"),
                ]),
            ],
            ..World::default()
        };
        assert_eq!(
            hint_nodes(&world, Some(&ids), "canal_a"),
            BTreeSet::from([1, 3])
        );
        assert!(hint_nodes(&world, None, "canal_a").is_empty());
    }
}
