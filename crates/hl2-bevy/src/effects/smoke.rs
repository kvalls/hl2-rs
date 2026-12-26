//! The puffs of `func_smokevolume`: one mesh for each volume that shows, made anew every frame as
//! the puffs move and face the view.
use super::{Effects, quads::sheets_mesh};
use crate::{gameplay::Gameplay, simulation::Simulation};
use bevy::camera::primitives::MeshAabb;
use bevy::prelude::{
    Assets, Commands, Entity, Handle, Mesh, Mesh3d, MeshMaterial3d, Transform, Visibility,
};
use hl2_simulation::map_effects::smoke_volume::{Eye, SmokeVolumes};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Smoke {
    /// The map's volumes, from its first frame on.
    volumes: Option<SmokeVolumes>,
    draws: BTreeMap<usize, (Entity, Handle<Mesh>)>,
}

pub(super) fn present(
    game: &Gameplay,
    sim: &Simulation,
    effects: &mut Effects,
    forward: glam::Vec3,
    (commands, meshes): (&mut Commands, &mut Assets<Mesh>),
) {
    let (scene, world) = (&game.scene, &game.world);
    let Effects {
        smoke, materials, ..
    } = effects;
    let volumes = (smoke.volumes).get_or_insert_with(|| SmokeVolumes::new(scene, world));
    volumes.update(scene, world, &sim.physics);
    let view = (sim.view_origin().to_array(), forward);
    let (position, forward) = super::frame_quads::effect_view(game, view);
    let right = forward.cross(glam::Vec3::Z).normalize_or(glam::Vec3::Y);
    let up = right.cross(forward).normalize_or(glam::Vec3::Z);
    let eye = Eye {
        position,
        forward,
        right,
        up,
    };
    let mut hidden = smoke.draws.clone();
    for (id, material, sheets) in volumes.draws(scene, eye) {
        let Some(material) = materials.get(material).filter(|_| !sheets.is_empty()) else {
            continue;
        };
        let mesh = sheets_mesh(&sheets);
        let bounds = mesh.get_aabb();
        if let Some((_, handle)) = hidden.remove(&id) {
            if let Some(mut old) = meshes.get_mut(&handle) {
                *old = mesh;
            }
        } else {
            let handle = meshes.add(mesh);
            let draw = commands.spawn((
                crate::campaign::MapOwned,
                Mesh3d(handle.clone()),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
            ));
            smoke.draws.insert(id, (draw.id(), handle));
        }
        if let (Some(bounds), Ok(mut draw)) = (bounds, commands.get_entity(smoke.draws[&id].0)) {
            draw.insert((bounds, Visibility::Visible));
        }
    }
    for (draw, _) in hidden.values() {
        if let Ok(mut draw) = commands.get_entity(*draw) {
            draw.insert(Visibility::Hidden);
        }
    }
}
