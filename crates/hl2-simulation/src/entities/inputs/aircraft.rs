//! What flying machines take from the map, kept for the stage that flies them.

use super::{Delivery, Scene};
use crate::ai::attack_helicopter::INPUTS;

/// npc_helicopter; its Kill silences it first and takes it away later.
pub(super) fn helicopter(scene: &mut Scene, d: &Delivery) -> bool {
    let known = INPUTS.contains(&d.input);
    if known {
        let message = (d.id, d.input.to_owned(), d.pending.parameter.clone());
        scene.parts.helicopters.inputs.push(message);
    }
    known
}
