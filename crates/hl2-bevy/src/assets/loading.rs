//! Off-thread map preparation and stage diagnostics.
use super::{LoadedMap, add_static_decals, normalize_bsp_render_winding};
use anyhow::{Context, Result, bail};
use hl2_simulation::entities::MapLoad;
use modkit_core::World;
use source_assets::{bsp::Bsp, models, vpk::Vfs};
use std::time::Instant;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

struct Timings {
    started: Instant,
    last: Instant,
    stages: BTreeMap<String, f64>,
}
impl Timings {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            last: now,
            stages: BTreeMap::new(),
        }
    }
    fn mark(&mut self, name: &str) {
        let now = Instant::now();
        self.stages.insert(
            name.into(),
            now.duration_since(self.last).as_secs_f64() * 1000.,
        );
        self.last = now;
    }
    fn finish(mut self) -> BTreeMap<String, f64> {
        self.stages
            .insert("total".into(), self.started.elapsed().as_secs_f64() * 1000.);
        self.stages
    }
}

pub(crate) struct LoadInput<'a> {
    pub root: &'a Path,
    pub game: &'a str,
    pub map: &'a str,
    pub canvas: source_ui::canvas::Canvas,
    pub new_game: bool,
    pub config: &'a hl2_ui::config::Config,
    pub progress: &'a hl2_ui::gameui::loading::ProgressReport,
}
#[derive(Default)]
pub(crate) struct LoadMode {
    pub transfer: Option<hl2_simulation::campaign::Transfer>,
    pub background: bool,
    pub cancel: super::work::Cancellation,
    pub audio_reuse: Arc<crate::audio::reuse::AudioReuse>,
    pub allow_bc_textures: bool,
    pub extra_npc_classes: std::collections::BTreeSet<String>,
    pub extra_weapons: std::collections::BTreeSet<String>,
    pub extra_npc_weapons: std::collections::BTreeSet<String>,
    pub world_extensions: Vec<Arc<dyn modkit_core::world_extension::WorldExtension>>,
}
impl LoadMode {
    fn reason(&self, new_game: bool) -> MapLoad {
        match (self.background, new_game) {
            (true, _) => MapLoad::Background,
            (_, true) => MapLoad::NewGame,
            _ => MapLoad::Transition,
        }
    }
}

pub fn load_with_progress(
    root: &Path,
    game: &str,
    map: &str,
    canvas: source_ui::canvas::Canvas,
    new_game: bool,
    config: &hl2_ui::config::Config,
    progress: &hl2_ui::gameui::loading::ProgressReport,
) -> Result<LoadedMap> {
    load(
        LoadInput {
            root,
            game,
            map,
            canvas,
            new_game,
            config,
            progress,
        },
        LoadMode::default(),
    )
}

#[cfg(test)]
pub(super) fn load_with_extra_npcs(
    root: &Path,
    game: &str,
    map: &str,
    extra_npc_classes: std::collections::BTreeSet<String>,
) -> Result<LoadedMap> {
    let config = hl2_ui::config::Config::load_or_default();
    let progress = hl2_ui::gameui::loading::ProgressReport::default();
    load(
        LoadInput {
            root,
            game,
            map,
            canvas: source_ui::canvas::Canvas::default(),
            new_game: true,
            config: &config,
            progress: &progress,
        },
        LoadMode {
            extra_npc_classes,
            ..Default::default()
        },
    )
}

pub(crate) fn load(input: LoadInput<'_>, mode: LoadMode) -> Result<LoadedMap> {
    load_silent(input, mode)?.with_sound()
}

/// A map ready but for its sounds, which another thread still decodes.
pub(crate) struct SilentMap {
    pub map: LoadedMap,
    audio: super::work::Work<crate::audio::PreparedAudio>,
    background: bool,
}
impl SilentMap {
    /// Waits for the sounds; a menu background goes without and gets them once they are ready.
    pub(crate) fn with_sound(self) -> Result<LoadedMap> {
        let started = Instant::now();
        let mut map = self.map;
        (map.audio, map.pending_audio) =
            complete_audio(self.audio, self.background, &mut map.gameplay)?;
        let ms = started.elapsed().as_secs_f64() * 1000.;
        map.load_timings.insert("audio".into(), ms);
        Ok(map)
    }
}

