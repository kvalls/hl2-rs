//! Host presentation and precaching for breakable prop gib models.
use super::{Effects, ModelPart};
use crate::{gameplay::Gameplay, rendering};
use bevy::{
    asset::Assets,
    prelude::{
        AlphaMode, Bundle, Commands, Component, Entity, Mesh3d, MeshMaterial3d, Query, Res, ResMut,
        Transform, Visibility, With,
    },
};

/// Gib models are precached with their breakable props (PrecacheGibsForModel), in the
/// skins they can take: the parent's (BreakModelCreateSingle) or a chunk set's
/// breakable_skin; propdata chunk models only where a prop uses them.
pub fn gib_models(world: &modkit_core::World) -> std::collections::BTreeSet<(String, i32)> {
    let mut gibs = std::collections::BTreeSet::new();
    for instance in &world.model_instances {
        let key = instance.asset_key();
        if let Some(list) = world.model_breaks.get(&key) {
            for gib in list.iter().filter(|gib| !gib.ragdoll) {
                gibs.insert((gib.model.clone(), instance.skin as i32));
            }
        } else if let Some(data) = world.model_prop_data.get(&key) {
            let set = data.breakable_model.as_deref().and_then(|name| {
                world
                    .breakable_chunks
                    .iter()
                    .find(|(set, _)| set.starts_with(name))
            });
            if let Some((_, models)) = set.filter(|_| data.breakable_count > 0) {
                for model in models {
                    gibs.insert((model.clone(), data.breakable_skin));
                }
            }
        }
    }
    for entity in &world.entities {
        let Some(name) = source_assets::models::brush_chunk_set(entity) else {
            continue;
        };
        if let Some((_, models)) = world
            .breakable_chunks
            .iter()
            .find(|(set, _)| set.starts_with(name))
        {
            for model in models {
                gibs.insert((model.clone(), 0));
            }
        }
    }
    gibs.extend(source_assets::models::shooter_models(world));
    gibs
}

#[derive(Component, Clone)]
pub(crate) struct GibDraw;

pub(super) fn spawn_fading_parts<B: Bundle + Clone>(
    commands: &mut Commands,
    parts: &[ModelPart],
    materials: &mut Assets<rendering::SourceMaterial>,
    transform: Transform,
    extra: B,
) -> Vec<(
    Entity,
    bevy::asset::Handle<rendering::SourceMaterial>,
    AlphaMode,
)> {
    let mut spawned = Vec::with_capacity(parts.len());
    for (mesh, material) in parts {
        let Some(own) = materials.get(material).cloned() else {
            continue;
        };
        let alpha = own.alpha;
        let own = materials.add(own);
        let entity = commands
            .spawn((
                crate::campaign::MapOwned,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(own.clone()),
                transform,
                Visibility::Visible,
                extra.clone(),
            ))
            .id();
        spawned.push((entity, own, alpha));
    }
    spawned
}

/// Gibs use studio lighting (GetAmbientLightColor + direct light calculation) evaluated
/// at its center like other studio models, and alpha-blended while SUB_FadeOut runs.
pub fn present_gibs(
    mut commands: Commands,
    mut effects: ResMut<Effects>,
    game: Res<Gameplay>,
    mut materials: ResMut<Assets<rendering::SourceMaterial>>,
    mut draws: Query<&mut Transform, With<GibDraw>>,
) {
    let pieces = &game.scene.breakable_surfs.pieces;
    let live: std::collections::BTreeSet<u64> = game
        .gibs
        .active
        .iter()
        .map(|g| g.id)
        .chain(pieces.iter().map(|p| p.id))
        .collect();
    let gone: Vec<u64> = effects
        .gibs
        .keys()
        .copied()
        .filter(|id| !live.contains(id))
        .collect();
    for id in gone {
        for (entity, material, _) in effects.gibs.remove(&id).unwrap_or_default() {
            if let Ok(mut cmd) = commands.get_entity(entity) {
                cmd.try_despawn();
            }
            materials.remove(&material);
        }
        effects.gib_state.remove(&id);
    }
    effects.gib_draws = 0;
    let lighting = game.world.lighting.as_deref();
    let props = game.gibs.active.iter().map(|g| {
        (
            g.id,
            g.position,
            g.rotation,
            g.alpha,
            g.model.as_str(),
            g.skin,
        )
    });
    let panes = pieces.iter().map(|p| {
        (
            p.id,
            p.position,
            p.rotation,
            255,
            hl2_simulation::breakable_surf::falling::MODEL,
            p.body,
        )
    });
    for (id, position, rotation, alpha, model, variant) in props.chain(panes) {
        let transform = rendering::entity_transform(position, rotation);
        if !effects.gibs.contains_key(&id) {
            let parts: Vec<ModelPart> = effects
                .grenade_meshes
                .get(&hl2_simulation::gibs::render_key(model, variant))
                .cloned()
                .unwrap_or_default();
            let spawned =
                spawn_fading_parts(&mut commands, &parts, &mut materials, transform, GibDraw);
            effects.gibs.insert(id, spawned);
        }
        let center = position;
        let shown = effects.gib_state.get(&id);
        let refresh = shown.is_none_or(|(last, lamps, old_alpha)| {
            last.distance_squared(center) >= 1.
                || *old_alpha != alpha
                || lighting.is_some_and(|data| data.styles.changed_since(*lamps))
        });
        effects.gib_draws += effects.gibs[&id].len();
        let parts = &effects.gibs[&id];
        let light = lighting.filter(|_| refresh).map(|l| l.state_at(center));
        for (entity, material, authored) in parts {
            if let Ok(mut current) = draws.get_mut(*entity) {
                *current = transform;
            }
            if !refresh {
                continue;
            }
            if let Some(mut m) = materials.get_mut(material) {
                if let Some(light) = &light {
                    m.lighting = rendering::ModelLighting::from_state(light, false);
                }
                m.tint.w = f32::from(alpha) / 255.;
                // kRenderTransTexture once the fade starts.
                m.alpha = if alpha < 255 {
                    AlphaMode::Blend
                } else {
                    *authored
                };
            }
        }
        if refresh {
            let lamps = light.map(|l| l.mark).unwrap_or_default();
            effects.gib_state.insert(id, (center, lamps, alpha));
        }
    }
}
