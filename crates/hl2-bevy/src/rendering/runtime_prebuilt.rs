//! Off-thread mesh, LOD, morph-target, and skin-attribute builders for late-precached NPCs and
//! props (O50), leaving only cheap asset handle insertion and entity spawning for `PostUpdate`.
pub(crate) use super::face_split::MaterialDefs;
use super::{
    AnimatedMesh, MaterialData, entity_modulation, entity_transform, face_split, lod,
    runtime::{
        BodyDrawExtras, BodyDrawSpec, BodyDrawTarget, TemplateDrawAssets, TemplateDrawWorld,
        build_template_weapon_draws_for_keys, entity_instance, named_material,
        npc_weapon_draw_keys, spawn_body_draw_entity, spawn_npc_weapon_draw_entity,
        spawn_skeleton_root,
    },
};
use crate::{assets::faces, gpu_skinning::Skeleton};
use bevy::{
    asset::{Assets, RenderAssetUsages},
    mesh::Mesh,
    prelude::{Commands, Transform, Visibility},
};
use hl2_simulation::npc_weapons::NpcWeaponDef;
use source_assets::{eyes::Eyeball, flexes::FaceModel};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub(crate) struct PrebuiltCoarserLods {
    root_triangles: usize,
    root_vertices: Option<Arc<lod::Vertices>>,
    levels: lod::BuiltLevels,
}

pub(crate) struct PrebuiltBodyDraw {
    name: String,
    lit: bool,
    triangles: usize,
    root: lod::BuiltRoot,
    animation: Option<AnimatedMesh>,
    needs_skeleton: bool,
    eye: Option<Eyeball>,
    coarser: Option<PrebuiltCoarserLods>,
}

pub(crate) struct PrebuiltNpcWeaponDraw {
    weapon_key: String,
    name: String,
    lit: bool,
    triangles: usize,
    mesh: Mesh,
    animation: AnimatedMesh,
}

pub(crate) struct PrebuiltTemplateDraws {
    body: Vec<PrebuiltBodyDraw>,
    weapons: Vec<PrebuiltNpcWeaponDraw>,
}

fn build_coarser_lods(
    world: &modkit_core::World,
    asset_key: &str,
    name: &str,
    definition: &MaterialData,
    (scale, rig_joints): (f32, Option<usize>),
    (animation, morph, face): (
        Option<&AnimatedMesh>,
        Option<&super::face_flex::MorphChannels>,
        Option<&FaceModel>,
    ),
) -> Option<PrebuiltCoarserLods> {
    let lods = world.model_lods.get(asset_key)?;
    let surfaces = world.model_assets.get(asset_key)?;
    let first = surfaces
        .iter()
        .find(|s| s.material == name && !s.vertices.is_empty())?;
    let flexes = morph.is_none()
        && animation.is_some_and(|a| {
            !a.vertices.flex.is_empty()
                && face.is_some_and(|f| lod::face_deforms(f, &a.vertices.flex))
        });
    let root_vertices = animation
        .filter(|_| flexes)
        .map(|a| Arc::clone(&a.vertices));
    let root_triangles = surfaces
        .iter()
        .filter(|s| s.material == name)
        .map(|s| s.indices.len() / 3)
        .sum();
    let levels = lod::Coarser {
        lods,
        material: name,
        definition,
        first,
        scale,
        joint_count: rig_joints,
        has_animation: animation.is_some(),
        flexes,
        morph,
        face,
    }
    .build_meshes();
    Some(PrebuiltCoarserLods {
        root_triangles,
        root_vertices,
        levels,
    })
}

pub(crate) struct BodyPrebuildContext<'a> {
    pub defs: MaterialDefs<'a>,
    pub faces: &'a BTreeMap<String, Arc<FaceModel>>,
    pub eyes: &'a BTreeMap<(String, String), Eyeball>,
    pub cpu_skinning: bool,
    pub split_faces: bool,
}