/// The player weapons to load with the map. Those its NPCs carry are among them, as retail
/// creates (and precaches, viewmodel included) their weapon entities then: a dropped one can be
/// picked up at once. `prepare_gameplay` keeps only player weapons of this set.
fn carried_weapons(
    world: &modkit_core::World,
    mode: &LoadMode,
) -> std::collections::BTreeSet<String> {
    let mut weapons = mode.extra_weapons.clone();
    weapons.extend(hl2_simulation::npc_weapons::equipped_npc_weapons(
        world,
        &mode.extra_npc_weapons,
    ));
    weapons
}

/// Everything of a map but its sounds, so the caller has work to do while they decode.
pub(crate) fn load_silent(input: LoadInput<'_>, mut mode: LoadMode) -> Result<SilentMap> {
    let LoadInput {
        root,
        game,
        map,
        canvas,
        new_game,
        config,
        progress,
    } = input;
    mode.cancel.check()?;
    let map = map.trim_end_matches(".bsp");
    let mut timing = Timings::new();
    let hdr = config.video.hdr.is_hdr();
    let (vfs, mut bsp) = mount(root, game, map, hdr, progress, &mut timing)?;
    let vfs = Arc::new(vfs);
    progress.report(0.35, "LoadingProgress_PrecacheWorld");
    let PreparedWorld {
        arrivals,
        world,
        decal_layers,
        model_report,
        weapon_models,
        decal_errors,
    } = prepare_world(&bsp, &vfs, (game, map), config, &mut timing, &mut mode)?;
    progress.report(0.50, "LoadingProgress_SignonDataLocal");
    let player_weapons = carried_weapons(&world, &mode);
    let load = mode.reason(new_game);
    let mut gameplay = prepare_gameplay(world, &vfs, bsp.revision, load, config, &player_weapons)?;
    let world = gameplay.world.clone();
    timing.mark("gameplay");
    mode.cancel.check()?;
    let (
        (materials, mut texture_errors),
        (cubemaps, cubemap_errors),
        mut effects,
        aux,
        mut physics,
        audio,
        shadow_receivers,
    ) = load_map_resources(
        &vfs,
        &mut gameplay,
        &world,
        (map, &bsp, decal_errors, &weapon_models),
        (canvas.clone(), config, &mode),
        progress,
        &mut timing,
    )?;
    arrivals.restore(&world, &mut gameplay.scene, &mut gameplay.ai, &mut physics);
    let (mut details, ropes, mut water) =
        load_world_decor(&vfs, &mut bsp, &world, &materials, config, &mut timing);
    if !mode.world_extensions.is_empty() {
        details.follow_edits();
    }
    let volume_fog = super::water::volume_fog(&bsp, &vfs, &materials, hdr, &mut water);
    effects.sun_depth = crate::effects::sun_depth::Depth::load(&world, &materials);
    texture_errors.extend(cubemap_errors);
    texture_errors.extend(aux.errors);
    let mut load_timings = timing.finish();
    load_timings.extend(aux.timings);
    let map = LoadedMap {
        decal_layers,
        load_timings,
        shadow_receivers,
        flashlight_cookie: aux.cookie,
        game: game.to_owned(),
        effects,
        water,
        volume_fog,
        details,
        ropes,
        eyes: aux.faces.eyes,
        gaze: aux.faces.gaze,
        flexes: aux.faces.flexes,
        sky: aux.sky,
        audio: crate::audio::PreparedAudio::silent(),
        pending_audio: None,
        hud: Some(aux.hud),
        canvas,
        physics: Some(physics),
        gameplay,
        revision: bsp.revision,
        bsp,
        world,
        materials,
        cubemaps,
        texture_errors,
        models: serde_json::to_value(model_report)?,
        vfs,
        geometry: None,
    };
    Ok(SilentMap {
        map,
        audio,
        background: mode.background,
    })
}

fn load_world_decor(
    vfs: &Vfs,
    bsp: &mut Bsp,
    world: &World,
    materials: &BTreeMap<String, super::MaterialData>,
    config: &hl2_ui::config::Config,
    timing: &mut Timings,
) -> (
    crate::rendering::detail_props::PreparedDetails,
    crate::rendering::ropes::PreparedRopes,
    super::water::PreparedWater,
) {
    let picmip = config.video.picmip();
    let details = crate::rendering::detail_props::PreparedDetails::load(vfs, bsp, world, picmip);
    timing.mark("detail_props");
    let ropes = crate::rendering::ropes::PreparedRopes::load(vfs, world, picmip);
    timing.mark("ropes");
    let water = super::water::PreparedWater::build(world, materials, (vfs, picmip));
    timing.mark("water");
    (details, ropes, water)
}

