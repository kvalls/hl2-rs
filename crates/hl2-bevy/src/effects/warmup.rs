//! Effect blend variants warmed behind the loading cover (O9). An effect material's pipeline is
//! keyed on its blend kind and depth test (`EffectKey`) and on the camera that draws it; Bevy
//! creates it the first time a quad or skinned studio decal of that kind draws, synchronously on
//! macOS, so the first muzzle flash, impact, sprite or blood decal used to compile mid-play. While
//! the variant warm-up runs, one zero-area quad per key among the map's effect materials is drawn
//! by the main view (layer 0) and by the viewmodel camera (layer 1, on whenever a weapon is
//! warmed), plus one degenerate skinned decal triangle on layer 0 when a skinned entity exists,
//! outside the effect pools so their counts stay as they were; all warm-up entities go when the
//! warm-up ends.
use super::{EffectKey, EffectMaterial, Effects};
use crate::rendering::{MaterialKey, SourceEntity, SourceMaterial, variant_warmup::VariantWarmup};
use bevy::{
    asset::{Assets, Handle},
    camera::visibility::{NoFrustumCulling, RenderLayers},
    ecs::{
        component::Component,
        entity::Entity,
        query::With,
        system::{Commands, Query, Res, ResMut},
    },
    light::NotShadowCaster,
    mesh::{
        Mesh, Mesh3d, MeshTag, PrimitiveTopology, VertexAttributeValues,
        morph::{MeshMorphWeights, MorphAttributes},
        skinning::SkinnedMesh,
    },
    pbr::MeshMaterial3d,
    prelude::AlphaMode,
    transform::components::Transform,
};

/// One warm-up quad or skinned decal triangle of an effect blend state.
#[derive(Component)]
pub(crate) struct WarmingEffect;

type EffectAssets<'w> = (
    Res<'w, Assets<EffectMaterial>>,
    ResMut<'w, Assets<SourceMaterial>>,
    ResMut<'w, Assets<Mesh>>,
);
type SkinnedSources<'w, 's> = Query<'w, 's, &'static SkinnedMesh, With<SourceEntity>>;
type SkinnedFadeDraws<'w, 's> = Query<
    'w,
    's,
    (
        &'static SkinnedMesh,
        Option<&'static MeshMorphWeights>,
        &'static MeshMaterial3d<SourceMaterial>,
        &'static crate::rendering::ModelLit,
    ),
>;

/// The distinct pipeline keys among `materials`, with one material and `ignore_z` flag of each.
fn distinct_keys<'a>(
    materials: impl Iterator<Item = (&'a bevy::asset::Handle<EffectMaterial>, &'a EffectMaterial)>,
) -> Vec<(&'a bevy::asset::Handle<EffectMaterial>, bool)> {
    let mut seen: Vec<EffectKey> = Vec::new();
    let mut handles = Vec::new();
    for (handle, material) in materials {
        let key = EffectKey::from(material);
        if !seen.contains(&key) {
            seen.push(key);
            handles.push((handle, material.ignore_z));
        }
    }
    handles
}

fn skinned_triangle_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0f32; 3]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32, 0., 1.]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0f32; 2]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0f32; 2]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1f32; 4]; 3]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(vec![[0, 0, 0, 0]; 3]),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1f32, 0., 0., 0.]; 3]);
    let _ = mesh.generate_skinned_mesh_bounds();
    mesh
}

fn skinned_morphed_triangle_mesh() -> Mesh {
    let mut mesh = skinned_triangle_mesh();
    mesh.set_morph_targets(vec![MorphAttributes::default(); 3]);
    mesh
}

