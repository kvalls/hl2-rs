//! Static-prop game lumps, model meshes, and installed sequence adapters.
use crate::{bytes, f32le, i32le, u16le, u32le, vec3, vpk::Vfs};
use anyhow::{bail, Context, Result};
use glam::{Mat3, Vec3};
use modkit_core::{parse_vec3, ModelInstance, Surface, World};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Studio header eye position used by an ordinary NPC's default view offset.
/// This is metadata only; activity-specific eye changes are separate behavior.
pub fn read_eye_position(vfs: &Vfs, model: &str) -> Result<Vec3> {
    let data = vfs
        .read(model)?
        .with_context(|| format!("missing model {model}"))?;
    eye_position(&data).with_context(|| format!("studio eye position: {model}"))
}
/// Studio header hull_min/hull_max (studiohdr_t offsets 104/116): the box
/// CreatePhysicsProp sweeps to place a prop.
pub fn read_hull(vfs: &Vfs, model: &str) -> Result<(Vec3, Vec3)> {
    let data = vfs
        .read(model)?
        .with_context(|| format!("missing model {model}"))?;
    eye_position(&data).with_context(|| format!("studio header: {model}"))?;
    let (mins, maxs) = (vec3(&data, 104)?, vec3(&data, 116)?);
    if !(mins.is_finite() && maxs.is_finite()) || mins.cmpgt(maxs).any() {
        bail!("invalid studio hull: {model}");
    }
    Ok((mins, maxs))
}
/// One mstudiobodyparts_t (studiohdr_t numbodyparts/bodypartindex at 232/236): its
/// name, model count and `base` (the body value stride of this group).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BodyPart {
    pub name: String,
    pub models: usize,
    pub base: i32,
}
pub fn body_parts(data: &[u8]) -> Result<Vec<BodyPart>> {
    let count = usize::try_from(i32le(data, 232)?)?;
    let index = usize::try_from(i32le(data, 236)?)?;
    if count > 64 {
        bail!("implausible body part count {count}");
    }
    (0..count)
        .map(|i| {
            let at = index + i * 16;
            let name_at = at
                .checked_add_signed(isize::try_from(i32le(data, at)?)?)
                .context("body part name offset")?;
            let name = data
                .get(name_at..)
                .context("body part name outside the file")?
                .split(|b| *b == 0)
                .next()
                .unwrap_or_default();
            Ok(BodyPart {
                name: String::from_utf8_lossy(name).into_owned(),
                models: usize::try_from(i32le(data, at + 4)?)?,
                base: i32le(data, at + 8)?,
            })
        })
        .collect()
}
/// One mstudiomodel_t's meshes as (material, vertex offset within the model) and its
/// first vertex (vertexindex / sizeof(mstudiovertex_t)). Read here because vmdl 0.2
/// steps submodels after the first with a wrong stride (a zombie's headcrab came out
/// empty); mstudiomodel_t is 148 bytes and mstudiomesh_t 116.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioSubmodel {
    pub vertex_offset: usize,
    pub meshes: Vec<(i32, usize)>,
}
pub fn studio_submodels(data: &[u8]) -> Result<Vec<Vec<StudioSubmodel>>> {
    let count = usize::try_from(i32le(data, 232)?)?;
    let index = usize::try_from(i32le(data, 236)?)?;
    if count > 64 {
        bail!("implausible body part count {count}");
    }
    let offset = |base: usize, relative: i32| {
        base.checked_add_signed(relative as isize)
            .context("studio offset out of range")
    };
    (0..count)
        .map(|i| {
            let part = index + i * 16;
            let models = usize::try_from(i32le(data, part + 4)?)?;
            if models > 256 {
                bail!("implausible submodel count {models}");
            }
            let first = offset(part, i32le(data, part + 12)?)?;
            (0..models)
                .map(|j| {
                    let model = first + j * 148;
                    let mesh_count = usize::try_from(i32le(data, model + 72)?)?;
                    if mesh_count > 4096 {
                        bail!("implausible mesh count {mesh_count}");
                    }
                    let mesh_first = offset(model, i32le(data, model + 76)?)?;
                    let vertex_index = usize::try_from(i32le(data, model + 84)?)?;
                    let meshes = (0..mesh_count)
                        .map(|k| {
                            let mesh = mesh_first + k * 116;
                            Ok((
                                i32le(data, mesh)?,
                                usize::try_from(i32le(data, mesh + 12)?)?,
                            ))
                        })
                        .collect::<Result<_>>()?;
                    Ok(StudioSubmodel {
                        vertex_offset: vertex_index / 48,
                        meshes,
                    })
                })
                .collect()
        })
        .collect()
}
/// An entity's starting body value: the `body` keyvalue (m_nBody), then the class's
/// Spawn bodygroups. Zombies wear their headcrab (CZombie/CFastZombie/CNPC_PoisonZombie
/// Load the body variants of instances whose class changes bodygroups at runtime
/// (RUNTIME_BODYGROUPS) into `model_assets` with their body part table, at map load so the
/// frame systems never read models.
fn append_runtime_body_variants(world: &mut World, vfs: &Vfs, report: &mut ModelReport) {
    runtime_skins::append(world, vfs, report);
    let mut wanted = Vec::new();
    for instance in &world.model_instances {
        let Some(class) = instance
            .entity
            .and_then(|id| world.entities.get(id))
            .map(|e| e.class())
        else {
            continue;
        };
        let Some((_, groups)) = RUNTIME_BODYGROUPS.iter().find(|(c, _)| *c == class) else {
            continue;
        };
        wanted.push((instance.clone(), *groups));
    }
    for (instance, groups) in wanted {
        let path = instance.model.to_lowercase();
        if !world.model_body_parts.contains_key(&path) {
            let parts = match vfs.read(&path).ok().flatten().map(|d| body_parts(&d)) {
                Some(Ok(parts)) => parts,
                _ => {
                    report
                        .errors
                        .push(format!("{path}: no body parts for runtime bodygroups"));
                    continue;
                }
            };
            world.model_body_parts.insert(
                path.clone(),
                parts.iter().map(|p| (p.models, p.base)).collect(),
            );
        }
        let parts = world.model_body_parts[&path].clone();
        for body in body_variants(&parts, instance.body, groups) {
            let variant = ModelInstance {
                body,
                ..instance.clone()
            };
            let key = variant.asset_key();
            if world.model_assets.contains_key(&key) {
                continue;
            }
            match read_model_body(vfs, &path, instance.skin, body) {
                Ok(mut surfaces) => {
                    modkit_core::look::dress(&instance.look, &mut surfaces);
                    world.model_assets.insert(key, surfaces);
                }
                Err(e) => report.errors.push(format!("{key}: {e:#}")),
            }
        }
    }
}
/// The submodel a body value selects in each body part (::GetBodygroup).
pub fn body_selection(parts: &[BodyPart], body: i32) -> Vec<usize> {
    parts
        .iter()
        .map(|p| {
            if p.models <= 1 || p.base <= 0 {
                0
            } else {
                ((body / p.base) % p.models as i32).max(0) as usize
            }
        })
        .collect()
}
fn eye_position(data: &[u8]) -> Result<Vec3> {
    if data.len() > 64 * 1024 * 1024
        || bytes(data, 0, 4)? != b"IDST"
        || !(44..=49).contains(&i32le(data, 4)?)
        || usize::try_from(i32le(data, 76)?)? != data.len()
    {
        bail!("invalid studio header for eye position");
    }
    vec3(data, 80)
}

#[cfg(test)]
mod eye_position_tests {
    use super::*;

    #[test]
    fn studio_eye_rejects_truncated_mismatched_and_nonfinite_metadata() {
        let mut data = vec![0u8; 92];
        data[..4].copy_from_slice(b"IDST");
        data[4..8].copy_from_slice(&44i32.to_le_bytes());
        data[76..80].copy_from_slice(&92i32.to_le_bytes());
        data[88..92].copy_from_slice(&70f32.to_le_bytes());
        assert_eq!(eye_position(&data).unwrap(), Vec3::new(0., 0., 70.));
        assert!(eye_position(&data[..91]).is_err());
        data[88..92].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(eye_position(&data).is_err());
        data[88..92].copy_from_slice(&70f32.to_le_bytes());
        data[4..8].copy_from_slice(&43i32.to_le_bytes());
        assert!(eye_position(&data).is_err());
    }
}

pub fn static_props(bsp: &[u8], lump: &[u8]) -> Result<Vec<ModelInstance>> {
    Ok(read_static_props(bsp, lump)?.instances)
}

#[derive(Default)]
pub(crate) struct StaticPropTable {
    pub instances: Vec<ModelInstance>,
    pub lighting_origins: BTreeMap<usize, Vec3>,
    pub(crate) shadowless: BTreeSet<usize>,
}