fn prepare_gameplay(
    world: World,
    vfs: &Vfs,
    revision: u32,
    load: MapLoad,
    config: &hl2_ui::config::Config,
    extra_weapons: &std::collections::BTreeSet<String>,
) -> Result<crate::gameplay::Gameplay> {
    let mut gameplay = crate::gameplay::Gameplay::load_with_campaign_weapons(
        world,
        vfs,
        revision,
        load,
        extra_weapons,
    )?;
    let world = gameplay.world.clone();
    hl2_simulation::commentary::CommentaryState::spawn_init(
        &mut gameplay.scene,
        &world,
        config.gameplay.commentary,
        config.video.hdr.is_hdr(),
        load != MapLoad::Transition,
    );
    Ok(gameplay)
}

type MapAudio = (
    crate::audio::PreparedAudio,
    Option<super::work::Work<crate::audio::PreparedAudio>>,
);
fn complete_audio(
    audio_work: super::work::Work<crate::audio::PreparedAudio>,
    background: bool,
    gameplay: &mut crate::gameplay::Gameplay,
) -> Result<MapAudio> {
    let (mut audio, pending_audio) = if background {
        (crate::audio::PreparedAudio::silent(), Some(audio_work))
    } else {
        (audio_work.wait()?, None)
    };
    for (wave, sentence, seconds) in audio.sentences.drain(..) {
        gameplay
            .scene
            .lipsync
            .add_sentence(&wave, sentence, seconds);
    }
    Ok((audio, pending_audio))
}

fn parallel_resources(
    vfs: Arc<Vfs>,
    gameplay: &crate::gameplay::Gameplay,
    canvas: source_ui::canvas::Canvas,
    audio_reuse: Arc<crate::audio::reuse::AudioReuse>,
    hdr: bool,
    cancel: &super::work::Cancellation,
) -> Result<(
    super::work::Work<crate::audio::PreparedAudio>,
    super::work::Work<super::loading_auxiliary::Auxiliary>,
    super::work::Work<hl2_simulation::physics::Physics>,
)> {
    cancel.check()?;
    let world = gameplay.world.clone();
    let aux_vfs = vfs.clone();
    let aux_work = super::work::Work::spawn("hl2-visual-auxiliary", move |cancel| {
        super::loading_auxiliary::load(&aux_vfs, &world, canvas, hdr, &cancel)
    })
    .map_err(anyhow::Error::msg)?;
    let physics_world = gameplay.world.clone();
    let physics_work = super::work::Work::spawn("hl2-physics-build", move |cancel| {
        crate::priority::set_current_thread(crate::priority::Priority::Background);
        cancel.check()?;
        let physics = hl2_simulation::physics::Physics::new(&physics_world);
        cancel.check()?;
        Ok(physics)
    })
    .map_err(anyhow::Error::msg)?;
    let plan = crate::audio::PreparedAudio::plan(&vfs, gameplay);
    cancel.check()?;
    let audio_vfs = vfs.clone();
    let audio_work = super::work::Work::spawn("hl2-audio-preparation", move |cancel| {
        plan.decode(&audio_vfs, &cancel, &audio_reuse)
    })
    .map_err(anyhow::Error::msg)?;
    Ok((audio_work, aux_work, physics_work))
}

/// The decoded `world` with its extensions' edits, its faces wound for rendering and its static
/// decals on them; returns the decals that keep an order, which are not in its surfaces.
pub(crate) fn extend_world(
    world: &mut World,
    vfs: &Vfs,
    (extensions, game, map): (
        &[Arc<dyn modkit_core::world_extension::WorldExtension>],
        &str,
        &str,
    ),
    decal_errors: &mut Vec<String>,
) -> Vec<(modkit_core::Surface, super::DecalLayer)> {
    let applied =
        modkit_core::world_extension::apply_world_extensions(extensions, game, map, world, vfs);
    for (id, edits) in applied {
        bevy::log::info!("map extension {id}: {edits} edits on {game}/{map}");
    }
    normalize_bsp_render_winding(world);
    // Static infodecals land on world brush faces only, before static props are merged.
    add_static_decals(world, vfs, decal_errors)
}

