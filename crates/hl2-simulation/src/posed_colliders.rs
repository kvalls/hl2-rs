//! Colliders that move with an entity's skeleton: NPCs' hitboxes and animated props' solids.

use crate::entities::Scene;
use crate::physics::Physics;
use glam::Mat4;
use modkit_core::World;

/// This tick's poses (the entity collider pose stage); what is dead or hidden is not solid.
pub fn pose(world: &World, scene: &Scene, physics: &mut Physics) {
    for (id, key) in physics.studio_hitbox_entities() {
        if let Some((frame, skin, solid)) = posed(world, scene, id, &key) {
            physics.set_npc_hitboxes(id, frame, &skin, solid);
        }
    }
    for (id, key) in physics.follower_props() {
        if let Some((frame, skin, solid)) = posed(world, scene, id, &key) {
            physics.move_followers(id, frame, &skin, solid);
        }
    }
}

/// An entity's frame and skinning matrices, and whether it is solid (without matrices if not).
fn posed(world: &World, scene: &Scene, id: usize, key: &str) -> Option<(Mat4, Vec<Mat4>, bool)> {
    let state = scene.states.get(id)?;
    let solid = state.collides();
    let rig = world.rigs.get(key).filter(|_| solid);
    let skin = rig.map_or_else(Vec::new, |rig| scene.actor_matrices(rig, id));
    let frame = Mat4::from_rotation_translation(state.rotation, state.origin);
    Some((frame, skin, solid))
}
