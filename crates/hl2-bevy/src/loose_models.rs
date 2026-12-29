//! Installed models shown without an entity: nothing in the simulation, the physics, the saves
//! or the map's entity list knows of them. A model is read on a worker thread the first time
//! it is asked for, stands in its first sequence's first pose, is lit where it is as any studio
//! model, and only the player's own camera draws it ([`LAYER`]), so monitors, reflections and
//! point views never do.
use crate::{
    assets::MaterialData,
    effects::{self, ModelPart},
    gameplay::Gameplay,
    rendering::{self, ModelCache, SourceMaterial},
    runtime_props::RuntimeProps,
    ui_host::Console,
};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::{
    App, Assets, Commands, Component, DetectChangesMut, Entity, Handle, Image, IntoScheduleConfigs,
    Mesh, Mesh3d, MeshMaterial3d, Plugin, PostUpdate, Query, Res, ResMut, Resource, Transform,
    TransformSystems, Vec3, Visibility, With, resource_exists,
};
use modkit_core::lighting::StyleMark;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// The render layer of these models; only the player's world camera shows it.
pub(crate) const LAYER: usize = 8;

/// A model, where it stands (Source units) and the colour its textures are multiplied by.
#[derive(Clone, Debug, PartialEq)]
pub struct LooseModel {
    pub model: String,
    pub origin: glam::Vec3,
    pub rotation: glam::Quat,
    /// Linear; above 1 brightens.
    pub tint: [f32; 3],
    pub visible: bool,
}

/// The models to show, by a name their owner chooses.
#[derive(Resource, Default)]
pub struct LooseModels {
    wanted: BTreeMap<String, LooseModel>,
    shown: BTreeMap<String, Shown>,
    parts: BTreeMap<String, Parts>,
}

impl LooseModels {
    /// Shows the model `name`, or moves the one that is there.
    pub fn show(&mut self, name: &str, model: LooseModel) {
        match self.wanted.get_mut(name) {
            Some(current) => *current = model,
            None => {
                self.wanted.insert(name.to_owned(), model);
            }
        }
    }
    pub fn remove(&mut self, name: &str) {
        self.wanted.remove(name);
    }
    /// The model of `name` in its own space, once it is read; the same `Arc` while it stays.
    pub fn triangles(&self, name: &str) -> Option<&Triangles> {
        match self.parts.get(&self.wanted.get(name)?.model)? {
            Parts::Ready(_, triangles) => Some(triangles),
            _ => None,
        }
    }
    fn idle(&self) -> bool {
        self.wanted.is_empty() && self.shown.is_empty() && self.parts.is_empty()
    }
}

/// The corners of a model's triangles, in Source units.
pub type Triangles = Arc<[[glam::Vec3; 3]]>;

struct Shown {
    model: String,
    draws: Vec<(Entity, Handle<SourceMaterial>)>,
    /// Where it was lit last, and by which lamps.
    lit: Option<(glam::Vec3, StyleMark)>,
    tint: [f32; 3],
}

type Slot = Arc<Mutex<Option<Result<Loaded, String>>>>;

enum Parts {
    Loading(Slot),
    Ready(Vec<ModelPart>, Triangles),
    Failed,
}

struct Loaded {
    images: Vec<(String, Image)>,
    definitions: BTreeMap<String, MaterialData>,
    meshes: Vec<(String, Mesh)>,
    triangles: Triangles,
}

pub(crate) struct LooseModelsPlugin;
impl Plugin for LooseModelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LooseModels>().add_systems(
            PostUpdate,
            present
                .run_if(|models: Res<LooseModels>| !models.idle())
                .run_if(resource_exists::<Gameplay>)
                .run_if(resource_exists::<ModelCache>)
                .run_if(resource_exists::<RuntimeProps>)
                .before(TransformSystems::Propagate),
        );
    }
}

type MapContent<'w> = (
    Res<'w, Gameplay>,
    Res<'w, Console>,
    Option<Res<'w, crate::TextureCaps>>,
    ResMut<'w, RuntimeProps>,
    ResMut<'w, ModelCache>,
);
type RenderAssets<'w> = (
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<SourceMaterial>>,
    ResMut<'w, Assets<Image>>,
);

