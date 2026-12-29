//! Impact-mark decal spawning, pose updates, and cleanup.
use super::{DecalDraw, Effects, mesh};
use crate::{gameplay::Gameplay, rendering, simulation::Simulation};
use bevy::prelude::{Assets, Commands, Mesh, Mesh3d, MeshMaterial3d, Transform, Vec3, Visibility};

/// Synchronize spawned impact-mark decal entities with the simulation's active marks.
pub(super) fn present(
    commands: &mut Commands,
    effects: &mut Effects,
    (game, sim, blend): (
        &Gameplay,
        &Simulation,
        Option<&crate::tick_blend::TickBlend>,
    ),
    meshes: &mut Assets<Mesh>,
) {
    // Replacement on one brush face can shrink a mark that still covers a second
    // face. Its ID stays the same, but its old mesh must go.
    let stale: Vec<_> = effects
        .marks
        .iter()
        .filter_map(|(&id, (_, _, count))| {
            let current = game
                .impacts
                .marks
                .iter()
                .any(|m| m.id == id && m.vertices.len() == *count);
            (!current).then_some(id)
        })
        .collect();
    for id in stale {
        if let Some((entity, handle, _)) = effects.marks.remove(&id) {
            commands.entity(entity).try_despawn();
            meshes.remove(&handle);
        }
    }
    effects.mark_draws = 0;
    for mark in &game.impacts.marks {
        let (transform, visible) =
            game.scene
                .states
                .get(mark.entity)
                .map_or((Transform::IDENTITY, true), |s| {
                    // Decals stay on their entity as drawn (blended across the tick).
                    let (p, r) = crate::tick_blend::drawn_pose(game, sim, blend, mark.entity)
                        .unwrap_or((s.origin, s.rotation));
                    let mut t = rendering::entity_transform(p, r);
                    t.scale = Vec3::splat(mark.scale);
                    (t, !s.killed && s.visible)
                });
        if !effects.marks.contains_key(&mark.id) {
            let mesh = meshes.add(mesh(
                mark.vertices
                    .iter()
                    .map(|v| {
                        crate::source_to_bevy(Vec3::from_array(v.position.to_array())).to_array()
                    })
                    .collect(),
                mark.vertices.iter().map(|v| v.uv.to_array()).collect(),
                // Linear light; lit decals apply it after the sRGB decode.
                vec![
                    {
                        let [r, g, b] = mark.tint.map(|c| c.max(0.));
                        [r, g, b, 1.]
                    };
                    mark.vertices.len()
                ],
                (0..mark.vertices.len() as u32).collect(),
                false,
            ));
            let material = effects.materials[&mark.material].clone();
            let entity = commands
                .spawn((
                    crate::campaign::MapOwned,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material),
                    transform,
                    (DecalDraw { id: mark.id }, bevy::light::NotShadowCaster),
                ))
                .id();
            effects
                .marks
                .insert(mark.id, (entity, mesh, mark.vertices.len()));
        }
        let entity = effects.marks[&mark.id].0;
        commands.entity(entity).insert((
            transform,
            if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            },
        ));
        effects.mark_draws += usize::from(visible);
    }
}