pub(crate) fn read_static_props(bsp: &[u8], lump: &[u8]) -> Result<StaticPropTable> {
    if lump.is_empty() {
        return Ok(StaticPropTable::default());
    }
    let count = u32le(lump, 0)? as usize;
    bytes(
        lump,
        4,
        count.checked_mul(16).context("game lump overflow")?,
    )?;
    for n in 0..count {
        let record = &lump[4 + n * 16..4 + (n + 1) * 16];
        if u32le(record, 0)? != 0x73707270 {
            continue;
        }
        if u16le(record, 4)? & 1 != 0 {
            bail!("compressed static-prop lump is unsupported");
        }
        let version = u16le(record, 6)?;
        let data = bytes(bsp, u32le(record, 8)? as usize, u32le(record, 12)? as usize)?;
        return parse_static(data, version);
    }
    Ok(StaticPropTable::default())
}
fn parse_static(data: &[u8], version: u16) -> Result<StaticPropTable> {
    let stride = match version {
        4 => 56,
        5 => 60,
        6 => 64,
        _ => bail!("unsupported static-prop version {version}"),
    };
    let names = u32le(data, 0)? as usize;
    let dictionary = bytes(
        data,
        4,
        names.checked_mul(128).context("prop dictionary overflow")?,
    )?;
    let mut offset = 4 + dictionary.len();
    let leaves = u32le(data, offset)? as usize;
    offset += 4;
    offset += bytes(
        data,
        offset,
        leaves.checked_mul(2).context("prop leaf overflow")?,
    )?
    .len();
    let count = u32le(data, offset)? as usize;
    offset += 4;
    let records = bytes(
        data,
        offset,
        count.checked_mul(stride).context("prop count overflow")?,
    )?;
    let mut props = Vec::with_capacity(count);
    let mut lighting_origins = BTreeMap::new();
    let mut shadowless = BTreeSet::new();
    for (index, record) in records.chunks_exact(stride).enumerate() {
        // StaticPropLump_t stores m_LightingOrigin in world coordinates.
        if record[31] & 0x02 != 0 {
            lighting_origins.insert(index, vec3(record, 44)?);
        }
        // STATIC_PROP_NO_SHADOW (Source SDK public/gamebspfile.h).
        if record[31] & 0x10 != 0 {
            shadowless.insert(index);
        }
        let name = bytes(dictionary, u16le(record, 24)? as usize * 128, 128)?;
        let name = std::str::from_utf8(&name[..name.iter().position(|&b| b == 0).unwrap_or(128)])?;
        props.push(ModelInstance {
            background: false,
            model: name.replace('\\', "/"),
            origin: vec3(record, 0)?,
            angles: vec3(record, 12)?,
            skin: usize::try_from(i32le(record, 32)?)?,
            body: 0,
            scale: 1.,
            kind: "static_prop".into(),
            solid: record[30] != 0,
            solid_mode: Some(record[30]),
            entity: None,
            look: String::new(),
        });
    }
    Ok(StaticPropTable {
        instances: props,
        lighting_origins,
        shadowless,
    })
}
mod bodygroups;
mod chunks;
mod collision;
pub use bodygroups::{
    body_value, body_variants, entity_body, set_body_value, set_bodygroup, RUNTIME_BODYGROUPS,
};
pub use chunks::{
    brush_break_sound, brush_chunk_set, brush_material, has_prop_data, shoot_model, shooter_models,
    used_chunk_models,
};
use collision::static_collision;
pub mod ai_activities;
mod entity_rigs;
mod geometry;
mod hull;
mod pickups;
mod prefetch;
pub use pickups::{
    canister_model, charger_model, crate_model, physical_pickup, supply_model,
    BROKEN_CANISTER_MODEL, CANISTER_MODEL, SKYBOX_CANISTER_MODEL,
};
mod prop_data;
mod root_motion;
mod runtime_skins;
pub use runtime_skins::runtime_skins;
mod static_props;
pub use ai_activities::{
    class_ai_activities, HUMANOID_AI_ACTIVITIES, NPC_BASE_AI_ACTIVITIES, ZOMBIE_AI_ACTIVITIES,
};
pub use geometry::{read_model_levels, read_model_variant, root_lod_index, ModelLevels};
pub use prop_data::{brush_prop_data, resolve_prop_data, FUNC_BREAKABLE_DAMAGE};
pub(crate) use root_motion::clip_root_motion;
#[cfg(test)]
use root_motion::{animation_motion, model_motion, MotionBudget};
pub use root_motion::{read_root_motion, MotionSequence};
use static_props::{append_static_prop_surfaces, PropBatchKey};
pub use static_props::{lit_color, read_illumination};

pub fn read_model(vfs: &Vfs, path: &str, skin: usize) -> Result<Vec<Surface>> {
    read_model_variant(vfs, path, skin, 0, 0)
}
/// The model's meshes for a skin and a body value at the full-detail root LOD.
pub fn read_model_body(vfs: &Vfs, path: &str, skin: usize, body: i32) -> Result<Vec<Surface>> {
    read_model_variant(vfs, path, skin, body, 0)
}
/// The model's meshes for a skin with body 0 at a root LOD (`r_rootlod`).
pub fn read_model_lod(vfs: &Vfs, path: &str, skin: usize, root_lod: usize) -> Result<Vec<Surface>> {
    read_model_variant(vfs, path, skin, 0, root_lod)
}
pub fn rotation(angles: Vec3) -> Mat3 {
    Mat3::from_rotation_z(angles.y.to_radians())
        * Mat3::from_rotation_y(angles.x.to_radians())
        * Mat3::from_rotation_x(angles.z.to_radians())
}
#[derive(Default, Debug, Serialize)]
pub struct ModelReport {
    pub instances_loaded: usize,
    pub unique_models: usize,
    pub errors: Vec<String>,
    pub rigs_loaded: usize,
    pub clips_loaded: usize,
    pub animation_warnings: Vec<String>,
    pub collision_models_loaded: usize,
    pub collision_pieces_loaded: usize,
    pub collision_models_missing: usize,
    pub collision_warnings: Vec<String>,
    /// prop_physics models with authored .phy solid parameters.
    pub physics_solids_loaded: usize,
    pub surface_materials_loaded: usize,
}
pub fn append_models(world: &mut World, vfs: &Vfs) -> ModelReport {
    append_models_lod(world, vfs, 0)
}

/// The model instances of the map's point entities: their own model, a weapon script's, an
/// item's or the class's default.
fn append_entity_models(world: &mut World, vfs: &Vfs) {
    let mut has_dynamic_phy = BTreeMap::new();
    for (entity_id, entity) in world.entities.iter().enumerate() {
        if !entity.class().starts_with("npc_")
            && !entity.class().starts_with("weapon_")
            && !entity.class().starts_with("item_")
            && !matches!(
                entity.class(),
                "cycler_actor"
                    | "env_headcrabcanister"
                    | "prop_physics"
                    | "prop_physics_multiplayer"
                    | "prop_physics_override"
                    | "prop_dynamic"
                    | "prop_dynamic_override"
                    | "prop_door_rotating"
                    | "prop_ragdoll"
                    | "raggib"
            )
        {
            continue;
        }
        let default_model = crate::npc_models::map_default_model(entity.class());
        let script_model = if entity.class().starts_with("weapon_") {
            vfs.read(&format!("scripts/{}.txt", entity.class()))
                .ok()
                .flatten()
                .and_then(|data| {
                    crate::keyvalues::value(&String::from_utf8_lossy(&data), "playermodel")
                        .ok()
                        .flatten()
                })
        } else {
            None
        };
        if let Some(model) = entity
            .get("model")
            .filter(|m| chunks::has_mdl_ext(m))
            .or(script_model.as_deref())
            .or_else(|| supply_model(entity.class()))
            .or_else(|| charger_model(entity.class()))
            .or_else(|| crate_model(entity))
            .or_else(|| canister_model(entity.class()))
            .or(default_model)
        {
            let model_path = model.replace('\\', "/");
            let background = world.background_entities.contains(&entity_id);
            let solid = entity.get("solid");
            // VPhysics dynamic props need model collision data for their static body.
            let missing_phy = !background
                && matches!(entity.class(), "prop_dynamic" | "prop_dynamic_override")
                && solid == Some("6")
                && !*has_dynamic_phy
                    .entry(model_path.to_ascii_lowercase())
                    .or_insert_with(|| {
                        let stem = chunks::strip_mdl_ext(&model_path);
                        !matches!(vfs.read_prefix(&format!("{stem}.phy"), 1), Ok(None))
                    });
            world.model_instances.push(ModelInstance {
                background,
                model: model_path,
                origin: entity.origin(),
                angles: parse_vec3(entity.get("angles").unwrap_or("0 0 0")).unwrap_or(Vec3::ZERO),
                skin: entity.get("skin").and_then(|s| s.parse().ok()).unwrap_or(0),
                body: entity_body(vfs, entity, entity_id, model),
                scale: entity
                    .get("modelscale")
                    .and_then(|s| s.parse::<f32>().ok())
                    .filter(|s| s.is_finite() && *s > 0.)
                    .unwrap_or(1.),
                kind: entity.class().into(),
                // A prop_ragdoll collides through its ragdoll solids, not a model collider.
                solid: (!(entity.class().starts_with("item_") || entity.class().starts_with("weapon_"))
                    || physical_pickup(entity.class())
                    || charger_model(entity.class()).is_some()
                    || crate_model(entity).is_some())
                    // Dormant canisters are SOLID_NONE until launched (SDK Spawn).
                    && entity.class() != "env_headcrabcanister"
                    && entity.class() != "prop_ragdoll"
                    // CRagGib::Spawn: FSOLID_NOT_SOLID, then a client ragdoll.
                    && entity.class() != "raggib"
                    && solid != Some("0")
                    && !missing_phy,
                solid_mode: None,
                entity: Some(entity_id),
                look: entity
                    .get(modkit_core::look::KEY)
                    .and_then(|changes| modkit_core::look::of(&format!("?{changes}")))
                    .map(|look| look.name(""))
                    .unwrap_or_default(),
            });
        }
    }
}

fn load_surface_materials(world: &mut World, vfs: &Vfs, warnings: &mut Vec<String>) {
    match crate::surfaceprops::read(vfs) {
        Ok(table) => world.surface_materials = table,
        Err(error) => warnings.push(format!("surfaceproperties: {error:#}")),
    }
}

