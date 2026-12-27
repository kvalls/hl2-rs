//! Makes the running map what its extensions would make of it now, without a load
//! (`Gameplay::swap_world`): a worker builds the map as they left it and as they would now
//! (`build`), and the difference goes in at once when every asset it needs is here
//! (`Gameplay::install_swap`). Frames without a swap do nothing.

mod build;
mod entities;
mod outdoors;
mod ropes;
mod triangles;

pub(crate) use build::{NewFaces, Prepared};
pub(crate) use entities::{Added, NpcKind, npc_kind};
pub(crate) use triangles::append;

use crate::assets::{envmap_select::Reflection, work::Work};
use crate::audio::{Audio, preparation::ladder_cues, reuse::AudioReuse};
use crate::effects::Effects;
use crate::gameplay::{
    Gameplay, Swapped,
    world_swap::{Extended, Request},
};
use crate::rendering::world_cells::{Source, WorldSources};
use crate::rendering::{LightmapPages, ModelCache, SourceMaterial, WorldMaterials};
use crate::simulation::Simulation;
use crate::ui_host::Console;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Assets, Image, Mesh, Res, ResMut, Resource};
use modkit_core::World;
use source_assets::vpk::Vfs;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

pub(crate) fn unchanged(a: &World, b: &World, brush: usize) -> bool {
    build::unchanged(a, b, brush)
}

/// The map's content, what its extensions made, and the swap being prepared.
#[derive(Resource)]
pub(crate) struct WorldSwaps {
    vfs: Arc<Vfs>,
    audio: Arc<AudioReuse>,
    game: String,
    extended: Extended,
    job: Option<(Instant, Work<Prepared>)>,
    /// A prepared swap held until its NPCs' classes have loaded.
    waiting: Option<Waiting>,
}

struct Waiting {
    new: Prepared,
    tickets: Vec<Arc<()>>,
    worker_ms: f64,
}

impl WorldSwaps {
    pub(crate) fn new(loaded: &crate::assets::LoadedMap, audio: Arc<AudioReuse>) -> Self {
        let surfaces = loaded.world.surfaces.len();
        let extended = Extended {
            layered: (surfaces - loaded.decal_layers.len()..surfaces).collect(),
            ..Default::default()
        };
        Self {
            vfs: loaded.vfs.clone(),
            audio,
            game: loaded.game.clone(),
            extended,
            job: None,
            waiting: None,
        }
    }
}

/// What the worker reads and the install changes.
#[derive(SystemParam)]
pub(crate) struct Host<'w> {
    game: ResMut<'w, Gameplay>,
    sim: ResMut<'w, Simulation>,
    console: Res<'w, Console>,
    options: Option<Res<'w, crate::Options>>,
    caps: Option<Res<'w, crate::TextureCaps>>,
    audio: Option<ResMut<'w, Audio>>,
}

#[derive(SystemParam)]
pub(crate) struct Drawing<'w, 's> {
    cache: Option<ResMut<'w, ModelCache>>,
    textures: Option<ResMut<'w, WorldMaterials>>,
    pages: Option<ResMut<'w, LightmapPages>>,
    sources: Option<ResMut<'w, WorldSources>>,
    effects: ResMut<'w, Effects>,
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<SourceMaterial>>,
    outdoors: outdoors::Drawn<'w, 's>,
    strung: ropes::Strung<'w, 's>,
}