fn present(
    mut commands: Commands,
    mut models: ResMut<LooseModels>,
    (game, console, caps, mut props, mut cache): MapContent,
    (mut meshes, mut materials, mut images): RenderAssets,
    mut draws: Query<(&mut Transform, &mut Visibility), With<LooseDraw>>,
) {
    let LooseModels {
        wanted,
        shown,
        parts,
    } = &mut *models;
    shown.retain(|name, shown| {
        let keep = wanted.get(name).is_some_and(|w| w.model == shown.model);
        if !keep {
            for (entity, _) in &shown.draws {
                commands.entity(*entity).try_despawn();
            }
        }
        keep
    });
    parts.retain(|model, _| wanted.values().any(|w| w.model == *model));
    let bc = caps.as_deref().is_some_and(|c| c.bc);
    for (name, wanted) in wanted.iter() {
        let transform = rendering::entity_transform(wanted.origin, wanted.rotation);
        if !shown.contains_key(name) {
            let part = parts
                .entry(wanted.model.clone())
                .or_insert_with(|| load(&wanted.model, &console, bc, (&mut props, &cache)));
            install(
                part,
                &wanted.model,
                &mut cache,
                (&mut meshes, &mut materials, &mut images),
            );
            let Parts::Ready(ready, _) = part else {
                continue;
            };
            let draws = spawn(&mut commands, ready, &mut materials, transform);
            shown.insert(
                name.clone(),
                Shown {
                    model: wanted.model.clone(),
                    draws,
                    lit: None,
                    tint: wanted.tint,
                },
            );
        }
        let shown = shown.get_mut(name).expect("inserted above");
        let seen = match wanted.visible {
            true => Visibility::Visible,
            false => Visibility::Hidden,
        };
        for (entity, _) in &shown.draws {
            if let Ok((mut at, mut visibility)) = draws.get_mut(*entity) {
                at.set_if_neq(transform);
                visibility.set_if_neq(seen);
            }
        }
        let lighting = game.world.lighting.as_deref();
        let outdated = (shown.lit).is_none_or(|(at, lamps)| {
            at.distance_squared(wanted.origin) >= 1.
                || lighting.is_some_and(|l| l.styles.changed_since(lamps))
        });
        if !outdated && shown.tint == wanted.tint {
            continue;
        }
        let light = lighting.map(|l| l.state_at(wanted.origin));
        let lamps = light.as_ref().map(|l| l.mark).unwrap_or_default();
        (shown.lit, shown.tint) = (Some((wanted.origin, lamps)), wanted.tint);
        let light = light.map(|l| rendering::ModelLighting::from_state(&l, false));
        for (_, material) in &shown.draws {
            if let Some(mut material) = materials.get_mut(material) {
                if let Some(light) = &light {
                    material.lighting = *light;
                }
                material.tint = Vec3::from_array(wanted.tint).extend(material.tint.w);
            }
        }
    }
}

#[derive(Component)]
struct LooseDraw;

fn spawn(
    commands: &mut Commands,
    parts: &[ModelPart],
    materials: &mut Assets<SourceMaterial>,
    transform: Transform,
) -> Vec<(Entity, Handle<SourceMaterial>)> {
    let mut draws = Vec::with_capacity(parts.len());
    for (mesh, material) in parts {
        // Its own copy, for its light and colour.
        let Some(own) = materials.get(material).cloned() else {
            continue;
        };
        let own = materials.add(own);
        let entity = commands.spawn((
            LooseDraw,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(own.clone()),
            transform,
            RenderLayers::layer(LAYER),
        ));
        draws.push((entity.id(), own));
    }
    draws
}

