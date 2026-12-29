//! CBaseEntity's `Alpha`, `Color`, `EnableShadow` and `DisableShadow`, which every entity takes
//! unless its class has its own.

use super::Delivery;
use crate::entities::{number, Scene};
use modkit_core::Entity;

pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    // Its `color` is the shadows' own, which no input changes yet.
    if d.class == "shadow_control" {
        return false;
    }
    let hidden = hidden_by_render(scene, d.id, d.entity);
    if !scene
        .render_fx
        .input(d.id, d.entity, d.input, &d.pending.parameter)
    {
        return false;
    }
    // From here on the alpha is the draw's matter alone: the entity is in play at any value.
    if hidden && !hidden_by_render(scene, d.id, d.entity) && !switched_off(scene, d) {
        scene.states[d.id].visible = true;
    }
    true
}

/// Whether something else than its render mode keeps the entity from being seen.
fn switched_off(scene: &Scene, d: &Delivery) -> bool {
    d.entity.get(crate::ai::spawn::POOL_KEY).is_some()
        || Scene::hides_when_disabled(d.class) && !scene.states[d.id].enabled
}

/// Whether its render mode or authored alpha hides an entity. One that took an `Alpha` or
/// `Color` input is hidden through `State::visible` by its mode alone: the alpha can change
/// again, and the draw follows it.
pub(in crate::entities) fn hidden_by_render(scene: &Scene, id: usize, e: &Entity) -> bool {
    if scene.render_fx.color(id).is_some() {
        return matches!(number(e, "rendermode", 0.) as i32, 6 | 10);
    }
    Scene::hidden_by_render_mode(e)
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