/// Starts the swap asked for and installs the one that is ready.
pub(crate) fn poll(mut swaps: ResMut<WorldSwaps>, mut host: Host, mut drawing: Drawing) {
    if let Some((started, job)) = &swaps.job {
        let started = *started;
        let Some(result) = job.poll() else {
            return;
        };
        swaps.job = None;
        let worker_ms = started.elapsed().as_secs_f64() * 1000.;
        match result {
            Ok(new) => {
                let added: Vec<_> = new.entities.iter().zip(&new.lineup.kept).collect();
                let added = added.into_iter().filter(|(_, kept)| kept.is_none());
                let added: Vec<_> = added.map(|(a, _)| &a.entity).collect();
                swaps.waiting = Some(Waiting {
                    tickets: host.game.want_npc_templates(&added),
                    new,
                    worker_ms,
                });
            }
            Err(error) => host.game.exchange.outcome = Some(Err(error)),
        }
    }
    let loading = |w: &Waiting| w.tickets.iter().any(|t| Arc::strong_count(t) > 1);
    if swaps.waiting.as_ref().is_some_and(loading) {
        return;
    }
    if let Some(Waiting { new, worker_ms, .. }) = swaps.waiting.take() {
        let installing = Instant::now();
        let outcome = install(new, &mut swaps.extended, &mut host, &mut drawing);
        let outcome = outcome.map(|swapped| Swapped {
            worker_ms,
            install_ms: installing.elapsed().as_secs_f64() * 1000.,
            ..swapped
        });
        host.game.exchange.outcome = Some(outcome);
    }
    if host.game.exchange.request.is_none() {
        return;
    }
    let request = host.game.exchange.request.take().expect("checked above");
    match start(&swaps, request, &host, &drawing) {
        Ok(job) => swaps.job = Some((Instant::now(), job)),
        Err(error) => host.game.exchange.outcome = Some(Err(error)),
    }
}

fn start(
    swaps: &WorldSwaps,
    Request { before, restore }: Request,
    host: &Host,
    drawing: &Drawing,
) -> Result<Work<Prepared>, String> {
    let options = host.options.as_deref().ok_or("no map extensions here")?;
    let cache = drawing.cache.as_deref().ok_or("the map is not drawn yet")?;
    let now = options.world_extensions.clone();
    if !now.iter().any(|e| e.id() == before.id()) {
        return Err(format!(
            "{} is not one of the game's extensions",
            before.id()
        ));
    }
    let then = now.iter().map(|e| match e.id() == before.id() {
        true => before.clone(),
        false => e.clone(),
    });
    let video = &host.console.source.config.video;
    let compressed = host.caps.as_deref().is_some_and(|c| c.bc);
    let input = build::Input {
        vfs: swaps.vfs.clone(),
        name: (swaps.game.clone(), host.game.world.name.clone()),
        versions: [then.collect(), now.clone()],
        pages: swaps.extended.pages.clone(),
        live_pages: host.game.world.lightmaps.len(),
        overlays: host.game.world.overlays.clone(),
        entities: swaps.extended.entities.clone(),
        lost: match restore {
            true => host.game.scene.killed().collect(),
            false => Default::default(),
        },
        npcs: host.game.npc_kinds(),
        root_lod: video.root_lod(),
        sun: drawing.effects.sun_depth.is_ready() && host.game.impacts.finds_sky(&host.game.world),
        quality: (video.picmip(), video.hdr.is_hdr(), compressed),
        known: cache.definitions.keys().cloned().collect(),
        waves: host
            .audio
            .as_deref()
            .map(Audio::loaded_wave_paths)
            .unwrap_or_default(),
        audio: swaps.audio.clone(),
        ladder_cues: ladder_cues(&host.game),
    };
    Work::spawn("hl2-world-swap", move |cancel| {
        build::prepare(&input, &cancel)
    })
}

/// Puts a prepared swap in with its materials, gibs and sounds, or refuses it whole.
fn install(
    mut new: Prepared,
    extended: &mut Extended,
    host: &mut Host,
    drawing: &mut Drawing,
) -> Result<Swapped, String> {
    let Drawing {
        cache: Some(cache),
        textures: Some(textures),
        pages: Some(pages),
        sources: Some(sources),
        effects,
        images,
        meshes,
        materials,
        outdoors,
        strung,
    } = drawing
    else {
        return Err("the map is not drawn yet".into());
    };
    if let Some(material) = built_at_load(&new, cache) {
        return Err(format!(
            "{material} is water, a camera screen or a moving two-layer effect"
        ));
    }
    let game = &mut *host.game;
    let loaded = std::mem::take(&mut new.materials);
    cache.reflections = new.world.reflections.clone();
    let caches = (&mut **cache, &mut **textures);
    crate::runtime_materials::install(loaded, caches, images, (game, effects));
    let gibs = std::mem::take(&mut new.gibs);
    effects.add_models(gibs, cache, meshes, materials);
    if let Some(audio) = host.audio.as_deref_mut() {
        audio.merge_late(std::mem::take(&mut new.audio), &mut game.scene.lipsync);
    }
    let first_page = game.world.lightmaps.len();
    let (mut swapped, follow) = game.install_swap(&mut new, extended, &mut host.sim.physics)?;
    let retuned = retune(cache, &new.retuned);
    swapped.reflections = retuned.len();
    game.follow_reflections(retuned);
    let assets = (&mut **images, &mut **meshes, &mut **materials);
    swapped.outdoors = std::mem::take(&mut new.outdoors).install(game, effects, outdoors, assets);
    if let Some(ropes) = new.ropes.take() {
        let states = &game.scene.states;
        let poses = states.iter().map(|s| (s.origin, s.rotation)).collect();
        let sampling = host.console.source.config.video.texture_sampling();
        strung.replace(ropes, poses, sampling);
    }
    pages.append(&game.world.lightmaps[first_page..], images);
    pages.forget(&follow.unused_pages);
    for (index, layer) in follow.layers {
        let surface = &game.world.surfaces[index];
        let definition = &cache.definitions[&surface.material];
        let source = Source::Surface(index as u32);
        sources.adopt(source, surface, definition, (None, Some(layer)));
    }
    Ok(swapped)
}