/// Starts reading a model through the running map's content.
fn load(
    model: &str,
    console: &Console,
    bc: bool,
    (props, cache): (&mut RuntimeProps, &ModelCache),
) -> Parts {
    let slot = Slot::default();
    let (vfs, known) = (props.vfs().clone(), props.known(cache));
    let config = console.source.config.clone();
    let (name, out) = (model.to_owned(), slot.clone());
    let started = crate::priority::spawn_background("hl2-loose-model", move || {
        let loaded = read(&vfs, &name, &known, &config, bc).map_err(|e| format!("{e:#}"));
        *out.lock().expect("loose model") = Some(loaded);
    });
    match started {
        Ok(_) => Parts::Loading(slot),
        Err(error) => {
            bevy::log::warn!("{model}: {error}");
            Parts::Failed
        }
    }
}

fn read(
    vfs: &source_assets::vpk::Vfs,
    model: &str,
    known: &crate::runtime_props::Known,
    config: &hl2_ui::config::Config,
    bc: bool,
) -> anyhow::Result<Loaded> {
    let video = &config.video;
    let surfaces = effects::read_effect_model_lod(vfs, model, 0, video.root_lod())?;
    let names: BTreeSet<String> = surfaces.iter().map(|s| s.material.clone()).collect();
    let options = (video.picmip(), video.hdr.is_hdr(), bc);
    let missing = names.difference(&known.def_names);
    let (materials, errors) = crate::assets::load_materials(vfs, missing, options);
    for error in errors {
        bevy::log::warn!("{model}: {error}");
    }
    let (images, definitions) = rendering::model_cache::prebuild_materials(
        materials,
        &known.textures,
        video.texture_sampling().0,
    );
    let triangles = surfaces.iter().flat_map(|surface| {
        let corner = |i: &u32| surface.vertices[*i as usize].position;
        let (corners, _) = surface.indices.as_chunks::<3>();
        corners.iter().map(move |ends| ends.each_ref().map(corner))
    });
    let triangles = triangles.collect();
    let models = BTreeMap::from([(model.to_owned(), surfaces)]);
    let mut built = effects::prebuild_models(models, &definitions, &known.defs);
    Ok(Loaded {
        images,
        definitions,
        meshes: built.remove(model).unwrap_or_default(),
        triangles,
    })
}

/// Turns a finished load into meshes and materials.
fn install(
    parts: &mut Parts,
    model: &str,
    cache: &mut ModelCache,
    (meshes, materials, images): (
        &mut Assets<Mesh>,
        &mut Assets<SourceMaterial>,
        &mut Assets<Image>,
    ),
) {
    let Parts::Loading(slot) = parts else { return };
    let Some(result) = slot.lock().expect("loose model").take() else {
        return;
    };
    *parts = match result {
        Ok(loaded) => {
            cache.add_prebuilt_materials(images, loaded.images, loaded.definitions);
            let ready = loaded.meshes.into_iter().map(|(name, mesh)| {
                let material = effects::part_material(&name, cache, materials);
                (meshes.add(mesh), material)
            });
            Parts::Ready(ready.collect(), loaded.triangles)
        }
        Err(error) => {
            bevy::log::warn!("{model}: {error}");
            Parts::Failed
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_shown_moved_and_taken_away_by_its_name() {
        let mut models = LooseModels::default();
        assert!(models.idle());
        let at = |x: f32| LooseModel {
            model: "models/a.mdl".into(),
            origin: glam::Vec3::X * x,
            rotation: glam::Quat::IDENTITY,
            tint: [1.; 3],
            visible: true,
        };
        models.show("one", at(1.));
        models.show("two", at(2.));
        models.show("one", at(3.));
        assert_eq!(models.wanted.len(), 2);
        assert_eq!(models.wanted["one"], at(3.));
        // Not read yet.
        assert!(models.triangles("one").is_none());
        let read: Triangles = Arc::new([[glam::Vec3::ZERO; 3]]);
        let ready = Parts::Ready(Vec::new(), read);
        models.parts.insert("models/a.mdl".into(), ready);
        assert_eq!(models.triangles("two").unwrap().len(), 1);
        models.remove("one");
        assert!(models.triangles("one").is_none() && !models.idle());
    }
}