/// UTIL_EntityInSolid: `point` is in a solid leaf, which the space outside the map is too, or in
/// a brush of MASK_SOLID.
fn buried(bsp: &Bsp, world: &World, point: glam::Vec3) -> bool {
    const MASK_SOLID: u32 = 0x1 | 0x2 | 0x8 | 0x4000;
    let within = |b: &modkit_core::Brush| {
        let planes = &b.planes;
        b.contents & MASK_SOLID != 0 && planes.iter().all(|p| p.normal.dot(point) <= p.distance)
    };
    bsp.cluster(point).is_ok_and(|cluster| cluster < 0) || world.brushes.iter().any(within)
}

struct PreparedWorld {
    arrivals: hl2_simulation::campaign::Arrivals,
    decal_layers: Vec<super::DecalLayer>,
    world: World,
    model_report: models::ModelReport,
    weapon_models: Vec<String>,
    decal_errors: Vec<String>,
}
fn prepare_world(
    bsp: &Bsp,
    vfs: &Vfs,
    (game, map): (&str, &str),
    config: &hl2_ui::config::Config,
    timing: &mut Timings,
    mode: &mut LoadMode,
) -> Result<PreparedWorld> {
    mode.cancel.check()?;
    let mut world = bsp.world(map).context("decode Source world")?;
    world.warnings.extend(vfs.warnings.iter().cloned());
    let mut decal_errors = Vec::new();
    let extensions = (&mode.world_extensions[..], game, map);
    let layered = extend_world(&mut world, vfs, extensions, &mut decal_errors);
    // F4 / npc_create spawn pool: hidden templates required by map entities or script commands.
    let empty = std::collections::BTreeSet::new();
    let extras = if mode.background {
        &empty
    } else {
        &mode.extra_npc_classes
    };
    hl2_simulation::ai::spawn::append_required_pool(&mut world, extras);
    // What the map's supply crates and resupplies can drop.
    hl2_simulation::crates::append_pool(&mut world);
    // What its dropships carry, and how their soldiers come out.
    hl2_simulation::ai::dropship::parts::append_loads(&mut world);
    // CNPC_Citizen::SelectModel (citizen types, random heads), before models load.
    hl2_simulation::citizens::select_models(&mut world, hl2_simulation::ai::spawn::POOL_KEY);
    let arrivals = mode
        .transfer
        .take()
        .map(|t| t.prepare(&mut world, |world, p| buried(bsp, world, p)))
        .unwrap_or_default();
    // After the props carried over from the last map are in.
    let gibs = models::ragdoll_gibs(&world, vfs);
    hl2_simulation::ai::spawn::append_gib_templates(&mut world, gibs);
    let commentary_enabled = config.gameplay.commentary;
    if commentary_enabled {
        hl2_simulation::commentary::append_world_commentary(&mut world, vfs, map);
    }
    timing.mark("world");
    let (model_report, weapon_models) =
        prepare_models(&mut world, vfs, bsp, config.video.root_lod(), timing, mode);
    modkit_core::world_extension::rig_world_extensions(&mode.world_extensions, &mut world, vfs);
    mode.cancel.check()?;
    let decal_layers = layered
        .into_iter()
        .map(|(surface, layer)| {
            world.surfaces.push(surface);
            layer
        })
        .collect();
    timing.mark("models");
    Ok(PreparedWorld {
        arrivals,
        decal_layers,
        world,
        model_report,
        weapon_models,
        decal_errors,
    })
}

fn mount(
    root: &Path,
    game: &str,
    map: &str,
    hdr: bool,
    progress: &hl2_ui::gameui::loading::ProgressReport,
    timing: &mut Timings,
) -> Result<(Vfs, Bsp)> {
    if map.is_empty()
        || map.len() > 128
        || !map
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        bail!("map must be a bare Source map name");
    }
    progress.report(0.05, "LoadingProgress_SpawningServer");
    if game.is_empty()
        || !game
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        bail!("game must be a bare installation folder name");
    }
    let mut vfs = Vfs::mount_game(root, game).context("mount installed owned content")?;
    timing.mark("mount");
    progress.report(0.15, "LoadingProgress_LoadMap");
    let bytes = vfs
        .read(&format!("maps/{map}.bsp"))?
        .with_context(|| format!("owned map {game}/maps/{map}.bsp not found"))?;
    if bytes.len() > 512 * 1024 * 1024 {
        bail!("owned map exceeds 512 MiB read limit");
    }
    let bsp = Bsp::parse_with(&bytes, hdr).with_context(|| format!("decode {map}.bsp"))?;
    vfs.mount_pak(bsp.lump(40)).context("mount map pak")?;
    timing.mark("bsp");
    Ok((vfs, bsp))
}