/// Build root meshes, GPU skin attributes, facial morph targets, and coarser LODs on a worker
/// thread for a runtime model (`id` is the local entity index on the worker world).
pub(crate) fn prebuild_body_draws(
    world: &modkit_core::World,
    instance: &modkit_core::ModelInstance,
    id: usize,
    ctx: &BodyPrebuildContext<'_>,
) -> Vec<PrebuiltBodyDraw> {
    let BodyPrebuildContext {
        defs,
        faces,
        eyes,
        cpu_skinning,
        split_faces,
    } = *ctx;
    let asset_key = instance.asset_key();
    let Some(surfaces) = world.model_assets.get(&asset_key) else {
        return Vec::new();
    };
    let batches = face_split::model_batches_with(
        surfaces,
        instance.scale,
        defs,
        faces,
        (world, id),
        split_faces,
    );
    let rig_joints = (!cpu_skinning)
        .then(|| {
            world
                .rigs
                .get(&asset_key)
                .filter(|r| !r.bones.is_empty() && r.bones.len() < 256)
                .map(|r| r.bones.len() + 1)
        })
        .flatten();
    let face = faces.get(&asset_key).map(Arc::as_ref);
    let fallback = MaterialData::default();
    let mut out = Vec::with_capacity(batches.len());
    for (name, mut batch) in batches {
        let definition = defs.get(&name).unwrap_or(&fallback);
        let lit = batch.model && !definition.unlit && !definition.camera;
        let triangles = batch.indices.len() / 3;
        let mut animation = batch.skin.iter().any(|(_, w)| w.is_some()).then(|| {
            AnimatedMesh::from_batch(
                &mut batch,
                (Some(id), None),
                (asset_key.clone(), instance.scale),
                true,
            )
        });
        let needs_skeleton = animation.is_some() && rig_joints.is_some();
        let eye = eyes.get(&(asset_key.clone(), name.clone())).cloned();
        let root = lod::build_root_mesh(lod::RootBuildInput {
            batch,
            joint_count: rig_joints,
            vertices: animation.as_ref().map(|a| &*a.vertices),
            scale: instance.scale,
            face,
            has_animation: animation.is_some(),
            private_mesh: eye.is_some(),
        });
        let coarser = (eye.is_none() && !animation.as_ref().is_some_and(|_| !needs_skeleton))
            .then(|| {
                build_coarser_lods(
                    world,
                    &asset_key,
                    &name,
                    definition,
                    (instance.scale, rig_joints),
                    (animation.as_ref(), root.morph.as_deref(), face),
                )
            })
            .flatten();
        if let Some(anim) = &mut animation {
            anim.morph = root.morph.clone();
        }
        out.push(PrebuiltBodyDraw {
            name,
            lit,
            triangles,
            root,
            animation,
            needs_skeleton,
            eye,
            coarser,
        });
    }
    out
}

fn npc_weapon_keys(
    world: &modkit_core::World,
    id: usize,
    equipment: &str,
    activities: &BTreeSet<String>,
    weapon_defs: &BTreeMap<String, NpcWeaponDef>,
) -> BTreeSet<String> {
    let class = world.entities[id].class();
    let mut classes: BTreeSet<String> =
        hl2_simulation::npc_weapons::usable_weapons(class, activities, weapon_defs)
            .into_iter()
            .collect();
    if let Some(eq) = world.entities[id]
        .get("additionalequipment")
        .filter(|s| !s.is_empty())
    {
        classes.insert(eq.to_ascii_lowercase());
    }
    if !equipment.trim().is_empty() {
        classes.insert(equipment.trim().to_ascii_lowercase());
    }
    classes
        .into_iter()
        .filter_map(|w| weapon_defs.get(&w))
        .map(|d| d.world_model.to_lowercase())
        .filter(|m| !m.is_empty())
        .map(|m| format!("{m}#0"))
        .collect()
}

