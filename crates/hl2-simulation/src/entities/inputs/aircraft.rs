//! What flying machines take from the map, kept for the stage that flies them.

use super::{Delivery, Scene};
use crate::ai::{attack_helicopter, dropship as ships, gunship as wing, strider::pack};

/// npc_helicopter; its Kill silences it first and takes it away later.
pub(super) fn helicopter(scene: &mut Scene, d: &Delivery) -> bool {
    let to = &mut scene.parts.helicopters.inputs;
    keep(to, attack_helicopter::INPUTS, d)
}

/// npc_combinedropship.
pub(super) fn dropship(scene: &mut Scene, d: &Delivery) -> bool {
    keep(&mut scene.parts.dropships.inputs, ships::INPUTS, d)
}

/// npc_combinegunship.
pub(super) fn gunship(scene: &mut Scene, d: &Delivery) -> bool {
    keep(&mut scene.parts.gunships.inputs, wing::INPUTS, d)
}

/// npc_strider, which walks but is steered like them.
pub(super) fn strider(scene: &mut Scene, d: &Delivery) -> bool {
    keep(&mut scene.parts.striders.inputs, pack::INPUTS, d)
}

/// Keeps one of the inputs it `knows` for its stage.
fn keep(to: &mut Vec<(usize, String, String)>, knows: &[&str], d: &Delivery) -> bool {
    let known = knows.contains(&d.input);
    if known {
        to.push((d.id, d.input.to_owned(), d.pending.parameter.clone()));
    }
    known
}