/// Gives the materials in play their new reflection, whatever the case of their names; tells
/// which began or stopped reflecting the nearest cubemap sample.
fn retune(
    cache: &mut ModelCache,
    retuned: &BTreeMap<String, Reflection>,
) -> BTreeMap<String, bool> {
    if retuned.is_empty() {
        return BTreeMap::new();
    }
    let shown = cache.definitions.iter();
    let changed = shown.filter_map(|(name, material)| {
        let new = *retuned.get(&name.to_ascii_lowercase())?;
        (new != Reflection::of(material)).then(|| (name.clone(), new))
    });
    let changed: Vec<_> = changed.collect();
    let toggled = changed.into_iter().filter_map(|(name, reflection)| {
        let mut material = cache.definitions.remove(&name)?;
        let before = cache.reflects(&material);
        reflection.apply(&mut material);
        let toggled = before != cache.reflects(&material);
        cache.definitions.insert(name.clone(), material);
        Some((name, toggled))
    });
    toggled.collect()
}

/// A material of the changed faces that is drawn only through what the load builds with the map.
fn built_at_load(new: &Prepared, cache: &ModelCache) -> Option<String> {
    let built = |material: &&str| {
        let late = new.materials.get(*material).map(|m| &m.material);
        let definition = cache.definitions.get(*material).or(late);
        definition.is_some_and(|d| d.water.is_some() || d.two_texture.is_some() || d.camera)
    };
    let entities = new.entities.iter();
    let entities = entities.chain(new.returning.iter().map(|(_, added)| added));
    let models = entities.filter_map(|e| e.brush.as_ref());
    let faces = new.added.iter().map(|faces| &faces.surface);
    let faces = faces.chain(new.overlays.iter().map(|(_, overlay)| overlay));
    let faces = faces.chain(models.flat_map(|m| &m.surfaces));
    let shown = faces.map(|s| s.material.as_str());
    let painted = new.repainted.values().flatten().map(String::as_str);
    let mut shown = shown.chain(new.removed.materials()).chain(painted);
    shown.find(built).map(str::to_owned)
}

#[cfg(test)]
mod owned_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{MaterialData, envmap_select::set_strength};

    /// A weapon that first shows while a swap is prepared comes in with the strength of before.
    #[test]
    fn a_material_that_came_in_during_the_bake_follows_its_new_strength() {
        let mut cache = ModelCache {
            reflections: [("models/items/tin".to_owned(), 0.)].into(),
            ..Default::default()
        };
        for name in ["models/Items/Tin", "models/Items/Can"] {
            cache.define(name.into(), MaterialData::default());
        }
        let mut glossy = MaterialData::default();
        set_strength(&mut glossy, 2.);
        let new = [("models/items/tin".to_owned(), Reflection::of(&glossy))].into();
        let told = retune(&mut cache, &new);
        assert_eq!(told, [("models/Items/Tin".to_owned(), true)].into());
        let tin = &cache.definitions["models/Items/Tin"];
        assert_eq!(Reflection::of(tin), Reflection::of(&glossy));
        assert!(
            retune(&mut cache, &new).is_empty(),
            "nothing left to change"
        );
    }
}