fn has_model_physics(kind: &str) -> bool {
    kind.starts_with("prop_physics")
        || physical_pickup(kind)
        || charger_model(kind).is_some()
        || matches!(kind, "item_ammo_crate" | "item_item_crate")
}

fn record_npc_mass(
    entities: &[modkit_core::Entity],
    model_mass: &mut std::collections::BTreeMap<String, f32>,
    instance: &ModelInstance,
    mass: Option<f32>,
) {
    let Some(mass) = mass else {
        return;
    };
    let is_npc = instance
        .entity
        .and_then(|id| entities.get(id))
        .is_some_and(|e| e.class().starts_with("npc_"));
    if is_npc && !model_mass.contains_key(&instance.asset_key()) {
        model_mass.insert(instance.asset_key(), mass);
    }
}

/// Static-prop render collision: unsupported solid modes warn once; a proved
/// identity-root transform (mode 6) loads its .phy convex pieces.
fn append_static_collision(
    collision: &mut BTreeMap<String, Vec<modkit_core::ConvexPiece>>,
    surfaceprops: &mut BTreeMap<String, String>,
    vfs: &Vfs,
    instance: &ModelInstance,
    report: &mut ModelReport,
    collision_modes_reported: &mut BTreeSet<(String, Option<u8>)>,
    collision_attempted: &mut BTreeSet<String>,
) {
    if !instance.solid || instance.kind != "static_prop" || instance.background {
        return;
    }
    if instance.solid_mode != Some(6) {
        if collision_modes_reported.insert((instance.asset_key(), instance.solid_mode)) {
            report.collision_warnings.push(format!(
                "{}: static-prop solid mode {:?} is unsupported; using render collision fallback",
                instance.model, instance.solid_mode
            ));
        }
        return;
    }
    if !collision_attempted.insert(instance.asset_key()) {
        return;
    }
    if let Some((pieces, prop)) = static_collision(vfs, &instance.model, report) {
        collision.insert(instance.asset_key(), pieces);
        surfaceprops.insert(instance.asset_key(), prop);
    }
}

/// VPhysics props (CPhysicsProp::CreateVPhysics): authored solid parameters and
/// the authored convex pieces as stored (PhysModelCreate: entity space, any root).
fn append_instance_physics(
    physics: &mut BTreeMap<String, modkit_core::PhysicsSolid>,
    collision: &mut BTreeMap<String, Vec<modkit_core::ConvexPiece>>,
    vfs: &Vfs,
    instance: &ModelInstance,
    report: &mut ModelReport,
    physics_attempted: &mut BTreeSet<String>,
    physics_report: &mut (usize, Vec<String>),
) {
    if !has_model_physics(&instance.kind)
        || physics.contains_key(&instance.asset_key())
        || !physics_attempted.insert(instance.asset_key())
    {
        return;
    }
    match read_physics(vfs, &instance.model) {
        Ok(Some((solid, pieces))) => {
            physics_report.0 += 1;
            physics.insert(instance.asset_key(), solid);
            match pieces {
                Ok(pieces) => {
                    report.collision_models_loaded += 1;
                    report.collision_pieces_loaded += pieces.len();
                    collision.insert(instance.asset_key(), pieces);
                }
                Err(error) => physics_report.1.push(format!(
                    "{}: {error:#}; dynamic prop uses its render hull",
                    instance.model
                )),
            }
        }
        Ok(None) if physical_pickup(&instance.kind) => (),
        Ok(None) => report.collision_models_missing += 1,
        Err(error) => physics_report
            .1
            .push(format!("{}: {error:#}", instance.model)),
    }
}

/// Reads every model the world places, removed static props aside.
fn read_placed(
    world: &World,
    vfs: &Vfs,
    root_lod: usize,
    report: &mut ModelReport,
) -> BTreeMap<prefetch::ModelKey, ModelLevels> {
    let mut seen = BTreeSet::new();
    let keys: Vec<prefetch::ModelKey> = (world.model_instances.iter().enumerate())
        .filter(|(index, _)| !world.removed_static_props.contains(index))
        .map(|(_, i)| (i.model.to_lowercase(), i.skin, i.body))
        .filter(|key| seen.insert(key.clone()))
        .collect();
    let mut cache = BTreeMap::new();
    for (key, read) in keys.iter().zip(prefetch::read_all(vfs, &keys, root_lod)) {
        match read {
            Ok(levels) => drop(cache.insert(key.clone(), levels)),
            Err(error) => report
                .errors
                .push(format!("{} skin {}: {error}", key.0, key.1)),
        }
    }
    report.unique_models = cache.len();
    cache
}