/// Distinct `AlphaMode::Blend` ragdoll-fade `SourceMaterial` pipelines for skinned (and morphed)
/// `ModelLit` draws, warmed behind the loading cover before `present_ragdoll_fades` triggers them.
fn spawn_ragdoll_fade_warmups(
    commands: &mut Commands,
    draws: &SkinnedFadeDraws,
    materials: &mut Assets<SourceMaterial>,
    meshes: &mut Assets<Mesh>,
) {
    let mut seen: Vec<(MaterialKey, bool)> = Vec::new();
    let mut plain_mesh: Option<Handle<Mesh>> = None;
    let mut morph_mesh: Option<Handle<Mesh>> = None;
    for (skin, morph, MeshMaterial3d(mat_handle), lit) in draws {
        let Some(base) = materials.get(mat_handle) else {
            continue;
        };
        if matches!(base.alpha, AlphaMode::Blend) {
            continue;
        }
        let mut fade = SourceMaterial {
            alpha: AlphaMode::Blend,
            ..base.clone()
        };
        if lit.reflects() {
            fade.envmap_tint.w = 1.0;
        }
        let key = (MaterialKey::from(&fade), morph.is_some());
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let mesh = if key.1 {
            morph_mesh
                .get_or_insert_with(|| meshes.add(skinned_morphed_triangle_mesh()))
                .clone()
        } else {
            plain_mesh
                .get_or_insert_with(|| meshes.add(skinned_triangle_mesh()))
                .clone()
        };
        let mut entity = commands.spawn((
            crate::campaign::MapOwned,
            WarmingEffect,
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(fade)),
            skin.clone(),
            Transform::IDENTITY,
            NoFrustumCulling,
            NotShadowCaster,
            RenderLayers::layer(0),
        ));
        if key.1 {
            entity.insert(MeshMorphWeights::Value { weights: vec![0.0] });
        }
    }
}

/// The distinct `SourceMaterial` pipeline keys among precached gib/projectile models, plus their
/// runtime studio-lit (`SOURCE_MODEL_LIT`) and fade-out (`AlphaMode::Blend`) variants.
fn distinct_gib_materials(
    effects: &Effects,
    materials: &mut Assets<SourceMaterial>,
) -> Vec<Handle<SourceMaterial>> {
    let mut seen: Vec<(MaterialKey, AlphaMode)> = Vec::new();
    let mut handles = Vec::new();
    let mut record =
        |key: MaterialKey, alpha: AlphaMode, make: &mut dyn FnMut() -> Handle<SourceMaterial>| {
            if !seen.contains(&(key, alpha)) {
                seen.push((key, alpha));
                handles.push(make());
            }
        };
    for (_, mat_handle) in effects.grenade_meshes.values().flatten() {
        let Some(base) = materials.get(mat_handle).cloned() else {
            continue;
        };
        record(MaterialKey::from(&base), base.alpha, &mut || {
            mat_handle.clone()
        });
        let mut lit = base;
        lit.lighting.params.x = 1.0;
        let lit_alpha = lit.alpha;
        record(MaterialKey::from(&lit), lit_alpha, &mut || {
            materials.add(lit.clone())
        });
        if lit_alpha != AlphaMode::Blend {
            let mut fade = lit;
            fade.alpha = AlphaMode::Blend;
            record(MaterialKey::from(&fade), AlphaMode::Blend, &mut || {
                materials.add(fade.clone())
            });
        }
    }
    handles
}

fn spawn_quad_warmups(
    commands: &mut Commands,
    quad: &Handle<Mesh>,
    decal: Option<&Handle<Mesh>>,
    skin: Option<&SkinnedMesh>,
    (handles, layers): (&[(&Handle<EffectMaterial>, bool)], &[usize]),
) {
    for (handle, ignore_z) in handles {
        for &layer in layers {
            commands.spawn((
                crate::campaign::MapOwned,
                WarmingEffect,
                Mesh3d(quad.clone()),
                MeshTag::new(0),
                MeshMaterial3d((*handle).clone()),
                Transform::IDENTITY,
                NoFrustumCulling,
                NotShadowCaster,
                RenderLayers::layer(layer),
            ));
        }
        if !*ignore_z && let (Some(skin), Some(decal)) = (skin, decal) {
            commands.spawn((
                crate::campaign::MapOwned,
                WarmingEffect,
                Mesh3d(decal.clone()),
                MeshTag::new(0),
                MeshMaterial3d((*handle).clone()),
                skin.clone(),
                Transform::IDENTITY,
                NoFrustumCulling,
                NotShadowCaster,
                RenderLayers::layer(0),
            ));
        }
    }
}

