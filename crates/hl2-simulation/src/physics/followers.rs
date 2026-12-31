//! Animated props that are solid bone by bone (`World::bone_followers`; SDK CBoneFollower): each
//! solid's collider moves with its bone.

use super::{
    angles, mat4_pose, model_colliders::prop_collider, solids::piece_shape, Physics, SCALE,
};
use glam::{Mat4, Vec3};
use modkit_core::{ModelInstance, World};
use rapier3d::prelude::ColliderHandle;

#[derive(Clone, Debug)]
pub(super) struct Followers {
    asset_key: String,
    /// (collider, bone, the bone's bind matrix)
    parts: Vec<(ColliderHandle, usize, Mat4)>,
}

impl Physics {
    /// Whether the instance is one of these; it has its colliders then. Furniture among the NPCs is
    /// solid in no other way (CNPC_Furniture, genericmonster.cpp): a door without followers stops
    /// nobody, d1_canals_01 has a clip brush in it.
    pub(super) fn add_followers(
        &mut self,
        world: &World,
        instance: &ModelInstance,
        runtime: bool,
    ) -> bool {
        if !source_assets::bone_followers::supports_class(&instance.kind) {
            return false;
        }
        let key = instance.asset_key();
        let (Some(id), Some(followers), Some(rig)) = (
            instance.entity,
            world.bone_followers.get(&key),
            world.rigs.get(&key),
        ) else {
            return instance.kind == "npc_furniture";
        };
        let base = Mat4::from_rotation_translation(angles(instance.angles), instance.origin);
        let mut parts = Vec::new();
        let surface = world.model_surfaceprops.get(&key);
        let surface = surface.map_or("default", String::as_str);
        let material = super::surface_material(world, surface);
        for (bone, pieces) in followers {
            let bind = rig.bones[*bone].inverse_bind.inverse();
            for shape in pieces.iter().filter_map(piece_shape) {
                let collider = prop_collider(shape, material, Some(id));
                let collider = collider.position(mat4_pose(base * bind));
                let handle = self.colliders.insert(collider);
                self.npc_collider_contents.insert(handle, 1);
                if runtime {
                    self.changed_entity_colliders.push(handle);
                }
                parts.push((handle, *bone, bind));
            }
        }
        let asset_key = key;
        self.followers.insert(id, Followers { asset_key, parts });
        true
    }

    /// The props with followers and their models.
    pub(crate) fn follower_props(&self) -> Vec<(usize, String)> {
        let props = self.followers.iter();
        props.map(|(id, f)| (*id, f.asset_key.clone())).collect()
    }

    /// The entities with followers.
    pub(crate) fn follower_ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.followers.keys().copied()
    }

    pub(super) fn follower_colliders(
        &self,
        id: usize,
    ) -> impl Iterator<Item = ColliderHandle> + '_ {
        let parts = self.followers.get(&id).map(|f| f.parts.iter());
        parts.into_iter().flatten().map(|part| part.0)
    }

    /// Consume only this prop's handles when a rigid body replaces its followers.
    pub(super) fn take_follower_colliders(
        &mut self,
        id: usize,
    ) -> impl Iterator<Item = ColliderHandle> {
        self.followers
            .remove(&id)
            .into_iter()
            .flat_map(|f| f.parts)
            .map(|p| p.0)
    }

    /// Whether the bounds of a solid follower meet a box.
    pub(crate) fn followers_meet(&self, id: usize, mins: Vec3, maxs: Vec3) -> bool {
        let mut parts = self.follower_colliders(id);
        parts.any(|handle| {
            let part = self.colliders.get(handle).filter(|c| c.is_enabled());
            part.map(|c| c.compute_aabb()).is_some_and(|b| {
                (b.mins / SCALE).cmple(maxs).all() && (b.maxs / SCALE).cmpge(mins).all()
            })
        })
    }

    /// Moves a prop's followers with its skinning matrices in its `frame`.
    pub(crate) fn move_followers(&mut self, id: usize, frame: Mat4, skin: &[Mat4], solid: bool) {
        let Some(followers) = self.followers.get(&id) else {
            return;
        };
        for (handle, bone, bind) in &followers.parts {
            let Some(collider) = self.colliders.get_mut(*handle) else {
                continue;
            };
            let at = mat4_pose(frame * skin.get(*bone).map_or(*bind, |m| *m * *bind));
            let moves = solid && *collider.position() != at;
            if moves {
                collider.set_position(at);
            }
            if moves || collider.is_enabled() != solid {
                collider.set_enabled(solid);
                self.changed_entity_colliders.push(*handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::entities::Scene;
    use crate::physics::{Physics, SCALE};
    use glam::Vec3;

    /// d1_trainstation_04's elevator: its two leaves stop the player until they have opened.
    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_elevator_door_lets_the_player_in_once_it_is_open() {
        let game = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
        let data = std::fs::read(game.join("hl2/maps/d1_trainstation_04.bsp")).unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
        let mut world = bsp.world("d1_trainstation_04").unwrap();
        source_assets::models::append_models(&mut world, &vfs);
        source_assets::bone_followers::resolve(&mut world, &vfs);
        let named = |e: &modkit_core::Entity| e.get("targetname") == Some("prop_elevatordoor");
        let door = world.entities.iter().position(named).unwrap();
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        assert_eq!(physics.followers[&door].parts.len(), 2);
        // The leaves' extents across the doorway, whose middle is at y -3960.
        let leaves = |physics: &Physics| {
            let parts = &physics.followers[&door].parts;
            let mut sides: Vec<(f32, f32)> = parts
                .iter()
                .map(|(handle, ..)| physics.colliders[*handle].compute_aabb())
                .map(|b| (b.mins.y / SCALE, b.maxs.y / SCALE))
                .collect();
            sides.sort_by(|a, b| a.0.total_cmp(&b.0));
            sides
        };
        crate::posed_colliders::pose(&world, &scene, &mut physics);
        let closed = leaves(&physics);
        assert!(closed[1].0 - closed[0].1 < 0.1, "{closed:?}");
        scene.send(door, "SetAnimation", "open");
        for _ in 0..200 {
            scene.tick(&world, Vec3::ZERO, 0.015);
        }
        crate::posed_colliders::pose(&world, &scene, &mut physics);
        let open = leaves(&physics);
        assert!(open[1].0 - open[0].1 > 70., "{open:?}");
    }
}