pub fn append_models_lod(world: &mut World, vfs: &Vfs, root_lod: usize) -> ModelReport {
    let mut physics_report = (0usize, Vec::new());
    let prop_data = vfs
        .read("scripts/propdata.txt")
        .ok()
        .flatten()
        .and_then(|data| crate::keyvalues::parse(&String::from_utf8_lossy(&data)).ok())
        .unwrap_or_default();
    prop_data::record_tables(world, &prop_data);
    load_surface_materials(world, vfs, &mut physics_report.1);
    // VBSP gives each world collision triangle its brush side's $surfaceprop
    // (ivp.cpp ConvertWorldBrushesToPhysCollide); resolve each side material once.
    let side_materials: std::collections::BTreeSet<String> = world
        .brush_side_materials
        .iter()
        .flatten()
        .filter(|m| !m.is_empty())
        .cloned()
        .collect();
    for material in side_materials {
        if let Ok(Some(prop)) = vfs.material_value(&material, "$surfaceprop") {
            world
                .material_surfaceprops
                .insert(material, prop.trim().to_lowercase());
        }
    }
    append_entity_models(world, vfs);
    let mut report = ModelReport::default();
    let cache = read_placed(world, vfs, root_lod, &mut report);
    let mut collision_attempted = BTreeSet::new();
    let mut breaks_read = BTreeSet::new();
    let mut physics_attempted = BTreeSet::new();
    let mut ragdolls_read = BTreeSet::new();
    let mut collision_modes_reported = BTreeSet::new();
    // Placed instances only: one whose model failed to read is skipped below.
    let mut rigs = entity_rigs::load(world, vfs, |i| {
        cache.contains_key(&(i.model.to_lowercase(), i.skin, i.body))
    });
    let mut batches: BTreeMap<PropBatchKey, Surface> = Surface::batch(world.surfaces.drain(..))
        .into_iter()
        .map(|((material, lightmap, background), surface)| {
            ((material, lightmap, background, None), surface)
        })
        .collect();
    let gone = world.removed_static_props.clone();
    let instances = world.model_instances.iter().enumerate();
    for (index, instance) in instances.filter(|(index, _)| !gone.contains(index)) {
        let key = (instance.model.to_lowercase(), instance.skin, instance.body);
        let Some(model) = cache.get(&key) else {
            continue;
        };
        model.store(instance, (&mut world.model_assets, &mut world.model_lods));
        append_static_collision(
            &mut world.model_collision,
            &mut world.model_surfaceprops,
            vfs,
            instance,
            &mut report,
            &mut collision_modes_reported,
            &mut collision_attempted,
        );
        record_npc_mass(&world.entities, &mut world.model_mass, instance, model.mass);
        // Breakable props: prop_data from the MDL keyvalues, plus .phy break blocks.
        chunks::record_prop_breaks(
            (
                &mut world.model_prop_health,
                &mut world.model_prop_data,
                &mut world.model_breaks,
                &mut breaks_read,
            ),
            vfs,
            &prop_data,
            instance,
            model.keyvalues.as_deref(),
        );
        append_instance_physics(
            &mut world.model_physics,
            &mut world.model_collision,
            vfs,
            instance,
            &mut report,
            &mut physics_attempted,
            &mut physics_report,
        );
        report.instances_loaded += 1;
        if let Some((model, loaded)) = rigs.remove(&index) {
            match loaded {
                Ok(rig) => {
                    report.rigs_loaded += 1;
                    report.clips_loaded += rig.clips.len();
                    report
                        .animation_warnings
                        .extend(rig.warnings.iter().cloned());
                    world.rigs.insert(instance.asset_key(), rig);
                }
                Err(e) => report.animation_warnings.push(format!("{model}: {e:#}")),
            }
        }
        // NPC deaths become ragdolls (C_BaseAnimating::BecomeRagdollOnClient); map
        // prop_ragdolls are ragdolls from the start (CRagdollProp::Spawn). Another instance
        // of the model (a prop_physics mattress) may have loaded the rig first.
        if (instance.kind.starts_with("npc_")
            || instance.kind == "prop_ragdoll"
            || instance.kind == "raggib")
            && !ragdolls_read.contains(&instance.asset_key())
        {
            ragdolls_read.insert(instance.asset_key());
            if let Some(rig) = world.rigs.get(&instance.asset_key()) {
                match read_ragdoll(vfs, &instance.model, rig) {
                    Ok(Some(ragdoll)) => {
                        world
                            .model_ragdolls
                            .insert(instance.asset_key(), std::sync::Arc::new(ragdoll));
                    }
                    Ok(None) => {}
                    Err(e) => report
                        .animation_warnings
                        .push(format!("{} ragdoll: {e:#}", instance.model)),
                }
            }
        }
        let illumination = *world
            .illumination
            .entry(instance.asset_key())
            .or_insert(model.illumination);
        if instance.entity.is_some() {
            continue;
        }
        let geometry = static_props::StaticPropGeometry {
            illumination,
            checksum: model.checksum,
            vfs,
            root: &model.root,
        };
        append_static_prop_surfaces(world, index, instance, geometry, &mut batches);
    }
    world.surface_cubemap_probes.clear();
    world.surfaces = Vec::with_capacity(batches.len());
    for ((_, _, _, cubemap), surface) in batches {
        let surface_index = world.surfaces.len();
        if let Some(origin) = cubemap.and_then(|c| world.cubemap_origins.get(c).copied()) {
            world.surface_cubemap_probes.insert(surface_index, origin);
        }
        world.surfaces.push(surface);
    }
    if !world.removed_static_props.is_empty() {
        static_props::drop_removed(world);
    }
    append_runtime_body_variants(world, vfs, &mut report);
    report.physics_solids_loaded = physics_report.0;
    report.surface_materials_loaded = world.surface_materials.len();
    report.collision_warnings.extend(physics_report.1);
    report
}
/// Preloads every listed gib model's .phy (skin-0 key) so breaking a prop reads nothing.
/// Gibs the PHY adapter cannot read (e.g. the cardboard_box00*_gib01 non-identity roots)
/// are left out without a load warning: they are only needed when a prop breaks, where
/// the spawn falls back to the render hull. Returns the models left out.
pub fn append_break_physics(world: &mut World, vfs: &Vfs) -> Vec<String> {
    crate::npc_models::add_class_gibs(world);
    let mut skipped = Vec::new();
    let models: std::collections::BTreeSet<String> = world
        .model_breaks
        .values()
        .flatten()
        .map(|gib| gib.model.clone())
        .chain(used_chunk_models(world))
        .chain(shooter_models(world).into_iter().map(|(model, _)| model))
        .collect();
    for model in models {
        if world.model_physics.contains_key(&format!("{model}#0")) {
            continue;
        }
        if append_model_physics(world, vfs, &model).is_err() {
            skipped.push(model);
        }
    }
    skipped
}
/// Adds a non-map model's .phy solid (and supported pieces) to the world under its
/// skin-0 asset key, e.g. a thrown frag's w_grenade.phy. Returns the reason on failure.
/// Rigs of models that have no map instance (NPC weapon world models: their sequences'
/// events drive NPC firing, DESIGN 14w), with every activity's sequence, keyed like
/// instances (`model#0`). Returns the models that failed to load.
pub fn append_rigs(world: &mut World, vfs: &Vfs, models: &[String]) -> Vec<String> {
    let mut failed = Vec::new();
    for model in models {
        let key = format!("{}#0", model.to_lowercase());
        if world.rigs.contains_key(&key) {
            continue;
        }
        let loaded = crate::animation::load(vfs, model, &Default::default()).and_then(|first| {
            let wanted = first.activities.iter().map(|a| a.to_lowercase()).collect();
            crate::animation::load(vfs, model, &wanted)
        });
        match loaded {
            Ok(rig) => {
                world.rigs.insert(key, rig);
            }
            Err(e) => failed.push(format!("{model}: {e:#}")),
        }
    }
    failed
}
pub fn append_model_physics(world: &mut World, vfs: &Vfs, model: &str) -> Result<()> {
    let key = format!("{}#0", model.to_lowercase());
    let (solid, pieces) = read_physics(vfs, model)?.context("model has no .phy")?;
    world.model_physics.insert(key.clone(), solid);
    world.model_collision.insert(key, pieces?);
    Ok(())
}
/// studiohdr_t keyvalueindex/keyvaluesize (offsets 312/316 in MDL 44-49): the model's
/// $keyvalues text (prop_data, physgun_interactions, ...).
/// Activities the metrocop AI sets (class schedules, policing, flinches, melee) and
/// their stunstick/pistol/SMG1 acttable translations.
/// (DESIGN 14w adds the pistol, SMG1 and stunstick acttable results.)
pub const METROPOLICE_AI_ACTIVITIES: &[&str] = &[
    "ACT_PUSH_PLAYER",
    "ACT_MELEE_ATTACK1",
    "ACT_MELEE_ATTACK_SWING",
    "ACT_ACTIVATE_BATON",
    "ACT_DEACTIVATE_BATON",
    "ACT_POLICE_HARASS1",
    "ACT_POLICE_HARASS2",
    "ACT_IDLE_ANGRY",
    "ACT_IDLE_ANGRY_MELEE",
    "ACT_IDLE_ANGRY_PISTOL",
    "ACT_IDLE_ANGRY_SMG1",
    "ACT_WALK",
    "ACT_RUN",
    "ACT_WALK_PISTOL",
    "ACT_RUN_PISTOL",
    "ACT_WALK_RIFLE",
    "ACT_RUN_RIFLE",
    "ACT_WALK_ANGRY",
    "ACT_SMALL_FLINCH",
    "ACT_BIG_FLINCH",
    "ACT_FLINCH_PHYSICS",
    "ACT_COWER",
    "ACT_RANGE_ATTACK_PISTOL",
    "ACT_RANGE_ATTACK_SMG1",
    "ACT_GESTURE_RANGE_ATTACK_PISTOL",
    "ACT_GESTURE_RANGE_ATTACK_SMG1",
    "ACT_RELOAD_PISTOL",
    "ACT_RELOAD_SMG1",
    "ACT_DUCK_DODGE",
    "ACT_TO_COMBAT_SOUND",
    "ACT_COVER_PISTOL_LOW",
    "ACT_COVER_SMG1_LOW",
    "ACT_GESTURE_RELOAD_PISTOL",
    "ACT_GESTURE_RELOAD_SMG1",
    "ACT_IDLE_PISTOL",
    "ACT_IDLE_SMG1",
    "ACT_IDLE_SMG1_RELAXED",
    "ACT_IDLE_SMG1_STIMULATED",
    "ACT_RANGE_AIM_PISTOL_LOW",
    "ACT_RANGE_AIM_SMG1_LOW",
    "ACT_RANGE_ATTACK1",
    "ACT_RANGE_ATTACK_SMG1_LOW",
    "ACT_RELOAD",
    "ACT_RELOAD_PISTOL_LOW",
    "ACT_RELOAD_SMG1_LOW",
    "ACT_RUN_AIM_PISTOL",
    "ACT_RUN_AIM_RIFLE",
    "ACT_RUN_CROUCH_AIM_RIFLE",
    "ACT_RUN_CROUCH_RIFLE",
    "ACT_RUN_RIFLE_RELAXED",
    "ACT_RUN_RIFLE_STIMULATED",
    "ACT_WALK_AIM_PISTOL",
    "ACT_WALK_AIM_RIFLE",
    "ACT_WALK_CROUCH_AIM_RIFLE",
    "ACT_WALK_CROUCH_RIFLE",
    "ACT_WALK_RIFLE_RELAXED",
    "ACT_WALK_RIFLE_STIMULATED",
];
pub fn studio_keyvalues(mdl: &[u8]) -> Result<Option<String>> {
    if bytes(mdl, 0, 4)? != b"IDST" {
        bail!("model magic mismatch");
    }
    let (index, size) = (u32le(mdl, 312)? as usize, u32le(mdl, 316)? as usize);
    if index == 0 || size == 0 {
        return Ok(None);
    }
    let text = bytes(mdl, index, size)?;
    let end = text.iter().position(|b| *b == 0).unwrap_or(text.len());
    Ok(Some(String::from_utf8_lossy(&text[..end]).into_owned()))
}
/// CPropData::ParsePropFromKV health: the "base" entry of scripts/propdata.txt first
/// (recursively), then the block's own "health". None when the model has no prop_data.
pub fn prop_data_health(
    prop_data: &[crate::keyvalues::Entry],
    model_keyvalues: &str,
) -> Option<f32> {
    resolve_prop_data(prop_data, model_keyvalues).map(|data| data.health)
}
/// CPropData::ParsePropDataFile: the "BreakableModels" chunk sets in file order, model
/// names normalized like gib models.
pub fn breakable_chunks(prop_data: &[crate::keyvalues::Entry]) -> Vec<(String, Vec<String>)> {
    fn find(entries: &[crate::keyvalues::Entry]) -> Option<&crate::keyvalues::Entry> {
        entries.iter().find_map(|e| {
            if e.key.eq_ignore_ascii_case("BreakableModels") {
                Some(e)
            } else {
                find(e.children())
            }
        })
    }
    find(prop_data)
        .map(|section| {
            section
                .children()
                .iter()
                .map(|set| {
                    (
                        set.key.clone(),
                        set.children()
                            .iter()
                            .map(|model| crate::phy::fixup_model_name(&model.key))
                            .collect(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}
/// studiohdr_t::mass (offset 328 in MDL 44-49; owned police.mdl 90, combine_soldier
/// 100, wood_crate001a 30).
pub fn studio_mass(mdl: &[u8]) -> Result<f32> {
    if bytes(mdl, 0, 4)? != b"IDST" {
        bail!("model magic mismatch");
    }
    let mass = f32le(mdl, 328)?;
    if !mass.is_finite() || mass < 0. {
        bail!("invalid studio mass");
    }
    Ok(mass)
}
/// The first .phy solid's parameters, plus its convex pieces when the single-solid
/// identity-root reader supports the file (the error otherwise).
#[allow(clippy::type_complexity)]
pub fn read_physics(
    vfs: &Vfs,
    model: &str,
) -> Result<
    Option<(
        modkit_core::PhysicsSolid,
        Result<Vec<modkit_core::ConvexPiece>>,
    )>,
> {
    let stem = chunks::strip_mdl_ext(model);
    let Some(phy) = vfs.read(&format!("{stem}.phy"))? else {
        return Ok(None);
    };
    let entries = crate::phy::read_keyvalues(&phy)?;
    let mut solid = crate::phy::first_solid(&entries).context("PHY has no solid block")?;
    let pieces = (|| {
        let mdl = vfs.read(model)?.context("PHY companion MDL missing")?;
        let checksum = crate::phy::studio_checksum(&mdl)?;
        let read = crate::phy::read(&phy, checksum)?;
        solid.compact_inertia = Some((read.mass_center, read.rotation_inertia));
        solid.drag_fractions = Some(read.drag_fractions);
        Ok(read.pieces)
    })();
    Ok(Some((solid, pieces)))
}
/// The model's ragdoll (`phy::ragdoll_model`) against its loaded rig's bones.
pub fn read_ragdoll(
    vfs: &Vfs,
    model: &str,
    rig: &modkit_core::animation::Rig,
) -> Result<Option<modkit_core::RagdollModel>> {
    let stem = chunks::strip_mdl_ext(model);
    let Some(phy) = vfs.read(&format!("{stem}.phy"))? else {
        return Ok(None);
    };
    let mdl = vfs.read(model)?.context("PHY companion MDL missing")?;
    // studiohdr_t checksum (the PHY header repeats it); ragdolls have many root bones.
    let checksum = crate::u32le(&mdl, 8)?;
    let bones: Vec<_> = rig
        .bones
        .iter()
        .map(|b| (b.name.clone(), b.inverse_bind.inverse()))
        .collect();
    crate::phy::ragdoll_model(&phy, checksum, &bones)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_props_without_physics_data_keep_the_model_without_vphysics_collision() {
        let root = std::env::temp_dir().join(format!("hl2rs-model-phy-{}", std::process::id()));
        let models = root.join("hl2/models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("has.phy"), [1]).unwrap();
        let vfs = Vfs::mount(&root).unwrap();
        let prop = |kind: &str, model: &str, solid: &str| modkit_core::Entity {
            properties: vec![
                ("classname".into(), kind.into()),
                ("model".into(), format!("models/{model}.mdl")),
                ("solid".into(), solid.into()),
            ],
        };
        let mut world = World {
            entities: vec![
                prop("prop_dynamic", "missing", "6"),
                prop("prop_dynamic_override", "has", "6"),
                prop("prop_dynamic", "missing", "2"),
                prop("prop_physics", "missing", "6"),
            ],
            ..Default::default()
        };
        append_entity_models(&mut world, &vfs);
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(
            world
                .model_instances
                .iter()
                .map(|i| i.solid)
                .collect::<Vec<_>>(),
            [false, true, true, true]
        );
    }

    #[test]
    #[ignore = "reads the installed game (HL2_ROOT)"]
    fn weapon_solids_match_their_idle_pose_not_the_bind_mesh() {
        // Dropped NPC weapons: rotated root bones; the solid is used as stored.
        let game = crate::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let bounds = |points: &mut dyn Iterator<Item = Vec3>| {
            points.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
        };
        for model in [
            "models/weapons/w_stunbaton.mdl",
            "models/weapons/w_pistol.mdl",
            "models/weapons/w_irifle.mdl",
        ] {
            let (_, pieces) = read_physics(&vfs, model).unwrap().unwrap();
            let pieces = pieces.unwrap();
            let solid = bounds(&mut pieces.iter().flat_map(|p| p.vertices.iter().copied()));
            let rig = crate::animation::load(&vfs, model, &["idle".into(), "idle1".into()].into())
                .unwrap();
            let clip = rig.clips.keys().next().unwrap().clone();
            let skin = rig.matrices(&clip, 0.);
            let surfaces = read_model(&vfs, model, 0).unwrap();
            let vertices = || surfaces.iter().flat_map(|s| s.vertices.iter());
            let idle = bounds(&mut vertices().map(|v| {
                let bone = v.skin.as_ref().map_or(0, |w| usize::from(w.bones[0]));
                skin[bone].transform_point3(v.position)
            }));
            let bind = bounds(&mut vertices().map(|v| v.position));
            let error = |(lo, hi): (Vec3, Vec3)| {
                (lo - solid.0)
                    .abs()
                    .max_element()
                    .max((hi - solid.1).abs().max_element())
            };
            assert!(error(idle) < 1., "{model}: idle {idle:?} solid {solid:?}");
            assert!(error(bind) > 5., "{model}: bind {bind:?} solid {solid:?}");
        }
    }
    fn movement_model() -> Vec<u8> {
        let mut data = vec![0; 1024];
        data[..4].copy_from_slice(b"IDST");
        data[4..8].copy_from_slice(&48i32.to_le_bytes());
        data[76..80].copy_from_slice(&1024i32.to_le_bytes());
        for (at, value) in [(180, 2i32), (184, 344), (188, 1), (192, 544)] {
            data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (at, fps, frames) in [(344, 20f32, 21i32), (444, 10., 11)] {
            data[at + 8..at + 12].copy_from_slice(&fps.to_le_bytes());
            data[at + 16..at + 20].copy_from_slice(&frames.to_le_bytes());
        }
        data[364..368].copy_from_slice(&2i32.to_le_bytes());
        data[368..372].copy_from_slice(&456i32.to_le_bytes());
        for (at, value) in [
            (548, 356i32),
            (552, 372),
            (556, 1),
            (560, -1),
            (564, 7),
            (600, 2),
            (604, 212),
            (612, 2),
            (616, 1),
        ] {
            data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        data[758..760].copy_from_slice(&1i16.to_le_bytes());
        data[900..909].copy_from_slice(b"move_all\0");
        data[916..925].copy_from_slice(b"ACT_WALK\0");
        for (at, end, v0, v1, yaw, direction, position) in [
            (
                800,
                10i32,
                4f32,
                8f32,
                90f32,
                [1f32, 0., 0.],
                [6f32, 0., 0.],
            ),
            (844, 20, 8., 12., 180., [0., 1., 0.], [6., 10., 0.]),
        ] {
            data[at..at + 4].copy_from_slice(&end.to_le_bytes());
            data[at + 4..at + 8].copy_from_slice(&0xc0u32.to_le_bytes());
            for (i, value) in [v0, v1, yaw]
                .into_iter()
                .chain(direction)
                .chain(position)
                .enumerate()
            {
                data[at + 8 + i * 4..at + 12 + i * 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        data
    }
    #[test]
    fn mdl_movement_preserves_activity_blends_and_animation_relative_records() {
        let mut result = BTreeMap::new();
        let includes = model_motion(
            &movement_model(),
            "synthetic.mdl",
            &BTreeSet::from(["move_all".into()]),
            &mut result,
            &mut MotionBudget::default(),
        )
        .unwrap();
        assert!(includes.is_empty());
        let sequence = &result["move_all"];
        assert_eq!(sequence.source_model, "synthetic.mdl");
        assert_eq!(sequence.activity_name, "ACT_WALK");
        assert_eq!(sequence.activity, -1);
        assert_eq!(sequence.activity_weight, 7);
        assert_eq!(sequence.flags, 1);
        assert_eq!(sequence.blend_dimensions, [2, 1]);
        assert_eq!(sequence.animation_indices, [0, 1]);
        assert_eq!(sequence.central_blend, 1);
        let track = &sequence.blends[0];
        assert_eq!(track.records.len(), 2);
        assert_eq!(track.records[1].end_frame, 20);
        assert_eq!(track.records[1].motion_flags, 0xc0);
        assert_eq!((track.records[1].v0, track.records[1].v1), (8., 12.));
        assert_eq!(track.records[1].end_yaw_degrees, 180.);
        assert_eq!(track.records[1].direction, Vec3::Y);
        assert_eq!(track.records[1].cumulative_position, Vec3::new(6., 10., 0.));
        assert_eq!(
            track.position(0.75).unwrap().position,
            Vec3::new(6., 4.5, 0.)
        );
        assert_eq!(
            sequence.blends[1].position(0.),
            Err(modkit_core::animation::RootMotionError::NoMovement)
        );
    }
    #[test]
    fn mdl_movement_rejects_truncation_relative_ranges_and_invalid_blends() {
        let data = movement_model();
        for end in 0..888 {
            assert!(
                animation_motion(&data[..end], 344, &mut MotionBudget::default()).is_err(),
                "accepted truncated movement at{end}"
            );
        }
        let parse = |data: &[u8]| {
            model_motion(
                data,
                "synthetic.mdl",
                &BTreeSet::from(["move_all".into()]),
                &mut BTreeMap::new(),
                &mut MotionBudget::default(),
            )
        };
        for (field, value) in [
            (4, 49i32),
            (368, i32::MAX),
            (758, -1),
            (612, 3),
            (844, 10),
            (844, 21),
        ] {
            let mut bad = data.clone();
            if field == 758 {
                bad[field..field + 2].copy_from_slice(&(value as i16).to_le_bytes());
            } else {
                bad[field..field + 4].copy_from_slice(&value.to_le_bytes());
            }
            assert!(parse(&bad).is_err(), "accepted bad movement field{field}");
        }
        let mut bad = data.clone();
        bad[852..856].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(parse(&bad).is_err());
    }
    #[test]
    #[ignore = "requires an installed owned HL2 copy; central blend metadata, not weighted NPC motion"]
    fn owned_walk_run_root_motion_comes_from_male_shared_records() {
        let game = crate::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let sequences = read_root_motion(
            &vfs,
            "models/barney.mdl",
            &BTreeSet::from(["walk_all".into(), "run_all".into()]),
        )
        .unwrap();
        for (name, activity, distance, duration) in [
            ("walk_all", "ACT_WALK", 80.00001f32, 1f32),
            ("run_all", "ACT_RUN", 125.87412, 0.6),
        ] {
            let sequence = &sequences[name];
            assert_eq!(sequence.source_model, "models/humans/male_shared.mdl");
            assert_eq!(sequence.activity_name, activity);
            assert_eq!(sequence.blend_dimensions, [9, 1]);
            assert_eq!(sequence.blends.len(), 9);
            assert_eq!(sequence.central_blend, 4);
            let track = &sequence.blends[4];
            let movement = track.movement(0., 1.).unwrap();
            assert!((movement.position - Vec3::X * distance).length() < 0.001);
            assert_eq!(movement.yaw_degrees, 0.);
            assert!((track.duration().unwrap() - duration).abs() < 1e-6);
            println!(
                "{name}: distance={} duration={} authored_blends={}",
                movement.position.x,
                track.duration().unwrap(),
                sequence.blends.len()
            );
        }
    }
    #[test]
    #[ignore = "requires an installed owned HL2 copy; reads prop_physics .phy solids"]
    fn owned_prop_physics_masses_and_surface_materials_are_plausible() {
        let game = crate::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let table = crate::surfaceprops::read(&vfs).unwrap();
        for name in ["default", "metal", "wood_crate", "concrete", "grenade"] {
            let m = table.get(name).unwrap_or_else(|| panic!("{name}"));
            println!(
                "{name}: friction {} elasticity {} density {} hard {:?} soft {:?}",
                m.friction, m.elasticity, m.density, m.impact_hard, m.impact_soft
            );
            assert!(m.friction > 0. && m.density > 0.);
        }
        let mut checked = 0;
        for map in ["d1_trainstation_02", "d1_trainstation_05", "d1_canals_01"] {
            let data = std::fs::read(game.join(format!("hl2/maps/{map}.bsp"))).unwrap();
            let bsp = crate::bsp::Bsp::parse(&data).unwrap();
            let entities = crate::keyvalues::entities(bsp.lump(0)).unwrap();
            let props: Vec<_> = entities
                .into_iter()
                .filter(|e| e.class().starts_with("prop_physics"))
                .collect();
            let mut world = World {
                entities: props,
                ..Default::default()
            };
            append_models(&mut world, &vfs);
            for (key, solid) in &world.model_physics {
                println!(
                    "{map} {key}: mass {} surfaceprop {} damping {} rotdamping {} inertia {} pieces {}",
                    solid.mass,
                    solid.surfaceprop,
                    solid.damping,
                    solid.rotdamping,
                    solid.inertia,
                    world.model_collision.get(key).map_or(0, Vec::len)
                );
                assert!(solid.mass > 0. && solid.mass < 5000., "{key}");
                assert!(table.contains_key(&solid.surfaceprop), "{key}");
                checked += 1;
            }
        }
        assert!(checked >= 3, "{checked}");
    }
    #[test]
    #[ignore = "requires an installed owned HL2 copy; reads installed Gman mesh only"]
    fn owned_cycler_actor_uses_installed_model_mesh() {
        let game = crate::install::discover().unwrap();
        let data = std::fs::read(game.join("hl2/maps/d1_trainstation_01.bsp")).unwrap();
        let bsp = crate::bsp::Bsp::parse(&data).unwrap();
        let entities = crate::keyvalues::entities(bsp.lump(0)).unwrap();
        let actor = entities
            .into_iter()
            .find(|e| e.get("targetname") == Some("gman"))
            .unwrap();
        assert_eq!(actor.class(), "cycler_actor");
        let origin = actor.origin();
        let mut world = World {
            entities: vec![actor],
            ..Default::default()
        };
        let vfs = Vfs::mount(&game).unwrap();
        let report = append_models(&mut world, &vfs);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.unique_models, 1);
        assert_eq!(world.model_instances.len(), 1);
        let instance = &world.model_instances[0];
        assert_eq!(instance.entity, Some(0));
        assert_eq!(instance.model, "models/gman_high.mdl");
        assert_eq!(instance.origin, origin);
        assert_eq!(instance.kind, "cycler_actor");
        let surfaces = &world.model_assets[&instance.asset_key()];
        assert!(surfaces.iter().map(|s| s.vertices.len()).sum::<usize>() > 0);
    }
    #[test]
    fn source_yaw_rotates_x_toward_y() {
        assert!((rotation(Vec3::new(0., 90., 0.)) * Vec3::X - Vec3::Y).length() < 0.0001);
    }
    #[test]
    #[ignore]
    fn owned_barney_lod_details() {
        let game = crate::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let lod0 = read_model_lod(&vfs, "models/barney.mdl", 0, 0).unwrap();
        let lod1 = read_model_lod(&vfs, "models/barney.mdl", 0, 1).unwrap();
        let lod2 = read_model_lod(&vfs, "models/barney.mdl", 0, 2).unwrap();
        let indices0: usize = lod0.iter().map(|s| s.indices.len()).sum();
        let indices1: usize = lod1.iter().map(|s| s.indices.len()).sum();
        let indices2: usize = lod2.iter().map(|s| s.indices.len()).sum();
        println!("Barney indices: lod0={indices0}, lod1={indices1}, lod2={indices2}");
        assert!(indices0 > indices1);
        assert!(indices1 > indices2);
    }
    #[test]
    #[ignore]
    fn owned_barney_levels_match_each_root_lod_read_and_climb_in_switch_points() {
        let game = crate::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let levels = read_model_levels(&vfs, "models/barney.mdl", 0, 0, 0).unwrap();
        let count = |s: &[Surface]| s.iter().map(|s| s.indices.len()).sum::<usize>();
        assert_eq!(
            count(&levels.root),
            count(&read_model_lod(&vfs, "models/barney.mdl", 0, 0).unwrap())
        );
        assert!(!levels.lower.is_empty());
        for (i, level) in levels.lower.iter().enumerate() {
            // A face's root level stops at Low (`FACE_MAX_ROOT_LOD`), so a root read deeper than
            // that returns Low; the distance levels keep the coarser geometry.
            let root = (i + 1).min(2);
            let alone = read_model_lod(&vfs, "models/barney.mdl", 0, root).unwrap();
            if root == i + 1 {
                assert_eq!(count(&level.surfaces), count(&alone), "level {}", i + 1);
            } else {
                assert!(count(&level.surfaces) < count(&alone), "level {}", i + 1);
            }
            assert!(level.switch_point > 0.);
        }
        assert!(levels
            .lower
            .windows(2)
            .all(|w| w[0].switch_point < w[1].switch_point));
        println!(
            "Barney switch points: {:?}",
            levels
                .lower
                .iter()
                .map(|l| l.switch_point)
                .collect::<Vec<_>>()
        );
        // Model detail Low starts two levels down: two fewer coarser levels.
        let low = read_model_levels(&vfs, "models/barney.mdl", 0, 0, 2).unwrap();
        assert_eq!(low.lower.len() + 2, levels.lower.len());
    }
    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_faces_stop_at_the_low_root_level_and_other_models_go_coarser() {
        let game = crate::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let triangles = |path, lod| -> usize {
            let surfaces = read_model_lod(&vfs, path, 0, lod).unwrap();
            surfaces.iter().map(|s| s.indices.len()).sum()
        };
        let citizen = "models/humans/group01/male_08.mdl";
        assert_eq!(triangles(citizen, 3), triangles(citizen, 2));
        assert!(triangles(citizen, 2) < triangles(citizen, 1));
        let levels = read_model_levels(&vfs, citizen, 0, 0, 3).unwrap();
        assert!(
            !levels.lower.is_empty(),
            "a far face still draws coarser levels"
        );
    }
    #[test]
    fn root_lod_index_clamps_to_authored_lods_without_shadow_lod() {
        assert_eq!(root_lod_index(&[0.0, 20.0, 40.0], 1), 1);
        assert_eq!(root_lod_index(&[0.0, 20.0, 40.0], 5), 2);
        assert_eq!(root_lod_index(&[0.0, 20.0, -1.0], 5), 1);
        assert_eq!(root_lod_index(&[0.0], 2), 0);
        assert_eq!(root_lod_index(&[], 2), 0);
    }
    #[test]
    #[ignore = "requires an installed owned HL2 copy; normal Barney factory model only"]
    fn owned_barney_without_model_key_loads_native_default_and_eye() {
        let game = crate::install::discover().unwrap();
        let data = std::fs::read(game.join("hl2/maps/d1_trainstation_01.bsp")).unwrap();
        let bsp = crate::bsp::Bsp::parse(&data).unwrap();
        let actor = crate::keyvalues::entities(bsp.lump(0))
            .unwrap()
            .into_iter()
            .find(|e| e.get("targetname") == Some("barney"))
            .unwrap();
        assert_eq!(actor.class(), "npc_barney");
        assert_eq!(actor.get("model"), None);
        let mut world = World {
            entities: vec![actor],
            ..Default::default()
        };
        let vfs = Vfs::mount(&game).unwrap();
        let report = append_models(&mut world, &vfs);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(world.model_instances.len(), 1);
        assert_eq!(world.model_instances[0].model, "models/barney.mdl");
        assert_eq!(
            read_eye_position(&vfs, "models/barney.mdl").unwrap(),
            Vec3::new(0., 0., 70.)
        );
        assert!(world.rigs["models/barney.mdl#0"]
            .clips
            .contains_key("idle_subtle"));
    }
    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn owned_prison_static_prop_probe_origin() {
        let install = crate::install::discover().unwrap();
        let vfs = Vfs::mount_game(&install, "hl2").unwrap();
        let map = vfs.read("maps/d2_prison_03.bsp").unwrap().unwrap();
        let world = crate::bsp::Bsp::parse(&map)
            .unwrap()
            .world("d2_prison_03")
            .unwrap();
        for index in [0, 1] {
            let prop = &world.model_instances[index];
            let rotate = rotation(prop.angles);
            let illumination = read_illumination(&vfs, &prop.model).unwrap();
            let probe =
                static_props::prop_probe_origin(&world, index, rotate, illumination.position);
            let model_point = prop.origin + rotate * (illumination.position * prop.scale);
            if index == 1 {
                assert_ne!(model_point, probe);
                assert_eq!(probe, Vec3::new(-2896., 5448., 9.));
            } else {
                assert_eq!(probe, model_point);
            }
        }
    }

    #[test]
    fn truncated_static_dictionary_is_rejected() {
        assert!(parse_static(&[1, 0, 0, 0], 6).is_err());
    }
    #[test]
    fn static_v6_extracts_dictionary_origin_and_skin() {
        let mut d = vec![0u8; 4 + 128 + 4 + 4 + 64];
        d[0] = 1;
        d[4..4 + 15].copy_from_slice(b"models/test.mdl");
        d[136] = 1;
        d[140..144].copy_from_slice(&42f32.to_le_bytes());
        d[172] = 2;
        let props = parse_static(&d, 6).unwrap().instances;
        assert_eq!(props[0].model, "models/test.mdl");
        assert_eq!(props[0].origin.x, 42.);
        assert_eq!(props[0].skin, 2);
    }
    #[test]
    fn static_prop_flags_and_solid_modes_in_every_supported_version() {
        for (version, stride) in [(4, 56), (5, 60), (6, 64)] {
            let mut data = vec![0u8; 140 + 3 * stride];
            data[0] = 1;
            data[4..19].copy_from_slice(b"models/test.mdl");
            data[136] = 3;
            for (i, mode) in [0, 2, 6].into_iter().enumerate() {
                data[140 + i * stride + 30] = mode;
            }
            // An unflagged record can contain stale coordinates. A flagged zero is valid.
            data[140 + 44..140 + 48].copy_from_slice(&59f32.to_le_bytes());
            data[140 + stride + 31] = 2;
            data[140 + 2 * stride + 31] = 0x42;
            let z = 140 + 2 * stride + 52;
            data[z..z + 4].copy_from_slice(&(-17f32).to_le_bytes());
            let table = parse_static(&data, version).unwrap();
            assert_eq!(table.lighting_origins.len(), 2);
            assert_eq!(table.lighting_origins[&1], Vec3::ZERO);
            assert_eq!(table.lighting_origins[&2], Vec3::new(0., 0., -17.));
            let props = table.instances;
            assert_eq!(
                props.iter().map(|p| p.solid_mode).collect::<Vec<_>>(),
                vec![Some(0), Some(2), Some(6)]
            );
            assert_eq!(
                props.iter().map(|p| p.solid).collect::<Vec<_>>(),
                vec![false, true, true]
            );
        }
    }
}
#[cfg(test)]
mod owned_phy_inertia {
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_frag_phy_reads_its_ivp_inertia() {
        let root = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount(&root).unwrap();
        let (solid, pieces) = super::read_physics(&vfs, "models/weapons/w_grenade.mdl")
            .unwrap()
            .unwrap();
        // One 12-sided prism (24 rim vertices + 2 cap tips), radius 1.808.
        assert_eq!(pieces.unwrap()[0].vertices.len(), 26);
        let (center, inertia) = solid.compact_inertia.unwrap();
        assert!(center.length() < 0.1, "{center}");
        // Long (Source z) axis 0.000711 m^2/kg, cross axes 0.00428.
        assert!((inertia.z - 0.000711).abs() < 1e-5, "{inertia}");
        assert!((inertia.x - 0.004283).abs() < 1e-5 && (inertia.y - 0.004283).abs() < 1e-5);
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_crate_phy_lists_its_gibs() {
        let root = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount(&root).unwrap();
        let phy = vfs
            .read("models/props_junk/wood_crate001a.phy")
            .unwrap()
            .unwrap();
        let gibs = crate::phy::break_models(&crate::phy::read_keyvalues(&phy).unwrap());
        assert!(!gibs.is_empty());
        assert!(gibs
            .iter()
            .all(|g| g.model.starts_with("models/") && g.model.ends_with(".mdl")));
        for gib in &gibs {
            assert!(vfs.read(&gib.model).unwrap().is_some(), "{}", gib.model);
        }
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_pallet_phy_stores_its_drag_fractions() {
        let root = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount(&root).unwrap();
        let (solid, _) = super::read_physics(&vfs, "models/props_junk/wood_pallet001a.mdl")
            .unwrap()
            .unwrap();
        // VPHY header words (private drag-axes research): the slatted pallet's gaps
        // show in the middle fraction, unlike a convex silhouette (~1, 1, 1).
        let f = solid.drag_fractions.unwrap();
        let expected = glam::Vec3::new(0.941_666_6, 0.402_616_3, 0.993_643_4);
        assert!((f - expected).abs().max_element() < 1e-6, "{f}");
        assert_eq!(solid.mass, 20.);
    }
}
#[cfg(test)]
mod owned_prop_data {
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_prop_data_health_matches_native_ent_text() {
        let vfs = crate::vpk::Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        let prop_data = crate::keyvalues::parse(&String::from_utf8_lossy(
            &vfs.read("scripts/propdata.txt").unwrap().unwrap(),
        ))
        .unwrap();
        // Native ent_text (oracle, session 13): Cardboard.small 10, Wooden.Large 50.
        for (model, expected) in [
            ("models/props_junk/cardboard_box001a.mdl", Some(10.)),
            ("models/props_junk/wood_pallet001a.mdl", Some(50.)),
        ] {
            let mdl = vfs.read(model).unwrap().unwrap();
            let text = super::studio_keyvalues(&mdl).unwrap().unwrap();
            assert_eq!(
                super::prop_data_health(&prop_data, &text),
                expected,
                "{model}"
            );
        }
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_prop_data_modifiers_tables_and_chunk_sets() {
        let vfs = crate::vpk::Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        let prop_data = crate::keyvalues::parse(&String::from_utf8_lossy(
            &vfs.read("scripts/propdata.txt").unwrap().unwrap(),
        ))
        .unwrap();
        let data = |model: &str| {
            let mdl = vfs.read(model).unwrap().unwrap();
            let text = super::studio_keyvalues(&mdl).unwrap().unwrap();
            super::resolve_prop_data(&prop_data, &text).unwrap()
        };
        // Wooden.Large over Wooden.Base: health 50, bullets 0.75, club 2, explosive 1.5,
        // WoodChunks x 6 (used only without .phy gibs).
        let pallet = data("models/props_junk/wood_pallet001a.mdl");
        assert_eq!(
            (
                pallet.health,
                pallet.dmg_bullets,
                pallet.dmg_club,
                pallet.dmg_explosive
            ),
            (50., 0.75, 2., 1.5)
        );
        assert_eq!(pallet.breakable_model.as_deref(), Some("WoodChunks"));
        for (model, flags) in [
            (
                "models/props_c17/oildrum001_explosive.mdl",
                (true, true, true),
            ),
            ("models/props_junk/gascan001a.mdl", (true, false, false)),
            (
                "models/props_junk/wood_pallet001a.mdl",
                (false, false, false),
            ),
            ("models/props_c17/oildrum001.mdl", (false, false, false)),
        ] {
            // fire_interactions (flammable, explosive_resist, ignite halfhealth).
            let d = data(model);
            assert_eq!(
                (d.flammable, d.explosive_resist, d.ignite_halfhealth),
                flags,
                "{model}"
            );
        }
        // The gas can: a small blast with PropaneTank.Burst (onbreak explode_fire).
        let gas = data("models/props_junk/gascan001a.mdl");
        assert_eq!(
            (
                gas.explosive_damage,
                gas.explosive_radius,
                gas.break_explode
            ),
            (Some(25.), Some(80.), true)
        );
        assert!(!data("models/props_c17/oildrum001_explosive.mdl").break_explode);
        let propane = data("models/props_junk/propane_tank001a.mdl");
        assert_eq!(
            (
                propane.explosive_damage,
                propane.explosive_radius,
                propane.break_explode,
                propane.flammable
            ),
            (Some(1.), Some(50.), true, true)
        );
        // The sawblades: onlaunch spin_zaxis (FVPHYSICS_DMG_SLICE, carried level).
        // The harpoon holds level (preferred_carryangles "0 0 0").
        assert!(data("models/props_junk/sawblade001a.mdl").spin_z);
        assert!(data("models/props_junk/sawblade001a.mdl").world_stick);
        assert_eq!(
            data("models/props_junk/harpoon002a.mdl").carry_angles,
            Some([0., 0., 0.])
        );
        assert!(!gas.spin_z);
        assert_eq!((pallet.breakable_count, pallet.breakable_skin), (6, 0));
        assert_eq!(pallet.damage_table, None);
        // Cardboard.small: bullets 0.5, no chunk set.
        let box_ = data("models/props_junk/cardboard_box001a.mdl");
        assert_eq!((box_.health, box_.dmg_bullets), (10., 0.5));
        assert_eq!(box_.breakable_model, None);
        // glass.Small bottles use the glass impact table.
        let bottle = data("models/props_junk/garbage_glassbottle003a.mdl");
        assert_eq!(bottle.damage_table.as_deref(), Some("glass"));
        // The tic-tac-toe blocks override health 0 (unbreakable); furniture_couch01a
        // (Wooden.Huge, no .phy gibs, tr03) breaks into 10 WoodChunks.
        let block = data("models/props_c17/playgroundtick-tack-toe_block01a.mdl");
        assert_eq!((block.health, block.breakable_count), (0., 2));
        let couch = data("models/props_interiors/furniture_couch01a.mdl");
        assert_eq!((couch.health, couch.breakable_count), (130., 10));
        let chunks = super::breakable_chunks(&prop_data);
        let names: Vec<&str> = chunks.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            ["WoodChunks", "GlassChunks", "ConcreteChunks", "MetalChunks"]
        );
        assert_eq!(chunks[0].1[0], "models/gibs/wood_gib01e.mdl");
        assert_eq!(chunks[0].1.len(), 5);
    }
}

#[cfg(test)]
mod body_tests {
    use super::*;
    fn parts() -> Vec<BodyPart> {
        // models/zombie/poison.mdl's layout (studio, headcrab1..headcrab5).
        let mut parts = vec![BodyPart {
            name: "studio".into(),
            models: 1,
            base: 1,
        }];
        for i in 0..5 {
            parts.push(BodyPart {
                name: format!("headcrab{}", i + 1),
                models: 2,
                base: 1 << i,
            });
        }
        parts
    }
    #[test]
    fn bodygroups_set_and_select_submodels() {
        let p = parts();
        let body = set_bodygroup(&p, 0, 1, 1);
        assert_eq!(body, 1);
        let body = (2..5).fold(body, |b, g| set_bodygroup(&p, b, g, 1));
        assert_eq!(body, 15);
        assert_eq!(body_selection(&p, body), vec![0, 1, 1, 1, 1, 0]);
        assert_eq!(set_bodygroup(&p, body, 3, 0), 11);
        // Out-of-range groups and values leave the body alone.
        assert_eq!(set_bodygroup(&p, body, 9, 1), 15);
        assert_eq!(set_bodygroup(&p, body, 1, 2), 15);
    }
    #[test]
    fn poison_zombie_runtime_bodies_cover_the_nest_and_the_hand() {
        let p: Vec<_> = parts().iter().map(|p| (p.models, p.base)).collect();
        // Spawn: the head crab and all three nest crabs (15); the AI toggles 2..5.
        let bodies = body_variants(&p, 15, &[2, 3, 4, 5]);
        assert_eq!(bodies.len(), 16);
        assert!(bodies.iter().all(|b| b & 1 == 1));
        assert_eq!((bodies[0], bodies[15]), (1, 31));
        assert_eq!(body_value(p[5], set_body_value(p[5], 15, 1)), 1);
        assert_eq!(body_value(p[3], 15), 1);
        assert_eq!(body_value(p[3], 11), 0);
    }
    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_poison_zombie_runtime_variants_differ_by_their_crabs() {
        let root = crate::install::discover().expect("installed game");
        let vfs = crate::vpk::Vfs::mount(&root).unwrap();
        let mut world = World::default();
        world.entities.push(modkit_core::Entity {
            properties: vec![
                ("classname".into(), "npc_poisonzombie".into()),
                ("model".into(), "models/zombie/poison.mdl".into()),
            ],
        });
        append_models(&mut world, &vfs);
        let parts = &world.model_body_parts["models/zombie/poison.mdl"];
        assert_eq!(parts.len(), 6);
        let triangles = |body: i32| {
            let key = if body == 0 {
                "models/zombie/poison.mdl#0".to_owned()
            } else {
                format!("models/zombie/poison.mdl#0@{body}")
            };
            world.model_assets[&key]
                .iter()
                .map(|s| s.indices.len() / 3)
                .sum::<usize>()
        };
        // Spawn body 15 (head crab + three nest crabs) and its 31 runtime variants.
        let bodies = body_variants(parts, 15, RUNTIME_BODYGROUPS[0].1);
        assert_eq!(bodies.len(), 32);
        for body in &bodies {
            assert!(triangles(*body) > 0, "{body}");
        }
        // Each nest crab and the crab in hand adds geometry.
        assert!(triangles(15) > triangles(13));
        assert!(triangles(13) > triangles(9));
        assert!(triangles(31) > triangles(15));
        // Headless (ReleaseHeadcrab removes the head crab).
        assert!(triangles(15) > triangles(14));
        println!(
            "triangles 1 {} 15 {} 31 {}",
            triangles(1),
            triangles(15),
            triangles(31)
        );
    }
    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_zombie_headcrab_bodygroup_adds_the_crab_mesh() {
        let game = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount(&game).unwrap();
        let triangles = |path: &str, body| {
            read_model_body(&vfs, path, 0, body)
                .unwrap()
                .iter()
                .map(|s| s.indices.len() / 3)
                .sum::<usize>()
        };
        for path in [
            "models/zombie/classic.mdl",
            "models/zombie/classic_torso.mdl",
            "models/zombie/fast.mdl",
            "models/zombie/poison.mdl",
        ] {
            let data = vfs.read(path).unwrap().unwrap();
            let parts = body_parts(&data).unwrap();
            assert_eq!(parts[1].name, "headcrab1", "{path}");
            // vmdl agrees on the first submodel; later ones come from the raw records.
            let mut geometry = data.clone();
            geometry[180..184].copy_from_slice(&0i32.to_le_bytes());
            let mdl = vmdl::Mdl::read(&geometry).unwrap();
            let raw = studio_submodels(&data).unwrap();
            let first = &mdl.body_parts[0].models[0];
            assert_eq!(raw[0][0].vertex_offset, first.vertex_offset as usize);
            assert!(
                raw[1][0].meshes.is_empty() && raw[1][1].meshes.len() == 1,
                "{path}"
            );
            assert!(triangles(path, 1) > triangles(path, 0), "{path}");
        }
    }
    #[test]
    fn nearest_cubemap_picks_closest_and_breaks_ties_for_earlier() {
        assert_eq!(static_props::nearest_cubemap(&[], Vec3::ZERO), None);
        let origins = [Vec3::ZERO, Vec3::X * 100., Vec3::X * 200.];
        assert_eq!(
            static_props::nearest_cubemap(&origins, Vec3::X * 120.),
            Some(1)
        );
        assert_eq!(
            static_props::nearest_cubemap(&origins, Vec3::X * 50.),
            Some(0)
        );
    }
    #[test]
    fn append_static_prop_surfaces_splits_by_nearest_cubemap_and_keeps_world_unprobed() {
        let tri = |material: &str| Surface {
            background: false,
            material: material.into(),
            vertices: vec![modkit_core::Vertex {
                position: Vec3::ZERO,
                uv: glam::Vec2::ZERO,
                color: [255; 4],
                light_uv: glam::Vec2::ZERO,
                skin: None,
                normal: Vec3::Z,
            }],
            indices: vec![0, 0, 0],
            lightmap: Some(0),
            flex_source: None,
        };
        let mut world = World {
            cubemap_origins: vec![Vec3::ZERO, Vec3::X * 200.],
            surfaces: vec![tri("concrete/floor01")],
            model_instances: vec![
                ModelInstance {
                    background: false,
                    model: "models/wall.mdl".into(),
                    origin: Vec3::X * 10.,
                    angles: Vec3::ZERO,
                    skin: 0,
                    body: 0,
                    scale: 1.,
                    kind: "static_prop".into(),
                    solid: false,
                    solid_mode: None,
                    entity: None,
                    look: String::new(),
                },
                ModelInstance {
                    background: false,
                    model: "models/wall.mdl".into(),
                    origin: Vec3::X * 190.,
                    angles: Vec3::ZERO,
                    skin: 0,
                    body: 0,
                    scale: 1.,
                    kind: "static_prop".into(),
                    solid: false,
                    solid_mode: None,
                    entity: None,
                    look: String::new(),
                },
            ],
            ..Default::default()
        };
        let root = [Surface {
            lightmap: None,
            ..tri("models/props_combine/combine_innerwall001")
        }];
        let mut batches: BTreeMap<PropBatchKey, Surface> = Surface::batch(world.surfaces.drain(..))
            .into_iter()
            .map(|((m, l, b), s)| ((m, l, b, None), s))
            .collect();
        for index in 0..world.model_instances.len() {
            append_static_prop_surfaces(
                &world,
                index,
                &world.model_instances[index],
                static_props::StaticPropGeometry {
                    illumination: Default::default(),
                    checksum: 0,
                    vfs: &Vfs::default(),
                    root: &root,
                },
                &mut batches,
            );
        }
        world.surface_cubemap_probes.clear();
        world.surfaces = Vec::with_capacity(batches.len());
        for ((_, _, _, cubemap), surface) in batches {
            let idx = world.surfaces.len();
            if let Some(origin) = cubemap.and_then(|c| world.cubemap_origins.get(c).copied()) {
                world.surface_cubemap_probes.insert(idx, origin);
            }
            world.surfaces.push(surface);
        }
        assert_eq!(world.surfaces.len(), 3);
        let world_idx = world
            .surfaces
            .iter()
            .position(|s| s.material == "concrete/floor01")
            .unwrap();
        assert!(!world.surface_cubemap_probes.contains_key(&world_idx));
        let mut probes: Vec<_> = world
            .surfaces
            .iter()
            .enumerate()
            .filter(|(_, s)| s.material == "models/props_combine/combine_innerwall001")
            .map(|(i, _)| world.surface_cubemap_probes[&i])
            .collect();
        probes.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(probes, vec![Vec3::ZERO, Vec3::X * 200.]);
    }

    #[test]
    fn an_entity_gives_its_model_the_look_it_names() {
        let entity = |look: &str| modkit_core::Entity {
            properties: vec![
                ("classname".into(), "prop_dynamic".into()),
                ("model".into(), "models/m.mdl".into()),
                ("materiallook".into(), look.into()),
            ],
        };
        let mut world = World {
            entities: vec![entity("glow=1&tint=1,2,3"), entity("shine=1")],
            ..Default::default()
        };
        append_entity_models(&mut world, &Vfs::default());
        let looks: Vec<_> = world.model_instances.iter().map(|i| &i.look).collect();
        assert_eq!(looks, ["?tint=1,2,3&glow=1", ""]);
    }
}
