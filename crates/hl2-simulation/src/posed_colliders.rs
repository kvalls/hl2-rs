//! Colliders that move with an entity's skeleton: NPCs' hitboxes and animated props' solids.

use crate::entities::Scene;
use crate::physics::Physics;
use glam::Mat4;
use modkit_core::World;

/// This tick's poses (the entity collider pose stage); what is dead or hidden is not solid.
pub fn pose(world: &World, scene: &Scene, physics: &mut Physics) {
    crate::gameplay::pose_npc_hitboxes(world, scene, physics);
    for (id, key) in physics.follower_props() {
        if let Some((frame, skin, solid)) = posed(world, scene, id, &key) {
            physics.move_followers(id, frame, &skin, solid);
        }
    }
}

/// An entity's frame and skinning matrices, and whether it is solid (without matrices if not).
fn posed(world: &World, scene: &Scene, id: usize, key: &str) -> Option<(Mat4, Vec<Mat4>, bool)> {
    let state = scene.states.get(id)?;
    let solid = state.collides() && !state.bones_off;
    let rig = world.rigs.get(key).filter(|_| solid);
    let skin = rig.map_or_else(Vec::new, |rig| scene.actor_matrices(rig, id));
    let frame = Mat4::from_rotation_translation(state.rotation, state.origin);
    Some((frame, skin, solid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn what_is_dead_or_hidden_is_not_solid_and_keeps_its_place() {
        let prop = modkit_core::Entity {
            properties: vec![
                ("classname".into(), "prop_dynamic".into()),
                ("origin".into(), "10 20 30".into()),
            ],
        };
        let world = World {
            entities: vec![prop],
            rigs: [("door.mdl#0".to_owned(), Default::default())].into(),
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let (frame, _, solid) = posed(&world, &scene, 0, "door.mdl#0").unwrap();
        assert!(solid && frame.w_axis.truncate() == Vec3::new(10., 20., 30.));
        scene.states[0].killed = true;
        let (_, skin, solid) = posed(&world, &scene, 0, "door.mdl#0").unwrap();
        assert!(!solid && skin.is_empty());
        (scene.states[0].killed, scene.states[0].bones_off) = (false, true);
        assert!(!posed(&world, &scene, 0, "door.mdl#0").unwrap().2);
        assert!(posed(&world, &scene, 1, "door.mdl#0").is_none());
    }
}
