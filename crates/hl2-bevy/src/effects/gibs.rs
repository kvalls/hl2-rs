//! Host presentation and precaching for breakable prop gib models.
use super::{Effects, ModelPart};
use crate::rendering::{SourceMaterial, cubemaps::ModelCubemaps};
use crate::{gameplay::Gameplay, rendering};
use bevy::{
    asset::{AssetId, Assets, Handle},
    prelude::{
        AlphaMode, Bundle, Commands, Component, Entity, Mesh3d, MeshMaterial3d, Query, Res, ResMut,
        Transform, Visibility, With,
    },
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Reflections(BTreeSet<AssetId<SourceMaterial>>);

impl Reflections {
    pub(super) fn record(
        &mut self,
        handle: &Handle<SourceMaterial>,
        def: &crate::assets::MaterialData,
    ) {
        if def.unlit && def.model_envmap && def.envmap_mask_path.is_none() {
            self.0.insert(handle.id());
        }
    }

    /// Only bind once, on a private copy. Other instances keep their own probes.
    fn bind(
        &self,
        original: &Handle<SourceMaterial>,
        copy: &mut SourceMaterial,
        cubes: Option<&ModelCubemaps>,
        origin: glam::Vec3,
    ) {
        if self.0.contains(&original.id())
            && let Some((_, cube)) = cubes.and_then(|c| c.pick(origin))
        {
            copy.envmap = cube;
            copy.envmap_tint.w = 1.;
        }
    }
}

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

type FadingPart = (Entity, Handle<SourceMaterial>, AlphaMode);

pub(super) fn spawn_fading_parts<B: Bundle + Clone>(
    commands: &mut Commands,
    parts: &[ModelPart],
    materials: &mut Assets<rendering::SourceMaterial>,
    transform: Transform,
    extra: B,
) -> Vec<FadingPart> {
    spawn_parts(commands, parts, materials, transform, extra, |_, _| {})
}

fn spawn_parts<B: Bundle + Clone>(
    commands: &mut Commands,
    parts: &[ModelPart],
    materials: &mut Assets<SourceMaterial>,
    transform: Transform,
    extra: B,
    prepare: impl Fn(&Handle<SourceMaterial>, &mut SourceMaterial),
) -> Vec<FadingPart> {
    let mut spawned = Vec::with_capacity(parts.len());
    for (mesh, material) in parts {
        let Some(mut own) = materials.get(material).cloned() else {
            continue;
        };
        prepare(material, &mut own);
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

fn remove_expired(
    commands: &mut Commands,
    effects: &mut Effects,
    game: &Gameplay,
    materials: &mut Assets<SourceMaterial>,
) {
    if effects.gibs.is_empty() {
        return;
    }
    let pieces = &game.scene.breakable_surfs.pieces;
    let live: BTreeSet<u64> = game
        .gibs
        .active
        .iter()
        .map(|g| g.id)
        .chain(pieces.iter().map(|p| p.id))
        .collect();
    effects.gibs.retain(|id, parts| {
        if live.contains(id) {
            return true;
        }
        for (entity, material, _) in parts.drain(..) {
            if let Ok(mut cmd) = commands.get_entity(entity) {
                cmd.try_despawn();
            }
            materials.remove(&material);
        }
        effects.gib_state.remove(id);
        false
    });
}

/// A fade must never turn an unlit template into a lit model.
fn update_lighting(m: &mut SourceMaterial, sample: impl FnOnce() -> rendering::ModelLighting) {
    if m.lighting.params.w == 0. {
        m.lighting = sample();
    }
}

fn update_alpha(m: &mut SourceMaterial, alpha: u8, authored: AlphaMode) {
    m.tint.w = f32::from(alpha) / 255.;
    // Glass uses kRenderTransTexture from the first draw.
    m.alpha = if alpha < 255 {
        AlphaMode::Blend
    } else {
        authored
    };
}

/// Update each piece's private material, including opacity from the first draw.
pub fn present_gibs(
    mut commands: Commands,
    mut effects: ResMut<Effects>,
    game: Res<Gameplay>,
    mut materials: ResMut<Assets<SourceMaterial>>,
    mut draws: Query<&mut Transform, With<GibDraw>>,
    cache: Option<Res<rendering::ModelCache>>,
    cubes: Option<Res<ModelCubemaps>>,
) {
    remove_expired(&mut commands, &mut effects, &game, &mut materials);
    let pieces = &game.scene.breakable_surfs.pieces;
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
            let parts = effects
                .grenade_meshes
                .get(&hl2_simulation::gibs::render_key(model, variant))
                .map(Vec::as_slice)
                .unwrap_or_default();
            let cubes = cubes
                .as_deref()
                .filter(|_| cache.as_ref().is_some_and(|c| !c.plain));
            let spawned = spawn_parts(
                &mut commands,
                parts,
                &mut materials,
                transform,
                GibDraw,
                |original, copy| {
                    effects
                        .gib_reflections
                        .bind(original, copy, cubes, position);
                },
            );
            effects.gibs.insert(id, spawned);
        }
        let center = position;
        let shown = effects.gib_state.get(&id).copied();
        let relight = shown.is_none_or(|(last, lamps, _)| {
            last.distance_squared(center) >= 1.
                || lighting.is_some_and(|data| data.styles.changed_since(lamps))
        });
        let fade = shown.is_none_or(|(_, _, old)| old != alpha);
        effects.gib_draws += effects.gibs[&id].len();
        let parts = &effects.gibs[&id];
        let mut light = None;
        for (entity, material, authored) in parts {
            if let Ok(mut current) = draws.get_mut(*entity) {
                *current = transform;
            }
            if !relight && !fade {
                continue;
            }
            if let Some(mut m) = materials.get_mut(material) {
                if let Some(data) = lighting.filter(|_| relight) {
                    update_lighting(&mut m, || {
                        let state = light.get_or_insert_with(|| data.state_at(center));
                        rendering::ModelLighting::from_state(state, false)
                    });
                }
                if fade {
                    update_alpha(&mut m, alpha, *authored);
                }
            }
        }
        if relight {
            let lamps = light.map(|l| l.mark).unwrap_or_default();
            effects.gib_state.insert(id, (center, lamps, alpha));
        } else if fade
            && let Some(state) = effects.gib_state.get_mut(&id)
        {
            state.2 = alpha;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ModelCubemaps, Reflections, SourceMaterial};
    use crate::{assets::MaterialData, rendering};
    use bevy::prelude::{Assets, Handle, Image};
    use glam::Vec3;

    #[test]
    fn glass_reflects_the_nearby_sample_without_changing_the_template() {
        let mut images = Assets::<Image>::default();
        let far = images.add(Image::default());
        let near = images.add(Image::default());
        let cubes = ModelCubemaps(vec![(Vec3::ZERO, far), (Vec3::X * 100., near.clone())]);
        let mut materials = Assets::<SourceMaterial>::default();
        let mut def = MaterialData {
            unlit: true,
            model_envmap: true,
            ..Default::default()
        };
        let fallback = Handle::default();
        let template = rendering::make_material(
            &def,
            fallback.clone(),
            fallback.clone(),
            None,
            (&fallback, &fallback, &fallback),
        );
        let handle = materials.add(template.clone());
        let mut probes = Reflections::default();
        probes.record(&handle, &def);
        let mut copy = template.clone();
        let at = Vec3::X * 90.;
        probes.bind(&handle, &mut copy, None, at);
        assert_eq!(copy.envmap_tint.w, 0.);
        probes.bind(&handle, &mut copy, Some(&cubes), at);
        super::update_lighting(&mut copy, || panic!("unlit glass sampled local lights"));
        assert_eq!(copy.lighting, template.lighting);
        assert_eq!((copy.envmap, copy.envmap_tint.w), (near, 1.));
        assert_eq!(materials.get(&handle).unwrap().envmap_tint.w, 0.);

        def.envmap_mask_path = Some("mask".into());
        let masked = materials.add(template.clone());
        probes.record(&masked, &def);
        let mut copy = template;
        probes.bind(&masked, &mut copy, Some(&cubes), at);
        assert_eq!(copy.envmap_tint.w, 0., "never bind an unmasked substitute");
    }
}
