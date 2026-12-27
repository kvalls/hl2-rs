//! Ropes of a map that changes while it runs: all are strung anew when one of them differs.

use super::entities::Added;
use crate::rendering::ropes::{PreparedRopes, RopeMaterial};
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Commands, Entity, MeshMaterial3d, Query, With};
use hl2_simulation::ropes::is_rope;
use modkit_core::World;
use source_assets::vpk::Vfs;

/// The new version's ropes, if they are not the running map's. A version is its map's own
/// entities and those its extensions add.
pub(super) fn changed(
    vfs: &Vfs,
    (old, old_added): (&World, &[Added]),
    (new, new_added): (&mut World, &[Added]),
    picmip: i32,
) -> Option<PreparedRopes> {
    fn ropes(world: &World, added: &[Added]) -> Vec<Vec<(String, String)>> {
        let added = added.iter().map(|a| &a.entity);
        let ropes = world.entities.iter().chain(added).filter(|e| is_rope(e));
        ropes.map(|e| e.properties.clone()).collect()
    }
    if ropes(old, old_added) == ropes(new, new_added) {
        return None;
    }
    let own = new.entities.len();
    new.entities
        .extend(new_added.iter().map(|a| a.entity.clone()));
    let mut prepared = PreparedRopes::load(vfs, new, picmip);
    new.entities.truncate(own);
    // Only the map's own entities keep their numbers on the running map.
    prepared.untie(own);
    Some(prepared)
}

/// What the host draws of them.
#[derive(SystemParam)]
pub(crate) struct Strung<'w, 's> {
    commands: Commands<'w, 's>,
    drawn: Query<'w, 's, Entity, With<MeshMaterial3d<RopeMaterial>>>,
}

impl Strung<'_, '_> {
    /// Takes the ropes down and puts `prepared` up.
    pub(super) fn replace(
        &mut self,
        prepared: PreparedRopes,
        poses: Vec<(glam::Vec3, glam::Quat)>,
        sampling: hl2_ui::config::TextureSampling,
    ) {
        for rope in &self.drawn {
            self.commands.entity(rope).despawn();
        }
        crate::rendering::ropes::install(prepared, poses, sampling, &mut self.commands);
    }
}