fn prebuild_npc_weapon_draws(
    world: &modkit_core::World,
    instance: &modkit_core::ModelInstance,
    id: usize,
    equipment: &str,
    defs: MaterialDefs<'_>,
    weapon_defs: &BTreeMap<String, NpcWeaponDef>,
) -> Vec<PrebuiltNpcWeaponDraw> {
    let asset_key = instance.asset_key();
    let Some(owner_rig) = world.rigs.get(&asset_key) else {
        return Vec::new();
    };
    let keys = npc_weapon_keys(world, id, equipment, &owner_rig.activities, weapon_defs);
    let scale_mat = bevy::math::Mat4::from_scale(bevy::math::Vec3::splat(instance.scale));
    let fallback = MaterialData::default();
    let mut out = Vec::new();
    for weapon_key in keys {
        let (Some(surfaces), Some(weapon_rig)) = (
            world.model_assets.get(&weapon_key),
            world.rigs.get(&weapon_key),
        ) else {
            continue;
        };
        let mut batches = BTreeMap::<String, super::Batch>::new();
        for s in surfaces.iter().filter(|s| !s.indices.is_empty()) {
            batches.entry(s.material.clone()).or_default().append(
                s,
                scale_mat,
                defs.get(&s.material),
            );
        }
        for (name, mut batch) in batches {
            if !batch.skin.iter().any(|(_, w)| w.is_some()) {
                continue;
            }
            let definition = defs.get(&name).unwrap_or(&fallback);
            let lit = batch.model && !definition.unlit && !definition.camera;
            let triangles = batch.indices.len() / 3;
            let animation = AnimatedMesh::from_batch(
                &mut batch,
                (Some(id), Some(weapon_key.clone())),
                (weapon_key.clone(), instance.scale),
                false,
            );
            let mut mesh = batch.mesh();
            lod::apply_skin_attributes(
                &mut mesh,
                &animation.vertices.bind,
                weapon_rig.bones.len() + 1,
            );
            mesh.asset_usage = RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD;
            out.push(PrebuiltNpcWeaponDraw {
                weapon_key: weapon_key.clone(),
                name,
                lit,
                triangles,
                mesh,
                animation,
            });
        }
    }
    out
}

/// Prebuild body, eye, LOD, morph-target, and NPC world-weapon meshes on a worker thread for
/// one NPC pool template before [`collect_templates`] moves its entity/instance out of `world`.
pub(crate) fn prebuild_npc_template_draws(
    world: &modkit_core::World,
    id: usize,
    equipment: &str,
    defs: MaterialDefs<'_>,
    faces: &faces::Faces,
    weapon_defs: &BTreeMap<String, NpcWeaponDef>,
    cpu_skinning: bool,
) -> Option<PrebuiltTemplateDraws> {
    let instance = entity_instance(world, id)?;
    let body = prebuild_body_draws(
        world,
        instance,
        id,
        &BodyPrebuildContext {
            defs,
            faces: &faces.flexes,
            eyes: &faces.eyes,
            cpu_skinning,
            split_faces: cpu_skinning,
        },
    );
    let weapons = if !cpu_skinning && body.iter().any(|d| d.needs_skeleton) {
        prebuild_npc_weapon_draws(world, instance, id, equipment, defs, weapon_defs)
    } else {
        Vec::new()
    };
    Some(PrebuiltTemplateDraws { body, weapons })
}

struct BodyInstallContext<'a> {
    cache: &'a super::ModelCache,
    world: &'a modkit_core::World,
    instance: &'a modkit_core::ModelInstance,
    id: usize,
    transform: Transform,
    visibility: Visibility,
    skeleton_visibility: Visibility,
}

fn install_body_draws(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<super::SourceMaterial>,
    inverse_binds: &mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    ctx: &BodyInstallContext<'_>,
    body: Vec<PrebuiltBodyDraw>,
) -> (usize, Option<Skeleton>) {
    let modulation = entity_modulation(ctx.world, ctx.id);
    let asset_key = ctx.instance.asset_key();
    let rig = ctx
        .world
        .rigs
        .get(&asset_key)
        .filter(|r| !r.bones.is_empty() && r.bones.len() < 256);
    let mut skeleton = None;
    if body.iter().any(|d| d.needs_skeleton)
        && let Some(rig) = rig
    {
        let root = spawn_skeleton_root(commands, ctx.id, ctx.skeleton_visibility);
        skeleton = Some(Skeleton::spawn(
            commands,
            inverse_binds,
            rig,
            ctx.instance.scale,
            root,
        ));
    }
    let fx_entry = ctx
        .world
        .entities
        .get(ctx.id)
        .and_then(hl2_simulation::render_fx::RenderFxEntry::from_entity);
    let count = body.len();
    for mut draw in body {
        let material = named_material(materials, ctx.cache, &draw.name, draw.lit, modulation);
        if let Some(fx) = fx_entry
            && let Some(mut mat) = materials.get_mut(&material)
        {
            super::render_fx::promote_material(&mut mat, fx);
        }
        let base_opacity = fx_entry.map(|_| {
            ctx.cache
                .definitions
                .get(&draw.name)
                .map_or(1., |d| d.opacity)
        });
        let root_mesh = meshes.add(draw.root.mesh);
        let levels = draw.coarser.map(|c| {
            lod::ModelLevels::from_prebuilt(
                root_mesh.clone(),
                c.root_triangles,
                c.root_vertices,
                c.levels,
                meshes,
            )
        });
        if let Some(anim) = &mut draw.animation {
            anim.entity = Some(ctx.id);
            anim.morph = draw.root.morph;
            anim.gpu = skeleton.clone();
        }
        spawn_body_draw_entity(
            commands,
            ctx.cache,
            BodyDrawTarget {
                id: ctx.id,
                instance: ctx.instance,
                transform: ctx.transform,
                visibility: ctx.visibility,
            },
            BodyDrawSpec {
                name: &draw.name,
                mesh: root_mesh,
                material,
                lit: draw.lit,
                triangles: draw.triangles,
            },
            BodyDrawExtras {
                eye: draw.eye,
                levels,
                animation: draw.animation,
                render_fx: base_opacity,
            },
        );
    }
    (count, skeleton)
}

