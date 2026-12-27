//! Models loaded after the map, through the map's own model loader.
use super::{MaterialData, load_material};
use anyhow::{Result, bail};
use modkit_core::{Surface, World};
use source_assets::{models, vpk::Vfs};
use std::collections::{BTreeMap, BTreeSet};

/// Breakable gibs and chunks by render key.
pub(crate) type Gibs = BTreeMap<String, Vec<Surface>>;

/// A model loaded after the map (late precache, DESIGN 14r part B): its world tables
/// (`world`: one prop_physics instance through the map's model loader: mesh, rig,
/// .phy solid/pieces, propdata, breaks, illumination), the materials not already
/// loaded, and its studio hull.
pub struct PreparedModel {
    pub world: World,
    pub materials: BTreeMap<String, MaterialData>,
    pub hull: (glam::Vec3, glam::Vec3),
    /// Its breakable gibs/chunks by render key (the map preloads these per prop).
    pub gibs: BTreeMap<String, Vec<Surface>>,
}

/// What the models of `world`'s entities need once their meshes are read: the physics of what
/// they break into, their animations, and the gib meshes.
pub(crate) fn finish_models(world: &mut World, vfs: &Vfs, root_lod: usize) -> Gibs {
    let _ = models::append_break_physics(world, vfs);
    let rig_failures = models::append_rigs(world, vfs, &[]);
    world.warnings.extend(rig_failures);
    let mut gibs = Gibs::new();
    for (path, skin) in crate::effects::gib_models(world) {
        match crate::effects::read_effect_model_lod(vfs, &path, skin, root_lod) {
            Ok(surfaces) => {
                gibs.insert(hl2_simulation::gibs::render_key(&path, skin), surfaces);
            }
            Err(e) => world.warnings.push(format!("{path}: {e:#}")),
        }
    }
    gibs
}

/// The materials `world`'s models and their `gibs` show.
pub(crate) fn model_materials(world: &World, gibs: &Gibs) -> BTreeSet<String> {
    let surfaces = world.model_assets.values().chain(gibs.values()).flatten();
    surfaces.map(|s| s.material.clone()).collect()
}

/// Load a model on a worker thread with explicit video configuration and block-compression support.
pub fn prepare_model_with_options(
    vfs: &Vfs,
    model: &str,
    class: &str,
    known: &BTreeSet<String>,
    config: &hl2_ui::config::Config,
    allow_bc: bool,
) -> Result<PreparedModel> {
    let root_lod = config.video.root_lod();
    let picmip = config.video.picmip();
    let hdr = config.video.hdr.is_hdr();
    let mut world = World {
        entities: vec![modkit_core::Entity {
            properties: vec![
                ("classname".into(), class.into()),
                ("model".into(), model.into()),
            ],
        }],
        ..Default::default()
    };
    let report = models::append_models_lod(&mut world, vfs, root_lod);
    if world.model_assets.is_empty() {
        bail!("{model}: {}", report.errors.join("; "));
    }
    let gibs = finish_models(&mut world, vfs, root_lod);
    let hull = models::read_hull(vfs, model)?;
    let names = model_materials(&world, &gibs);
    let options = (picmip, hdr, allow_bc);
    let (materials, errors) = load_materials(vfs, names.difference(known), options);
    world.warnings.extend(errors);
    Ok(PreparedModel {
        world,
        materials,
        hull,
        gibs,
    })
}

/// Materials by name with what could not be read, at (picmip, HDR, block compression).
pub(crate) fn load_materials<'a>(
    vfs: &Vfs,
    names: impl Iterator<Item = &'a String>,
    options: (i32, bool, bool),
) -> (BTreeMap<String, MaterialData>, Vec<String>) {
    let (mut cache, mut frames, mut decoded, mut errors) =
        (BTreeMap::new(), BTreeMap::new(), 0usize, Vec::new());
    let mut load = |name: &String| {
        let read = (&mut cache, &mut frames, &mut decoded, &mut errors);
        load_material(vfs, name, read.0, read.1, read.2, read.3, options)
    };
    let materials = names.map(|name| (name.clone(), load(name))).collect();
    (materials, errors)
}
