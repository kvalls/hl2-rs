//! Materials an edit to the live map puts on a face or a placed brush that the map had not
//! loaded: read and decoded on a worker thread, then uploaded. The draws of the edit wait for
//! them (`rendering::refresh_world_draws`, `refresh_brush_draws`).

use crate::{
    assets::{self, MaterialData},
    effects::Effects,
    gameplay::Gameplay,
    rendering::{ModelCache, WorldMaterials},
    ui_host::Console,
};
use bevy::prelude::{Assets, Image, Res, ResMut, Resource};
use source_assets::vpk::Vfs;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    thread::JoinHandle,
};

/// A decoded material, its `$surfaceprop` and what could not be read.
#[derive(Default)]
pub(crate) struct Loaded {
    pub(crate) material: MaterialData,
    surfaceprop: Option<String>,
    errors: Vec<String>,
}

/// Uploads materials loaded after the map for its faces and models, and notes what they are
/// made of for marks, sounds and the sun.
pub(crate) fn install(
    loaded: BTreeMap<String, Loaded>,
    (cache, textures): (&mut ModelCache, &mut WorldMaterials),
    images: &mut Assets<Image>,
    (game, effects): (&mut Gameplay, &mut Effects),
) {
    let mut materials = BTreeMap::new();
    for (name, loaded) in loaded {
        for error in &loaded.errors {
            bevy::log::warn!("{error}");
        }
        effects.sun_depth.material_loaded(&name, &loaded.material);
        game.impacts
            .material_loaded(name.clone(), loaded.surfaceprop);
        materials.insert(name, loaded.material);
    }
    if !materials.is_empty() {
        textures.add(cache, images, materials);
    }
}

struct Job {
    result: Arc<Mutex<Loaded>>,
    /// `None` when the thread could not start.
    worker: Option<JoinHandle<()>>,
}

/// The map's content and the loads in flight, by material name.
#[derive(Resource)]
pub(crate) struct RuntimeMaterials {
    vfs: Arc<Vfs>,
    jobs: BTreeMap<String, Job>,
}

impl RuntimeMaterials {
    pub(crate) fn new(vfs: Arc<Vfs>) -> Self {
        Self {
            vfs,
            jobs: BTreeMap::new(),
        }
    }

    fn start(&mut self, name: &str, quality: (i32, bool, bool)) {
        if self.jobs.contains_key(name) {
            return;
        }
        let result = Arc::<Mutex<Loaded>>::default();
        let (vfs, material, out) = (self.vfs.clone(), name.to_owned(), result.clone());
        let worker = crate::priority::spawn_background("hl2-material-load", move || {
            let loaded = load(&vfs, &material, quality);
            if let Ok(mut slot) = out.lock() {
                *slot = loaded;
            }
        });
        let worker = worker
            .inspect_err(|e| bevy::log::warn!("{name}: material thread failed: {e}"))
            .ok();
        self.jobs.insert(name.to_owned(), Job { result, worker });
    }

    /// The loads that ended. One that failed gives a default material, drawn as missing, so
    /// the edit that waits for it still shows.
    fn finished(&mut self) -> BTreeMap<String, Loaded> {
        let done = |_: &String, job: &mut Job| {
            let running = job.worker.as_ref().is_some_and(|w| !w.is_finished());
            !running
        };
        let ended = self.jobs.extract_if(.., done);
        ended
            .map(|(name, job)| {
                let loaded = job.result.lock().map(|mut l| std::mem::take(&mut *l));
                (name, loaded.unwrap_or_default())
            })
            .collect()
    }
}

pub(crate) fn load(vfs: &Vfs, name: &str, quality: (i32, bool, bool)) -> Loaded {
    let (mut textures, mut frames) = (BTreeMap::new(), BTreeMap::new());
    let (mut decoded, mut errors) = (0, Vec::new());
    let mut material = assets::load_material(
        vfs,
        name,
        &mut textures,
        &mut frames,
        &mut decoded,
        &mut errors,
        quality,
    );
    assets::look::apply(name, &mut material, &mut errors);
    let surfaceprop = vfs.material_value(name, "$surfaceprop").ok().flatten();
    Loaded {
        material,
        surfaceprop,
        errors,
    }
}

/// Starts loading the materials of edited faces and brushes that are not in, and installs the
/// finished ones. Frames with no such edit do nothing.
pub(crate) fn poll(
    mut game: ResMut<Gameplay>,
    mut runtime: ResMut<RuntimeMaterials>,
    (cache, textures): (Option<ResMut<ModelCache>>, Option<ResMut<WorldMaterials>>),
    mut images: ResMut<Assets<Image>>,
    mut effects: ResMut<Effects>,
    (console, caps): (Res<Console>, Option<Res<crate::TextureCaps>>),
) {
    let edited = !game.surface_edits.is_empty()
        || !game.exchange.overlays.is_empty()
        || !game.brush_reshapes.is_empty();
    if !edited && runtime.jobs.is_empty() {
        return;
    }
    let (Some(mut cache), Some(mut textures)) = (cache, textures) else {
        return;
    };
    let video = &console.source.config.video;
    let compressed = caps.is_some_and(|c| c.bc);
    let quality = (video.picmip(), video.hdr.is_hdr(), compressed);
    for name in game.edited_materials() {
        if !cache.definitions.contains_key(name) {
            runtime.start(name, quality);
        }
    }
    let finished = runtime.finished();
    let drawing = (&mut *cache, &mut *textures);
    install(finished, drawing, &mut images, (&mut game, &mut effects));
}