fn spawn_effect_quad_and_gib_warmups(
    commands: &mut Commands,
    effects: &Effects,
    materials: &Assets<EffectMaterial>,
    source_materials: &mut Assets<SourceMaterial>,
    meshes: &mut Assets<Mesh>,
    skinned: &SkinnedSources,
) {
    let handles = distinct_keys(
        effects
            .materials
            .values()
            .filter_map(|handle| Some((handle, materials.get(handle)?))),
    );
    let gib_handles = distinct_gib_materials(effects, source_materials);
    if handles.is_empty() && gib_handles.is_empty() {
        return;
    }
    // The quad layout every effect quad draws with, with nothing to rasterize.
    let quad = meshes.add(super::mesh(
        vec![[0.; 3]; 4],
        vec![[0.; 2]; 4],
        vec![[0.; 4]; 4],
        vec![0, 1, 2, 0, 2, 3],
        false,
    ));
    let skin = (!handles.is_empty())
        .then(|| skinned.iter().next().cloned())
        .flatten();
    let decal = skin.as_ref().map(|_| meshes.add(skinned_triangle_mesh()));
    // The sky camera draws the systems that a map places in its miniature sky.
    let layers: &[usize] = if effects.source.pcf_library.placed {
        &[0, 1, 4]
    } else {
        &[0, 1]
    };
    let quads = (&handles[..], layers);
    spawn_quad_warmups(commands, &quad, decal.as_ref(), skin.as_ref(), quads);
    for handle in gib_handles {
        commands.spawn((
            crate::campaign::MapOwned,
            WarmingEffect,
            Mesh3d(quad.clone()),
            MeshMaterial3d(handle),
            Transform::IDENTITY,
            NoFrustumCulling,
            RenderLayers::layer(0),
        ));
    }
}

