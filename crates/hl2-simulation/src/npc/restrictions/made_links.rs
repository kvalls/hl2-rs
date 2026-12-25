//! Links that info_node_link entities add to a map's graph (Source SDK ai_dynamiclink.cpp
//! CAI_DynamicLink::InitDynamicLinks).

use modkit_core::World;
use source_assets::navigation::{Graph, Link, HULL_COUNT};

/// bits_HULL_BITS_MASK.
const HULL_BITS: i32 = 0x2ff;

/// Gives the hulls in each info_node_link's spawnflags (bits_HULL_BITS_MASK) its kind of move
/// between its nodes, over a new link where the graph has none.
pub fn add(world: &World, graph: &mut Graph) {
    let made = world.entities.iter();
    for entity in made.filter(|e| e.class() == "info_node_link") {
        let number = |key: &str| entity.get(key).and_then(|v| v.trim().parse::<i32>().ok());
        let hulls = number("spawnflags").unwrap_or(0) & HULL_BITS;
        let node = |key: &str| {
            let id = number(key)?;
            graph.hammer_ids.iter().position(|h| *h == id)
        };
        let (Some(source), Some(destination)) = (node("StartNode"), node("EndNode")) else {
            continue;
        };
        if hulls == 0 || source == destination {
            continue;
        }
        let ends = |l: &Link| {
            [(source, destination), (destination, source)].contains(&(l.source, l.destination))
        };
        let at = graph.links.iter().position(ends).unwrap_or_else(|| {
            graph.links.push(Link {
                source,
                destination,
                accepted_move_types: [0; HULL_COUNT],
            });
            graph.links.len() - 1
        });
        let kind = number("linktype").unwrap_or(1) as u8;
        let moves = graph.links[at].accepted_move_types.iter_mut();
        for (hull, accepted) in moves.enumerate() {
            if hulls & 1 << hull != 0 {
                *accepted = kind;
            }
        }
    }
}