/// Install prebuilt hidden NPC template draws (and any already-resident map weapon draws) in `PostUpdate`.
pub(crate) fn install_prebuilt_npc_template_draws(
    commands: &mut Commands,
    mut assets: TemplateDrawAssets<'_>,
    ctx: TemplateDrawWorld<'_>,
    template_id: usize,
    prebuilt: PrebuiltTemplateDraws,
) -> usize {
    let Some(instance) = entity_instance(ctx.world, template_id) else {
        return 0;
    };
    let modulation = entity_modulation(ctx.world, template_id);
    let (mut draws, skeleton) = install_body_draws(
        commands,
        assets.meshes,
        assets.materials,
        assets.inverse_binds,
        &BodyInstallContext {
            cache: ctx.cache,
            world: ctx.world,
            instance,
            id: template_id,
            transform: entity_transform(instance.origin, glam::Quat::IDENTITY),
            visibility: Visibility::Hidden,
            skeleton_visibility: Visibility::Hidden,
        },
        prebuilt.body,
    );
    let asset_key = instance.asset_key();
    let mut installed_weapons = BTreeSet::new();
    if let (Some(skeleton), Some(owner_rig)) = (skeleton.as_ref(), ctx.world.rigs.get(&asset_key)) {
        for mut w in prebuilt.weapons {
            let Some(weapon_rig) = ctx.world.rigs.get(&w.weapon_key) else {
                continue;
            };
            installed_weapons.insert(w.weapon_key.clone());
            let merged = Skeleton::merged(
                assets.inverse_binds,
                weapon_rig,
                owner_rig,
                skeleton,
                instance.scale,
            );
            let material = named_material(assets.materials, ctx.cache, &w.name, w.lit, modulation);
            w.animation.entity = Some(template_id);
            w.animation.gpu = Some(merged.clone());
            spawn_npc_weapon_draw_entity(
                commands,
                ctx.cache,
                (template_id, instance, &w.name, w.lit, w.triangles),
                (
                    w.weapon_key,
                    assets.meshes.add(w.mesh),
                    material,
                    merged,
                    w.animation,
                ),
            );
            draws += 1;
        }
        // Weapons already resident on the map were skipped by the NPC loader and still attach here.
        let mut extra_keys = npc_weapon_draw_keys(&ctx, owner_rig, template_id);
        extra_keys.retain(|k| !installed_weapons.contains(k));
        if !extra_keys.is_empty() {
            draws += build_template_weapon_draws_for_keys(
                commands,
                &mut assets,
                &ctx,
                (instance, template_id),
                Some(skeleton),
                &extra_keys,
            );
        }
    }
    draws
}

