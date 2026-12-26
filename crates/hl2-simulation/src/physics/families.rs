//! Which objects never touch each other although nothing says so by name (Source SDK
//! server/physics.cpp CCollisionEvent::ShouldCollide): what hangs together in one hierarchy.
//! Parents that change while the map runs (SetParent, ClearParent) are not followed.

use super::Physics;
use modkit_core::World;
use rapier3d::prelude::ActiveHooks;
use std::collections::HashMap;

impl Physics {
    /// "Don't let siblings/parents collide": an object of the map and the props and brushes that
    /// hang on it, like the wheels on d1_canals_06's gear.
    pub(super) fn keep_families_apart(&mut self, world: &World) {
        let mut names = HashMap::new();
        for (id, e) in world.entities.iter().enumerate().rev() {
            if let Some(name) = e.get("targetname").map(str::trim).filter(|n| !n.is_empty()) {
                names.insert(name.to_lowercase(), id);
            }
        }
        let parent = |id: usize| {
            // `parentname` may name an attachment after a comma.
            let name = world.entities[id].get("parentname")?.split(',').next()?;
            names.get(&name.trim().to_lowercase()).copied()
        };
        for id in 0..world.entities.len() {
            let mut root = id;
            // No longer than any real chain, in case two entities name each other.
            for _ in 0..32 {
                match parent(root).filter(|next| *next != id) {
                    Some(next) => root = next,
                    None => break,
                }
            }
            if root == id {
                continue;
            }
            self.keep_apart(id, root);
        }
    }

    /// The object that `moving` is and `other` pass through each other from now on.
    pub fn keep_apart(&mut self, other: usize, moving: usize) {
        let Some(object) = self.object_body(moving) else {
            return;
        };
        let pair = (moving.min(other), moving.max(other));
        if !self.world_sides.disabled_pairs.insert(pair) {
            return;
        }
        let colliders = self.bodies.get(object).map(|b| b.colliders().to_vec());
        for c in colliders.unwrap_or_default() {
            if let Some(collider) = self.colliders.get_mut(c) {
                let hooks = collider.active_hooks() | ActiveHooks::FILTER_CONTACT_PAIRS;
                collider.set_active_hooks(hooks);
            }
        }
    }
}
