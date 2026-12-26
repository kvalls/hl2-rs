//! Sprites as quads: one draw each from a pool, or many as one mesh.
use super::EffectMaterial;
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::MeshAabb,
    mesh::Indices,
    prelude::{
        Assets, Commands, Entity, Handle, Mesh, Mesh3d, MeshMaterial3d, Transform, Vec3, Visibility,
    },
    render::render_resource::PrimitiveTopology,
};
use hl2_simulation::map_effects::smoke_volume;
use std::collections::BTreeMap;

pub(super) struct QuadDraw {
    pub(super) entity: Entity,
    pub(super) mesh: Handle<Mesh>,
    pub(super) previous: Option<hl2_simulation::projectile_visuals::Quad>,
}
pub(super) fn mesh(
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    dynamic: bool,
) -> Mesh {
    let count = positions.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        if dynamic {
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD
        } else {
            RenderAssetUsages::RENDER_WORLD
        },
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.; 2]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
/// Smoke puffs as one mesh.
pub(super) fn sheets_mesh(sheets: &[smoke_volume::Sheet]) -> Mesh {
    let bevy = |p: &glam::Vec3| crate::source_to_bevy(Vec3::from_array(p.to_array())).to_array();
    let color = |s: &smoke_volume::Sheet| [s.color.map(|c| f32::from(c) / 255.); 4];
    mesh(
        sheets
            .iter()
            .flat_map(|s| s.positions.iter().map(bevy))
            .collect(),
        sheets
            .iter()
            .flat_map(|_| smoke_volume::Sheet::UV)
            .collect(),
        sheets.iter().flat_map(color).collect(),
        (0..sheets.len() as u32)
            .flat_map(|s| [0, 1, 2, 0, 2, 3].map(|corner| s * 4 + corner))
            .collect(),
        true,
    )
}
fn quad_mesh(quad: &hl2_simulation::projectile_visuals::Quad) -> Mesh {
    mesh(
        quad.positions
            .iter()
            .map(|p| crate::source_to_bevy(Vec3::from_array(p.to_array())).to_array())
            .collect(),
        quad.uv.to_vec(),
        vec![quad.color.map(|c| f32::from(c) / 255.); 4],
        vec![0, 1, 2, 0, 2, 3],
        true,
    )
}
/// Fill a pool of quad draws with this frame's quads (materials must hold each
/// quad's material); `layer` puts them on another camera's render layer.
pub(super) fn draw_pool(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    pool: &mut Vec<QuadDraw>,
    quads: &[hl2_simulation::projectile_visuals::Quad],
    materials: &BTreeMap<String, Handle<EffectMaterial>>,
    layer: Option<usize>,
) {
    let mut used = 0;
    for quad in quads {
        let Some(material) = materials.get(&quad.material).cloned() else {
            continue;
        };
        if used == pool.len() {
            let mesh = meshes.add(quad_mesh(quad));
            let mut entity = commands.spawn((
                crate::campaign::MapOwned,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
            ));
            if let Some(layer) = layer {
                entity.insert(bevy::camera::visibility::RenderLayers::layer(layer));
            }
            pool.push(QuadDraw {
                entity: entity.id(),
                mesh,
                previous: None,
            });
        }
        let slot = &mut pool[used];
        used += 1;
        if slot.previous.as_ref() != Some(quad) {
            let mesh = quad_mesh(quad);
            let bounds = mesh.get_aabb();
            if let Some(mut old) = meshes.get_mut(&slot.mesh) {
                *old = mesh;
            }
            if let (Some(bounds), Ok(mut cmd)) = (bounds, commands.get_entity(slot.entity)) {
                cmd.insert(bounds);
            }
            slot.previous = Some(quad.clone());
        }
        if let Ok(mut cmd) = commands.get_entity(slot.entity) {
            cmd.insert((MeshMaterial3d(material), Visibility::Visible));
        }
    }
    for slot in pool.iter().skip(used) {
        if let Ok(mut cmd) = commands.get_entity(slot.entity) {
            cmd.insert(Visibility::Hidden);
        }
    }
}