/// Install prebuilt prop/pickup draws on the main thread from [`prebuild_body_draws`] output.
pub(crate) fn install_prebuilt_prop_draws(
    commands: &mut Commands,
    (meshes, materials, inverse_binds): (
        &mut Assets<Mesh>,
        &mut Assets<super::SourceMaterial>,
        &mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    ),
    cache: &super::ModelCache,
    world: &modkit_core::World,
    (id, transform): (usize, Transform),
    prebuilt: Vec<PrebuiltBodyDraw>,
) -> usize {
    let Some(instance) = entity_instance(world, id) else {
        return 0;
    };
    install_body_draws(
        commands,
        meshes,
        materials,
        inverse_binds,
        &BodyInstallContext {
            cache,
            world,
            instance,
            id,
            transform,
            visibility: Visibility::Inherited,
            skeleton_visibility: Visibility::Inherited,
        },
        prebuilt,
    )
    .0
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::{App, Name, Update};
    use modkit_core::{Surface, Vertex, World};

    #[test]
    fn prebuild_body_and_prop_install_match_entity_components() {
        let mut world = World::default();
        let entity = modkit_core::Entity {
            properties: vec![("classname".into(), "prop_physics".into())],
        };
        world.entities.push(entity);
        let instance = modkit_core::ModelInstance {
            background: false,
            model: "models/props_c17/oildrum001.mdl".into(),
            origin: glam::Vec3::ZERO,
            angles: glam::Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "prop_physics".into(),
            solid: true,
            solid_mode: None,
            entity: Some(0),
            look: String::new(),
        };
        world.model_instances.push(instance.clone());
        let tri = Surface {
            background: false,
            material: "models/props_c17/oil_drum001a".into(),
            lightmap: None,
            flex_source: Some(modkit_core::FlexSource {
                bodypart: 0,
                model: 0,
                mesh: 0,
                vertex_ids: vec![0, 1, 2],
                tangents: Vec::new(),
                baked_vertices: Vec::new(),
            }),
            vertices: [
                glam::Vec3::new(0., 0., 0.),
                glam::Vec3::new(4., 0., 0.),
                glam::Vec3::new(0., 4., 0.),
            ]
            .into_iter()
            .map(|position| Vertex {
                position,
                normal: glam::Vec3::Z,
                uv: glam::Vec2::ZERO,
                light_uv: glam::Vec2::ZERO,
                color: [255; 4],
                skin: None,
            })
            .collect(),
            indices: vec![0, 1, 2],
        };
        world.model_assets.insert(instance.asset_key(), vec![tri]);

        let empty_defs = BTreeMap::new();
        let prebuilt = prebuild_body_draws(
            &world,
            &instance,
            0,
            &BodyPrebuildContext {
                defs: MaterialDefs {
                    primary: &empty_defs,
                    secondary: None,
                },
                faces: &BTreeMap::new(),
                eyes: &BTreeMap::new(),
                cpu_skinning: false,
                split_faces: true,
            },
        );
        assert_eq!(prebuilt.len(), 1);
        assert!(prebuilt[0].lit);
        assert_eq!(prebuilt[0].triangles, 1);

        let mut app = App::new();
        app.insert_resource(Assets::<Mesh>::default());
        app.insert_resource(Assets::<super::super::SourceMaterial>::default());
        app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
        app.insert_resource(super::super::ModelCache::default());
        let world_clone = world.clone();
        let prebuilt_cell = std::sync::Mutex::new(Some(prebuilt));
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  mut meshes: bevy::prelude::ResMut<Assets<Mesh>>,
                  mut materials: bevy::prelude::ResMut<Assets<super::super::SourceMaterial>>,
                  mut inverse_binds: bevy::prelude::ResMut<
                Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
            >,
                  cache: bevy::prelude::Res<super::super::ModelCache>| {
                if let Some(prebuilt) = prebuilt_cell.lock().unwrap().take() {
                    let count = install_prebuilt_prop_draws(
                        &mut commands,
                        (&mut meshes, &mut materials, &mut inverse_binds),
                        &cache,
                        &world_clone,
                        (0, Transform::IDENTITY),
                        prebuilt,
                    );
                    assert_eq!(count, 1);
                }
            },
        );
        app.update();
        let mut q = app.world_mut().query::<(
            &Name,
            &super::super::SourceEntity,
            &super::super::DrawTriangles,
        )>();
        let rows: Vec<_> = q
            .iter(app.world())
            .map(|(n, s, t)| (n.as_str().to_owned(), s.0, t.0))
            .collect();
        assert_eq!(rows, [("models/props_c17/oil_drum001a".into(), 0, 1)]);
    }
}