/// The weapons that lie on the map are VPhysics objects once a maker copies them.
fn append_lying_weapon_physics(world: &mut World, vfs: &Vfs) {
    let lying: BTreeSet<_> = (world.model_instances.iter())
        .filter(|instance| {
            ["weapon_", "item_"]
                .iter()
                .any(|own| instance.kind.starts_with(own))
        })
        .map(|instance| instance.model.clone())
        .collect();
    for model in lying {
        let _ = source_assets::models::append_model_physics(world, vfs, &model);
    }
    // A chopper's bombs are physics objects too.
    if world.entities.iter().any(|e| e.class() == "npc_helicopter") {
        let bomb = hl2_simulation::projectiles::chopper_bomb::MODEL;
        let _ = source_assets::models::append_model_physics(world, vfs, bomb);
    }
}

/// The rigs of models that no draw asks for: those that carry an effect script's sprites, and the
/// player's, whose hitboxes take NPC bullets (CHL2_Player::Spawn).
fn append_unseen_rigs(world: &mut World, vfs: &Vfs) {
    let player = [hl2_simulation::gameplay::PLAYER_MODEL.to_owned()];
    let mut failures = hl2_simulation::map_effects::path_effects::append_rigs(world, vfs);
    failures.extend(source_assets::models::append_rigs(world, vfs, &player));
    world.warnings.append(&mut failures);
}