/// Runs while `VariantWarmup` exists, before `warm_hidden_variants`, so it sees the last frame.
pub(crate) fn warm_effect_variants(
    mut commands: Commands,
    (warmup, effects): (Res<VariantWarmup>, Option<Res<Effects>>),
    (materials, mut source_materials, mut meshes): EffectAssets,
    (warming, skinned, fade_draws): (
        Query<Entity, With<WarmingEffect>>,
        SkinnedSources,
        SkinnedFadeDraws,
    ),
) {
    if !warmup.active() {
        for entity in &warming {
            commands.entity(entity).despawn();
        }
        return;
    }
    if !warming.is_empty() {
        return;
    }
    spawn_ragdoll_fade_warmups(
        &mut commands,
        &fade_draws,
        &mut source_materials,
        &mut meshes,
    );
    if let Some(effects) = effects {
        spawn_effect_quad_and_gib_warmups(
            &mut commands,
            &effects,
            &materials,
            &mut source_materials,
            &mut meshes,
            &skinned,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EffectMaterial, Effects, SourceEntity, SourceMaterial, WarmingEffect, distinct_keys,
        warm_effect_variants,
    };
    use crate::rendering::{
        MaterialKey,
        variant_warmup::{VariantWarmup, warm_hidden_variants},
    };
    use bevy::{
        asset::{Assets, Handle},
        camera::visibility::RenderLayers,
        ecs::{query::With, schedule::IntoScheduleConfigs},
        light::NotShadowCaster,
        mesh::{Mesh, Mesh3d, skinning::SkinnedMesh},
        pbr::MeshMaterial3d,
        prelude::{AlphaMode, App, Update},
    };
    use std::collections::BTreeMap;

    fn material(kind: usize, ignore_z: bool) -> EffectMaterial {
        EffectMaterial {
            texture: Handle::default(),
            parameters: bevy::math::Vec4::ZERO,
            quad_rows: Handle::default(),
            kind,
            ignore_z,
        }
    }

    #[test]
    fn one_material_per_blend_kind_and_depth_test() {
        let handles: Vec<Handle<EffectMaterial>> = (0..4)
            .map(|i| {
                Handle::Uuid(
                    bevy::asset::uuid::Uuid::from_u128(i + 1),
                    Default::default(),
                )
            })
            .collect();
        let materials = [
            material(1, false),
            material(1, false),
            material(2, false),
            material(1, true),
        ];
        let picked = distinct_keys(handles.iter().zip(materials.iter()));
        assert_eq!(
            picked,
            [
                (&handles[0], false),
                (&handles[2], false),
                (&handles[3], true)
            ]
        );
    }

    #[test]
    fn warm_effect_variants_spawns_world_viewmodel_and_skinned_draws_then_despawns() {
        let mut app = App::new();
        app.init_resource::<Assets<EffectMaterial>>();
        app.init_resource::<Assets<SourceMaterial>>();
        app.init_resource::<Assets<Mesh>>();
        app.insert_resource(VariantWarmup::new());
        let a = app
            .world_mut()
            .resource_mut::<Assets<EffectMaterial>>()
            .add(material(2, false));
        let b = app
            .world_mut()
            .resource_mut::<Assets<EffectMaterial>>()
            .add(material(3, true));
        app.insert_resource(Effects::new(
            (
                BTreeMap::from([("decal".into(), a), ("glow".into(), b)]),
                Default::default(),
            ),
            BTreeMap::new(),
            Vec::new(),
        ));
        let joint = app.world_mut().spawn_empty().id();
        app.world_mut().spawn((
            SourceEntity(0),
            SkinnedMesh {
                inverse_bindposes: Handle::default(),
                joints: vec![joint],
            },
        ));
        app.add_systems(
            Update,
            (
                warm_effect_variants
                    .run_if(bevy::prelude::resource_exists::<VariantWarmup>)
                    .before(warm_hidden_variants),
                warm_hidden_variants,
            ),
        );

        // Two distinct keys => 4 quad entities (layers 0 + 1) + 1 skinned decal entity (key a, !ignore_z).
        app.update();
        app.update();
        let mut q = app.world_mut().query_filtered::<(
            &MeshMaterial3d<EffectMaterial>,
            &RenderLayers,
            Option<&SkinnedMesh>,
            &Mesh3d,
        ), With<WarmingEffect>>();
        let spawned: Vec<_> = q.iter(app.world()).collect();
        assert_eq!(spawned.len(), 5, "should spawn once across frames");
        assert_eq!(spawned.iter().filter(|(_, _, s, _)| s.is_some()).count(), 1);

        // Advance through frames 3 & 4, then frame 5 cleanup despawns every WarmingEffect.
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().get_resource::<VariantWarmup>().is_none());
        let mut remaining = app.world_mut().query_filtered::<(), With<WarmingEffect>>();
        assert_eq!(remaining.iter(app.world()).count(), 0);
    }

    #[test]
    fn warm_effect_variants_warms_distinct_gib_model_lit_and_fade_variants() {
        let mut app = App::new();
        app.init_resource::<Assets<EffectMaterial>>();
        app.init_resource::<Assets<SourceMaterial>>();
        app.init_resource::<Assets<Mesh>>();
        app.insert_resource(VariantWarmup::new());
        let fallback = crate::assets::MaterialData::default();
        let mat_a = crate::rendering::make_material(
            &fallback,
            Handle::default(),
            Handle::default(),
            None,
            (&Handle::default(), &Handle::default(), &Handle::default()),
        );
        let mat_b = mat_a.clone();
        let handle_a = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(mat_a);
        let handle_b = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(mat_b);
        app.insert_resource(Effects::new(
            Default::default(),
            BTreeMap::from([
                ("gib_a.mdl#0".into(), vec![(Handle::default(), handle_a)]),
                ("gib_b.mdl#0".into(), vec![(Handle::default(), handle_b)]),
            ]),
            Vec::new(),
        ));
        app.add_systems(
            Update,
            (
                warm_effect_variants
                    .run_if(bevy::prelude::resource_exists::<VariantWarmup>)
                    .before(warm_hidden_variants),
                warm_hidden_variants,
            ),
        );

        app.update();
        let mut q = app.world_mut().query_filtered::<(
            &MeshMaterial3d<SourceMaterial>,
            Option<&NotShadowCaster>,
        ), With<WarmingEffect>>();
        let mats = app.world().resource::<Assets<SourceMaterial>>();
        let warmed: Vec<_> = q
            .iter(app.world())
            .map(|(h, no_shadow)| {
                assert!(no_shadow.is_none(), "gibs cast shadow depth prepasses");
                let m = mats.get(&h.0).unwrap();
                (MaterialKey::from(m), m.alpha, m.lighting.params.x)
            })
            .collect();
        // Authored opaque + studio-lit opaque + studio-lit Blend fade; duplicate gib_b deduplicated.
        assert_eq!(warmed.len(), 3);
        assert!(
            warmed
                .iter()
                .any(|(_, a, x)| *a == AlphaMode::Opaque && *x == 0.0)
        );
        assert!(
            warmed
                .iter()
                .any(|(_, a, x)| *a == AlphaMode::Opaque && *x == 1.0)
        );
        assert!(
            warmed
                .iter()
                .any(|(_, a, x)| *a == AlphaMode::Blend && *x == 1.0)
        );

        for _ in 0..4 {
            app.update();
        }
        let mut remaining = app.world_mut().query_filtered::<(), With<WarmingEffect>>();
        assert_eq!(remaining.iter(app.world()).count(), 0);
    }

    #[test]
    fn warm_effect_variants_warms_skinned_and_morphed_ragdoll_fades() {
        let mut app = App::new();
        app.init_resource::<Assets<EffectMaterial>>();
        app.init_resource::<Assets<SourceMaterial>>();
        app.init_resource::<Assets<Mesh>>();
        app.insert_resource(VariantWarmup::new());
        let base = crate::rendering::make_material(
            &crate::assets::MaterialData::default(),
            Handle::default(),
            Handle::default(),
            None,
            (&Handle::default(), &Handle::default(), &Handle::default()),
        );
        let mut already_blend = base.clone();
        already_blend.alpha = AlphaMode::Blend;

        let mats = &mut app.world_mut().resource_mut::<Assets<SourceMaterial>>();
        let h_morph_refl = mats.add(base.clone());
        let h_morph_refl_dup = mats.add(base.clone());
        let h_plain = mats.add(base);
        let h_blend = mats.add(already_blend);

        let joint = app.world_mut().spawn_empty().id();
        let skin = SkinnedMesh {
            inverse_bindposes: Handle::default(),
            joints: vec![joint],
        };
        let morph = super::MeshMorphWeights::Value { weights: vec![0.] };
        let lit = || crate::rendering::ModelLit::new(Some(1), String::new(), 1., false);
        app.world_mut().spawn((
            skin.clone(),
            morph.clone(),
            MeshMaterial3d(h_morph_refl),
            lit().reflecting(true),
        ));
        app.world_mut().spawn((
            skin.clone(),
            morph,
            MeshMaterial3d(h_morph_refl_dup),
            lit().reflecting(true),
        ));
        app.world_mut()
            .spawn((skin.clone(), MeshMaterial3d(h_plain), lit()));
        app.world_mut()
            .spawn((skin, MeshMaterial3d(h_blend), lit()));

        app.add_systems(
            Update,
            (
                warm_effect_variants
                    .run_if(bevy::prelude::resource_exists::<VariantWarmup>)
                    .before(warm_hidden_variants),
                warm_hidden_variants,
            ),
        );

        app.update();
        let mut q = app.world_mut().query_filtered::<(
            &MeshMaterial3d<SourceMaterial>,
            &Mesh3d,
            Option<&super::MeshMorphWeights>,
        ), With<WarmingEffect>>();
        let mats = app.world().resource::<Assets<SourceMaterial>>();
        let meshes = app.world().resource::<Assets<Mesh>>();
        let warmed: Vec<_> = q
            .iter(app.world())
            .map(|(h, mesh, w)| {
                let m = mats.get(&h.0).unwrap();
                let has_morph_attrs = meshes.get(&mesh.0).unwrap().has_morph_targets();
                (m.alpha, m.envmap_tint.w, w.is_some(), has_morph_attrs)
            })
            .collect();
        // Reflective morphed (promoted to envmap_tint.w == 1.0, deduped) + unmorphed opaque; already_blend skipped.
        assert_eq!(warmed.len(), 2);
        assert!(warmed.contains(&(AlphaMode::Blend, 1.0, true, true)));
        assert!(warmed.contains(&(AlphaMode::Blend, 0.0, false, false)));

        for _ in 0..4 {
            app.update();
        }
        let mut remaining = app.world_mut().query_filtered::<(), With<WarmingEffect>>();
        assert_eq!(remaining.iter(app.world()).count(), 0);
    }
}