fn prepare_models(
    world: &mut World,
    vfs: &Vfs,
    bsp: &Bsp,
    root_lod: usize,
    timing: &mut Timings,
    mode: &LoadMode,
) -> (models::ModelReport, Vec<String>) {
    let model_report = models::append_map_models(world, vfs, root_lod, Some(bsp));
    source_assets::door_sounds::resolve(world, vfs);
    super::envmap_select::place_probes(world);
    timing.mark("model_props");
    // Landed canisters swap to the broken model (SDK SetLanded): preload its rig (with the
    // open sequences) and surfaces when the map has any canister.
    if world
        .entities
        .iter()
        .any(|e| e.class() == "env_headcrabcanister")
    {
        let broken = source_assets::models::BROKEN_CANISTER_MODEL;
        let key = format!("{broken}#0");
        if !world.rigs.contains_key(&key) {
            let wanted: std::collections::BTreeSet<String> = ["open", "idle_open", "idle_closed"]
                .into_iter()
                .map(str::to_owned)
                .collect();
            match source_assets::animation::load(vfs, broken, &wanted) {
                Ok(rig) => {
                    world.rigs.insert(key.clone(), rig);
                }
                Err(error) => world.warnings.push(format!("{broken}: {error:#}")),
            }
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = world.model_assets.entry(key) {
            match source_assets::models::read_model_lod(vfs, broken, 0, root_lod) {
                Ok(surfaces) => {
                    entry.insert(surfaces);
                }
                Err(error) => world.warnings.push(format!("{broken}: {error:#}")),
            }
        }
        // The miniature skybox model (SDK ENV_HEADCRABCANISTER_SKYBOX_MODEL): flown
        // before world entry, static (the spin is the entity's rotation).
        let skybox = source_assets::models::SKYBOX_CANISTER_MODEL;
        let key = format!("{skybox}#0");
        if !world.rigs.contains_key(&key) {
            match source_assets::animation::load(vfs, skybox, &std::collections::BTreeSet::new()) {
                Ok(rig) => {
                    world.rigs.insert(key.clone(), rig);
                }
                Err(error) => world.warnings.push(format!("{skybox}: {error:#}")),
            }
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = world.model_assets.entry(key) {
            match source_assets::models::read_model_lod(vfs, skybox, 0, root_lod) {
                Ok(surfaces) => {
                    entry.insert(surfaces);
                }
                Err(error) => world.warnings.push(format!("{skybox}: {error:#}")),
            }
        }
    }
    source_assets::bone_followers::resolve(world, vfs);
    source_assets::converted_props::resolve(world, vfs);
    let _gibs_without_physics = source_assets::models::append_break_physics(world, vfs);
    timing.mark("model_gibs");
    // NPC weapon world models: only those used by map/pooled NPCs or scripts (DESIGN 14w).
    let needed_npc_weapons =
        hl2_simulation::npc_weapons::required_npc_weapons(world, &mode.extra_npc_weapons);
    let weapon_models = crate::runtime_weapons::load_world_weapon_models(
        world,
        vfs,
        &needed_npc_weapons,
        root_lod,
        &BTreeSet::new(),
    );
    append_unseen_rigs(world, vfs);
    timing.mark("model_rigs");
    append_lying_weapon_physics(world, vfs);
    // The thrown frag is a VPhysics object (CGrenadeFrag::CreateVPhysics): a Rapier body
    // from w_grenade.phy (12-sided prism as a round cylinder, the .phy's IVP inertia) and
    // SDK spawn orientation. Session 13 replay against five native throws (lob, roll,
    // overhand, plaza, wall) fits as well as or better than the old fitted swept box.
    let frag_needed = mode.extra_weapons.contains("weapon_frag")
        || world.entities.iter().any(|e| {
            matches!(e.class(), "weapon_frag" | "npc_combine_s")
                || (e.class().eq_ignore_ascii_case("game_player_equip")
                    && e.get("weapon_frag").is_some_and(|v| v.trim() != "0"))
        });
    if frag_needed {
        crate::runtime_weapons::load_frag_projectile_physics(world, vfs, &BTreeSet::new());
    }
    (model_report, weapon_models)
}

#[expect(clippy::type_complexity)]
fn load_map_resources(
    vfs: &Arc<Vfs>,
    gameplay: &mut crate::gameplay::Gameplay,
    world: &World,
    (map, bsp, decal_errors, weapon_models): (&str, &Bsp, Vec<String>, &[String]),
    (canvas, config, mode): (
        source_ui::canvas::Canvas,
        &hl2_ui::config::Config,
        &LoadMode,
    ),
    progress: &hl2_ui::gameui::loading::ProgressReport,
    timing: &mut Timings,
) -> Result<(
    (BTreeMap<String, super::MaterialData>, Vec<String>),
    (Vec<super::cubemaps::Sample>, Vec<String>),
    crate::effects::PreparedEffects,
    super::loading_auxiliary::Auxiliary,
    hl2_simulation::physics::Physics,
    super::work::Work<crate::audio::PreparedAudio>,
    Arc<hl2_simulation::shadows::receivers::Receivers>,
)> {
    let hdr = config.video.hdr.is_hdr();
    let (picmip, root_lod) = (config.video.picmip(), config.video.root_lod());
    let (audio_work, aux_work, physics_work) = parallel_resources(
        vfs.clone(),
        gameplay,
        canvas,
        mode.audio_reuse.clone(),
        hdr,
        &mode.cancel,
    )?;
    timing.mark("parallel_plan");
    let effects = crate::effects::PreparedEffects::load_with_lod_for_weapons(
        vfs,
        world,
        root_lod,
        &gameplay.precached_weapons,
    );
    timing.mark("effects");
    let materials = super::loading_materials::load(
        vfs,
        world,
        (&effects, weapon_models, gameplay),
        decal_errors,
        (picmip, hdr, mode.allow_bc_textures),
        (progress, &mode.cancel),
    )?;
    mode.cancel.check()?;
    timing.mark("materials");
    let cubemaps = super::cubemaps::load(vfs, map, bsp, (picmip, hdr));
    timing.mark("cubemaps");
    progress.report(0.90, "LoadingProgress_SignonLocal");
    let aux = aux_work.wait()?;
    timing.mark("aux_wait");
    let physics = physics_work.wait()?;
    timing.mark("physics");
    progress.report(1.0, "LoadingProgress_SignonLocal");
    let shadow_receivers = Arc::new(crate::shadows::receivers(world, &materials.0));
    timing.mark("shadows_cookie");
    mode.cancel.check()?;
    Ok((
        materials,
        cubemaps,
        effects,
        aux,
        physics,
        audio_work,
        shadow_receivers,
    ))
}
