//! Depth-tested host adapter for shared owned projectile sprites and impact marks.
mod frame_quads;
mod gibs;
mod initial;
mod marks;
mod material;
mod model_reading;
mod playing;
mod prepared;
mod quads;
mod shells;
mod shots;
mod smoke;
mod sprite_modes;
pub(crate) mod sun_depth;
mod sun_sprites;
pub(crate) mod warmup;
use crate::{assets::LoadedMap, gameplay::Gameplay, rendering, simulation::Simulation};
use bevy::{
    asset::RenderAssetUsages,
    mesh::Indices,
    prelude::*,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
};
pub use gibs::{gib_models, present_gibs};
use hl2_simulation::{
    map_effects::scripted_effects::ScriptedEffects, projectile_visuals::ProjectileVisuals,
    projectiles::ProjectileKind,
};
pub(crate) use material::adds_in_gamma;
pub(crate) use model_reading::read_effect_model_lod;
use modkit_core::Surface;
pub use prepared::PreparedEffects;
pub(crate) use quads::QuadDraw;
use quads::QuadLayer;
pub use quads::install_quad_buffer;
pub use shells::{PresentShellsSet, ShellDraw, present_shells};
use std::collections::BTreeMap;
pub(crate) use sun_sprites::LoadedSprites;

const TRILINEAR: hl2_ui::config::Filtering = hl2_ui::config::Filtering::Trilinear;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(EffectKey)]
pub struct EffectMaterial {
    #[texture(0)]
    #[sampler(1)]
    texture: Handle<Image>,
    /// The alpha test's bound; the alpha's factor, or 2 where the texture's does not count,
    /// negative without fog; the colour's factor; how it is shaded (`sprite_modes::shading`, 1
    /// and 2 for marks).
    #[uniform(2)]
    parameters: Vec4,
    #[storage(3, read_only, visibility(vertex))]
    quad_rows: Handle<bevy::render::storage::ShaderBuffer>,
    kind: usize,
    /// kRenderGlow: no depth test or write.
    ignore_z: bool,
}
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct EffectKey {
    kind: usize,
    ignore_z: bool,
    /// Drawn into the gamma layer (`rendering::gamma_layer`).
    gamma: bool,
}
impl From<&EffectMaterial> for EffectKey {
    fn from(m: &EffectMaterial) -> Self {
        Self {
            kind: m.kind,
            ignore_z: m.ignore_z,
            gamma: m.parameters.w < 0.,
        }
    }
}
#[derive(Component)]
pub(crate) struct DecalDraw {
    id: usize,
}
#[derive(Component)]
pub(crate) struct GrenadeDraw {
    id: u64,
}
/// One projectile model surface: mesh and material.
pub(crate) type ModelPart = (Handle<Mesh>, Handle<rendering::SourceMaterial>);

pub(crate) fn part_material(
    material_name: &str,
    cache: &rendering::ModelCache,
    materials: &mut Assets<rendering::SourceMaterial>,
) -> Handle<rendering::SourceMaterial> {
    let fallback = crate::assets::MaterialData::default();
    let definition = cache.definitions.get(material_name).unwrap_or(&fallback);
    let base = cache
        .base_texture(definition)
        .unwrap_or(&cache.white)
        .clone();
    let mut mat = rendering::make_material(
        definition,
        base,
        cache.white.clone(),
        None,
        (&cache.white, &cache.black_cube, &cache.flashlight),
    );
    mat.lightmap_bump = cache.white_bump_array.clone();
    materials.add(mat)
}

/// Build gib/projectile meshes on a worker thread before main-thread installation.
pub(crate) fn prebuild_models(
    models: BTreeMap<String, Vec<Surface>>,
    new_defs: &BTreeMap<String, crate::assets::MaterialData>,
    known_defs: &BTreeMap<String, crate::assets::MaterialData>,
) -> BTreeMap<String, Vec<(String, Mesh)>> {
    let fallback = crate::assets::MaterialData::default();
    models
        .into_iter()
        .map(|(key, surfaces)| {
            let parts = surfaces
                .iter()
                .map(|surface| {
                    let definition = new_defs
                        .get(&surface.material)
                        .or_else(|| known_defs.get(&surface.material))
                        .unwrap_or(&fallback);
                    (
                        surface.material.clone(),
                        rendering::mesh_from_surface(surface, definition),
                    )
                })
                .collect();
            (key, parts)
        })
        .collect()
}

impl Effects {
    /// Gib models loaded after the map (DESIGN 14r part B) by render key, textured from
    /// the model cache like the map's gibs.
    pub fn add_models(
        &mut self,
        models: BTreeMap<String, Vec<Surface>>,
        cache: &rendering::ModelCache,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<rendering::SourceMaterial>,
    ) {
        let prebuilt = prebuild_models(models, &BTreeMap::new(), &cache.definitions);
        self.add_prebuilt_models(prebuilt, cache, meshes, materials);
    }

    /// Install gib/projectile meshes that were already built on a background worker.
    pub(crate) fn add_prebuilt_models(
        &mut self,
        models: BTreeMap<String, Vec<(String, Mesh)>>,
        cache: &rendering::ModelCache,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<rendering::SourceMaterial>,
    ) {
        for (key, surfaces) in models {
            if self.grenade_meshes.contains_key(&key) {
                continue;
            }
            let parts = surfaces
                .into_iter()
                .map(|(material_name, mesh)| {
                    let material = part_material(&material_name, cache, materials);
                    if let Some(def) = cache.definitions.get(&material_name) {
                        self.gib_reflections.record(&material, def);
                    }
                    (meshes.add(mesh), material)
                })
                .collect();
            self.grenade_meshes.insert(key, parts);
        }
    }
}
#[derive(Resource)]
pub struct Effects {
    source: ProjectileVisuals,
    materials: BTreeMap<String, Handle<EffectMaterial>>,
    /// Names of the materials that blend by pure addition: their quads share a mesh.
    additive: std::collections::BTreeSet<String>,
    quads: QuadLayer,
    sky_quads: QuadLayer,
    smoke: smoke::Smoke,
    marks: BTreeMap<usize, (Entity, Handle<Mesh>, usize)>,
    grenade_meshes: BTreeMap<String, Vec<ModelPart>>,
    /// Unmasked, unlit model parts that need a local reflection when spawned.
    gib_reflections: gibs::Reflections,
    /// Gib draws by gib id: entity, its own material (lighting and fade alpha) and the
    /// material's authored alpha mode.
    gibs: BTreeMap<u64, Vec<(Entity, Handle<rendering::SourceMaterial>, AlphaMode)>>,
    /// Lighting origin, lamps and alpha last applied per gib.
    gib_state: BTreeMap<u64, (glam::Vec3, modkit_core::lighting::StyleMark, u8)>,
    gib_draws: usize,
    grenades: BTreeMap<u64, Vec<Entity>>,
    /// Stuck crossbow bolt model instances by StuckBolt id.
    stuck: BTreeMap<u64, Vec<Entity>>,
    /// Viewmodel-space sprite/beam quads on the viewmodel camera's layer.
    viewmodel_quads: QuadLayer,
    quad_gpu: quads::QuadGpu,
    viewmodel_draws: usize,
    shell_tracker: hl2_simulation::shells::ShellEjectTracker,
    shells: Vec<shells::ActiveShell>,
    shell_time: f64,
    shell_shot_serial: u64,
    shells_ejected: usize,
    shell_draws: usize,
    rng: u64,
    /// The viewmodel's bob and lag, and the viewmodel camera's position in viewmodel space
    /// (Source axes) that its sway gives (`camera::present_player_view`).
    pub(crate) viewmodel_sway: hl2_simulation::viewmodel_sway::ViewmodelSway,
    pub(crate) viewmodel_camera: glam::Vec3,
    /// The newest crossbow load effect already given its CrossbowLoad sparks.
    load_sparks: f64,
    /// The newest gravity gun EFFECT_LAUNCH already given its GaussExplosion.
    launch_sparks: f64,
    /// The newest shot effect consumed (Gameplay::shot_effects) and the start time of the
    /// newest viewmodel fire animation given its AE_MUZZLEFLASH.
    shot_serial: u64,
    player_flash: f64,
    /// The newest Inventory::muzzle_flash_count given its viewmodel elight.
    player_muzzle_lights: u64,
    /// Scene time of the last elight decay (CL_DecayLights runs once per frame).
    elight_time: f64,
    /// env_steam and env_smokestack puffs.
    jets: hl2_simulation::steam_jets::particles::JetParticles,
    /// FX_GunshotSplash drops, gouts and ripples.
    splashes: hl2_simulation::water_splash::particles::SplashParticles,
    model_errors: Vec<String>,
    draws: usize,
    sun_quads: usize,
    sun_visibility: hl2_simulation::env_lightglow::Visibility,
    light_visibility: hl2_simulation::env_lightglow::Visibility,
    sprite_visibility: hl2_simulation::env_lightglow::Visibility,
    sun_blocked_samples: usize,
    sun_time: f64,
    pub(crate) sun_depth: sun_depth::Depth,
    sky_blocked_samples: usize,
    dust_quads: std::ops::Range<usize>,
    dust_materials: Vec<String>,
    grenade_draws: usize,
    mark_draws: usize,
    pose_mismatches: usize,
    observed_decals: usize,
    observed_grenades: usize,
}
impl Effects {
    /// A loaded decal material (impact textures) by name.
    pub(crate) fn decal_material(&self, name: &str) -> Option<Handle<EffectMaterial>> {
        self.materials.get(name).cloned()
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"sun_quads":self.sun_quads,"sky_blocked_samples":self.sky_blocked_samples,"sun_visibility":self.sun_visibility.fractions,"lightglow_visibility":self.light_visibility.fractions,"sprite_visibility":self.sprite_visibility.fractions,"sun_blocked_samples":self.sun_blocked_samples,"dust_quads":self.dust_quads.len(),"smoke_quads":self.smoke.quads.shown().len(),"sprite_draws":self.draws,"pooled_quads":self.quads.counts().0,"batched_quads":self.quads.counts().1,
            "viewmodel_sprite_draws":self.viewmodel_draws,"stuck_bolt_draws":self.stuck.len(),
            "grenade_draws":self.grenade_draws,"gib_draws":self.gib_draws,"shells_ejected":self.shells_ejected,"shell_draws":self.shell_draws,"decal_draws":self.mark_draws,"pose_mismatches":self.pose_mismatches, "observed_decals":self.observed_decals,"observed_grenades":self.observed_grenades,
            "muzzle_flashes":self.source.muzzle.flashes,"tracers":self.source.muzzle.tracers_made,
            "ball_frames":self.source.ball_frames,"effect_frames":self.source.effect_frames,
            "particle_emitters":self.source.particles.diagnostics,"missing_particle_draws":self.source.missing_particle_draws,"particle_systems":self.source.pcf.diagnostics,"sky_quads":self.source.sky_quads.len(),
            "sprite_errors":self.source.errors,"model_errors":self.model_errors,
            "limitations":"owned smoke/fire/ember/debris/electric emitters and shock rings; native RNG, ambient cubes, soft depth blending, beam tessellation, particle-manager scheduling, animated receivers and exact shading remain unfinished"})
    }
}
pub fn install(
    loaded: &LoadedMap,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<rendering::SourceMaterial>,
    effects: &mut Assets<EffectMaterial>,
    images: &mut Assets<Image>,
) {
    let (mut handles, additive) = sprite_modes::materials(&loaded.effects, effects, images);
    for (name, decal) in &loaded.gameplay.impacts.textures {
        let texture = images.add(rendering::image(
            decal.image.width,
            decal.image.height,
            decal.image.rgba.clone(),
            false,
        ));
        handles.insert(
            name.clone(),
            effects.add(if decal.translucent {
                // Alpha-blended, lit through the mark's vertex colour (linear light) and
                // the view exposure like the world (w = 1).
                EffectMaterial {
                    texture,
                    parameters: Vec4::new(0.001, 1., 1., 1.),
                    quad_rows: quads::QUAD_ROWS,
                    kind: 2,
                    ignore_z: false,
                }
            } else {
                // DecalModulate (mod2x), alpha-tested above 0 like the retail shader.
                EffectMaterial {
                    texture,
                    parameters: Vec4::new(0.001, 1., 2., 2.),
                    quad_rows: quads::QUAD_ROWS,
                    kind: 4,
                    ignore_z: false,
                }
            }),
        );
    }
    let cookie = loaded.flashlight_cookie.as_deref();
    let (white, black_cube, flashlight, _) = rendering::fallback_images(images, cookie, TRILINEAR);
    let white_bump_array = rendering::fallback_bump_array(images);
    let mut grenade_meshes = BTreeMap::new();
    let mut gib_reflections = gibs::Reflections::default();
    let mut bases = BTreeMap::new();
    for (model, surface) in loaded
        .effects
        .models
        .iter()
        .flat_map(|(model, surfaces)| surfaces.iter().map(move |s| (model.clone(), s)))
    {
        let fallback = crate::assets::MaterialData::default();
        let definition = loaded.materials.get(&surface.material).unwrap_or(&fallback);
        let base = bases
            .entry(surface.material.clone())
            .or_insert_with(|| {
                definition.base.as_ref().map_or_else(
                    || white.clone(),
                    |i| {
                        images.add(rendering::gpu_image_filtered(
                            i.as_ref().clone(),
                            true,
                            definition.base_srgb(),
                            TRILINEAR,
                        ))
                    },
                )
            })
            .clone();
        let mut mat = rendering::make_material(
            definition,
            base,
            white.clone(),
            None,
            (&white, &black_cube, &flashlight),
        );
        mat.lightmap_bump = white_bump_array.clone();
        let material = materials.add(mat);
        gib_reflections.record(&material, definition);
        grenade_meshes.entry(model).or_insert_with(Vec::new).push((
            meshes.add(rendering::mesh_from_surface(surface, definition)),
            material,
        ));
    }
    // Move CPU sprite state out of PreparedMap after all owned images are uploaded.
    let mut installed = Effects::new(
        (handles, additive),
        grenade_meshes,
        loaded.effects.model_errors.clone(),
    );
    installed.sun_depth = loaded.effects.sun_depth.clone();
    installed.gib_reflections = gib_reflections;
    commands.insert_resource(installed);
}
pub fn adopt(source: ProjectileVisuals, scripted: ScriptedEffects, commands: &mut Commands) {
    commands.queue(move |world: &mut World| {
        let mut e = world.resource_mut::<Effects>();
        e.source = source;
        e.quads.clear();
        e.sky_quads.clear();
        e.smoke = smoke::Smoke::new(scripted);
        e.viewmodel_quads.clear();
        e.marks.clear();
        e.grenades.clear();
        e.stuck.clear();
        e.gibs.clear();
        e.gib_state.clear();
        e.shells.clear();
        e.shell_tracker = Default::default();
        e.shell_time = 0.;
        e.shells_ejected = 0;
        e.shell_draws = 0;
    });
}
fn mesh(
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    dynamic: bool,
) -> Mesh {
    let count = positions.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        if dynamic {
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD
        } else {
            RenderAssetUsages::RENDER_WORLD
        },
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.; 2]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
/// Launch beams and sparks stay active only inside `[0.0, 0.1)` seconds after the launch.
fn launch_beam_active(time: f64, at: f64) -> bool {
    (0. ..0.1).contains(&(time - at))
}

struct LaunchView {
    eye: glam::Vec3,
    forward: glam::Vec3,
    right: glam::Vec3,
    up: glam::Vec3,
    factor: f32,
    offset: glam::Vec3,
    raw_viewmodel_fov: f32,
}

fn push_physcannon_launch(
    effects: &mut Effects,
    game: &Gameplay,
    view: &LaunchView,
    described: &mut hl2_simulation::viewmodel_effects::ViewmodelEffects,
) {
    // DoEffectLaunch: te GaussExplosion 4 units before the end point (random direction)
    // once, and for 0.1 s a CBeam orangelight1 from the end point to attachment 1 (width
    // 6.4 -> 12.8, brightness 255, noise 2). The world end point is moved into viewmodel
    // space by the inverse of FormatViewModelAttachment so it projects where it is.
    if game.inventory.active != "weapon_physcannon" {
        return;
    }
    let Some((at, end)) = game.inventory.physcannon.last_launch else {
        return;
    };
    if !launch_beam_active(game.scene.time, at) {
        return;
    }
    let shot = (end - view.eye).normalize_or(view.forward);
    if at > effects.launch_sparks {
        effects.launch_sparks = at;
        let r = &mut effects.rng;
        let mut unit = || shots::next_random(r) * 2. - 1.;
        let direction = glam::Vec3::new(unit(), unit(), unit());
        effects
            .source
            .spawn_gauss_sparks(end - shot * 4., direction, game.scene.time);
    }
    if view.raw_viewmodel_fov > 0. {
        let d = end - view.eye;
        described
            .beams
            .push(hl2_simulation::viewmodel_effects::ViewmodelBeam {
                start: hl2_simulation::viewmodel_effects::Anchor::Local(
                    glam::Vec3::new(
                        d.dot(view.forward),
                        -d.dot(view.right) / view.factor,
                        d.dot(view.up) / view.factor,
                    ) - view.offset,
                ),
                end: hl2_simulation::viewmodel_effects::Anchor::Index(1),
                material: "sprites/orangelight1",
                width: 6.4,
                end_width: (12.8, 12.8),
                brightness: 255.,
                color: [255, 255, 255],
                noise: (2., 2.),
                shade_in: false,
            });
    }
}

/// The active viewmodel's posed rig (same clip choice as rendering::animate) and the
/// SDK viewmodel sprites/beams as viewmodel-space quads.
fn viewmodel_quads(
    game: &Gameplay,
    effects: &mut Effects,
    (sim, drawn): (&Simulation, f64),
    aspect: f32,
) -> Vec<hl2_simulation::projectile_visuals::Quad> {
    use hl2_simulation::viewmodel_effects as vm;
    let mut described = game.viewmodel_effects();
    let new_load = (game.inventory.active == "weapon_crossbow")
        .then(|| {
            game.inventory
                .crossbow
                .load_effects
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .filter(|at| *at > effects.load_sparks && *at <= game.scene.time);
    // AE_MUZZLEFLASH on the viewmodel's fire sequence (cycle 0 in the owned models).
    let elapsed_fire = (game.scene.time - game.inventory.animation_at).max(0.) as f32;
    let flash_due = (game.inventory.animation_at > effects.player_flash)
        .then_some(())
        .and_then(|()| {
            game.weapons
                .get(&game.inventory.active)
                .and_then(|w| {
                    game.world
                        .rigs
                        .get(&format!("{}#0", w.viewmodel.to_lowercase()))
                })
                .and_then(|rig| {
                    let clip = rig.clips.get(&game.inventory.animation)?;
                    clip.events
                        .iter()
                        .filter(|e| e.cycle * clip.duration() <= elapsed_fire)
                        .find_map(|e| {
                            use hl2_simulation::muzzle_effects as fx;
                            if e.name.eq_ignore_ascii_case("AE_MUZZLEFLASH") {
                                return fx::parse(&e.options);
                            }
                            // Obsolete CL_EVENT_MUZZLEFLASH0-3 (the RPG): attachment n.
                            let (kind, index) = fx::parse_obsolete(e.id, &e.options)?;
                            Some((kind, rig.attachments.get(index)?.name.clone()))
                        })
                })
        });
    let first_person_live = effects
        .source
        .muzzle
        .emitters
        .iter()
        .any(|e| e.first_person);
    // CBasePlayer::DoMuzzleFlash -> the viewmodel's ProcessMuzzleFlashEvent elight.
    let muzzle_light_due = game.inventory.muzzle_flash_count != effects.player_muzzle_lights;
    if described.sprites.is_empty()
        && described.beams.is_empty()
        && new_load.is_none()
        && flash_due.is_none()
        && !first_person_live
        && !muzzle_light_due
    {
        effects.player_muzzle_lights = game.inventory.muzzle_flash_count;
        return Vec::new();
    }
    let Some(rig) = game.weapons.get(&game.inventory.active).and_then(|w| {
        game.world
            .rigs
            .get(&format!("{}#0", w.viewmodel.to_lowercase()))
    }) else {
        return Vec::new();
    };
    let matrices = game.inventory.viewmodel_matrices(rig, drawn);
    let fov = game.inventory.view_fov(game.scene.time);
    let framing = sim.viewmodel_framing(&game.inventory.active, aspect);
    let raw_viewmodel_fov =
        vm::viewmodel_fov(sim.viewmodel_fov, game.inventory.fov.default_fov, fov);
    let viewmodel_fov =
        crate::camera::viewmodel_projection(raw_viewmodel_fov, framing.fov_offset, 1000., aspect)
            .0
            .to_degrees();
    let world_fov = sim.world_camera_fov(sim.view_fov(fov), aspect).to_degrees();
    let offset = glam::Vec3::from_array(framing.offset);
    // DoLoadEffect -> "CrossbowLoad" (client c_weapon_crossbow.cpp): FX_ElectricSpark at
    // viewmodel attachment 1, a world position from FormatViewModelAttachment (right/up
    // offsets scaled by tan(fov / 2) / tan(viewmodel fov / 2), depth kept).
    let forward = glam::Vec3::from_array(crate::source_direction(sim.yaw, sim.pitch).to_array());
    let right = forward.cross(glam::Vec3::Z).normalize_or(glam::Vec3::Y);
    let up = right.cross(forward);
    let factor = (world_fov.to_radians() * 0.5).tan() / (viewmodel_fov.to_radians() * 0.5).tan();
    let eye = glam::Vec3::from_array(sim.eye().to_array());
    if muzzle_light_due {
        effects.player_muzzle_lights = game.inventory.muzzle_flash_count;
        // GetAttachment(1) on the viewmodel is FormatViewModelAttachment'ed into the world.
        if let Some(local) = vm::anchor_position(rig, &matrices, &vm::Anchor::Index(1))
            && viewmodel_fov > 0.
        {
            let world = eye + forward * local.x - right * local.y * factor + up * local.z * factor;
            let rng = &mut effects.rng;
            let mut random = || shots::next_random(rng);
            effects.source.muzzle.elights.muzzle_flash(
                VIEWMODEL_LIGHT_KEY,
                world,
                false,
                game.scene.time,
                &mut random,
            );
        }
    }
    if let Some(at) = new_load {
        effects.load_sparks = at;
        if let Some(local) = vm::anchor_position(rig, &matrices, &vm::Anchor::Index(1))
            && raw_viewmodel_fov > 0.
        {
            let local = local + offset;
            let world = eye + forward * local.x - right * local.y * factor + up * local.z * factor;
            effects.source.spawn_sparks(world, game.scene.time);
        }
    }
    push_physcannon_launch(
        effects,
        game,
        &LaunchView {
            eye,
            forward,
            right,
            up,
            factor,
            offset,
            raw_viewmodel_fov,
        },
        &mut described,
    );
    if let Some((kind, attachment)) = flash_due {
        effects.player_flash = game.inventory.animation_at;
        if let Some(frame) = rig
            .attachment(&attachment)
            .and_then(|a| rig.attachment_matrix(&matrices, a))
        {
            let rng = &mut effects.rng;
            let mut random = || shots::next_random(rng);
            effects.source.muzzle.flash(
                kind,
                true,
                frame,
                game.inventory.animation_at,
                &mut random,
            );
        }
    }
    // First-person flashes draw in viewmodel space at the viewmodel camera's scale.
    let mut flashes = effects.source.muzzle.particle_quads(
        true,
        game.scene.time,
        -glam::Vec3::Y,
        glam::Vec3::Z,
        vm::attachment_size_factor(viewmodel_fov, fov),
    );
    flashes.retain(|q| effects.source.sprites.contains_key(&q.material));
    let sprites = &effects.source.sprites;
    let rng = &mut effects.rng;
    let mut random = || shots::next_random(rng);
    let mut quads = vm::viewmodel_quads(
        &described,
        &|anchor| vm::anchor_position(rig, &matrices, anchor),
        &|material| sprites.get(material).map(|s| f32::from(s.image.width)),
        &mut random,
        vm::attachment_size_factor(viewmodel_fov, world_fov),
    );
    vm::behind_viewmodel(&mut quads, effects.viewmodel_camera);
    quads.extend(flashes);
    quads
}
/// New muzzle flashes and tracers from the simulation's shot effect log.
/// The viewmodel's entity index in muzzle elight keys (any index no map entity uses).
const VIEWMODEL_LIGHT_KEY: usize = 0xF_FFFF;
impl Effects {
    /// CL_DecayLights before a frame's new elights; returns the game time since the last frame.
    fn decay_lights(&mut self, time: f64) -> f32 {
        let frametime = (time - self.elight_time).max(0.) as f32;
        self.elight_time = time;
        self.source.muzzle.elights.decay(time, frametime);
        frametime
    }
    /// Live entity lights (elights) as dworldlight_t for model lighting.
    pub(crate) fn elights(&self, floor: f32) -> Vec<modkit_core::lighting::WorldLight> {
        self.source
            .muzzle
            .elights
            .active()
            .map(|l| l.dynamic_light().world_light(floor))
            .collect()
    }
}
type GrenadeDraws<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<GrenadeDraw>, Without<quads::QuadDraw>),
>;
pub fn present(
    mut commands: Commands,
    mut effects: ResMut<Effects>,
    game: Res<Gameplay>,
    sim: Res<Simulation>,
    (sky, frame, performance, blend, poses, mut pvs): frame_quads::Frame<'_>,
    (mut meshes, mut buffers): (
        ResMut<Assets<Mesh>>,
        ResMut<Assets<bevy::render::storage::ShaderBuffer>>,
    ),
    (mut quad_draws, mut draws): (quads::QuadDraws, GrenadeDraws),
) {
    let _timing = crate::performance::scope(performance.as_deref(), "effects");
    let mut laps = crate::gameplay::timing::Laps::new(performance.as_deref());
    let (yaw, pitch) = sim.view_angles();
    let direction = glam::Vec3::from_array(crate::source_direction(yaw, pitch).to_array());
    let frametime = effects.decay_lights(game.scene.time);
    shots::shot_effects(&game, &sim.physics, &mut effects);
    effects
        .source
        .particles
        .glass_bursts(&game.scene.breakable_surfs);
    effects.source.env_sparks(&game.scene.env_sparks.bursts);
    laps.mark("effects_shots");
    let view_origin = glam::Vec3::from_array(sim.view_origin().to_array());
    effects.source.frame(
        &game.projectiles,
        view_origin,
        direction,
        (game.scene.time, game.scene.intro.starfield()),
        !sim.world_running(),
        &sim.physics,
    );
    laps.mark("effects_projectiles");
    frame_quads::canister_visuals(&game, &mut effects, view_origin, !sim.world_running());
    let view = (view_origin.to_array(), direction);
    frame_quads::env_beams(&game, &mut effects, view);
    laps.mark("effects_beams");
    let drawn = crate::tick_blend::drawn_time(&game, blend.as_deref());
    let elapsed = if sim.world_running() {
        (drawn - effects.sun_time).max(0.) as f32
    } else {
        0.
    };
    effects.sun_time = drawn;
    let sprite_view = frame_quads::effect_view(&game, view);
    if frametime > 0. {
        let depth_view = (sprite_view.0, pvs.as_deref_mut());
        let moving = &mut effects.sun_depth.1;
        moving.refresh(&game, &sim, blend.as_deref(), poses.as_deref(), depth_view);
    }
    laps.mark("effects_sun_depth");
    let seen_sky =
        (sky.as_deref()).filter(|_| frame.as_ref().is_none_or(|f| f.budget.flat_sky.is_none()));
    let aspect = crate::video::frame_aspect(frame.as_deref());
    let fov = sim.world_camera_fov(sim.view_fov(game.inventory.view_fov(drawn)), aspect);
    frame_quads::env_sprites(
        &game,
        &mut effects,
        &sim.physics,
        sprite_view,
        (elapsed, frametime > 0.),
        seen_sky,
        (aspect, fov, sim.frame_size.map_or(0, |[_, h]| h)),
    );
    laps.mark("effects_sprites");
    frame_quads::steam_jets(&game, &mut effects, view);
    frame_quads::water_splashes(&game, &mut effects, view);
    laps.mark("effects_steam");
    frame_quads::map_effects(&game, &mut effects, &sim, view);
    laps.mark("effects_map");
    playing::particle_systems(&game, &sim, &mut effects, direction, seen_sky);
    laps.mark("effects_particles");
    frame_quads::of_the_sky(&game, &mut effects, view);
    frame_quads::stunstick_glows(&game, &mut effects, direction);
    effects.draws = effects.source.quads.len();
    let viewmodel = viewmodel_quads(&game, &mut effects, (&sim, drawn), aspect);
    effects.viewmodel_draws = viewmodel.len();
    laps.mark("effects_viewmodel");
    quads::present_layers(
        &mut commands,
        (&mut meshes, &mut buffers),
        &mut quad_draws,
        &mut effects,
        &viewmodel,
    );
    laps.mark("effects_quads");
    marks::present(
        &mut commands,
        &mut effects,
        (&game, &sim, blend.as_deref()),
        &mut meshes,
    );
    present_grenades(&mut commands, &mut effects, &game, &mut draws);
    present_stuck_bolts(&mut commands, &mut effects, &game);
    laps.mark("effects_marks");
}

fn present_grenades(
    commands: &mut Commands,
    effects: &mut Effects,
    game: &Gameplay,
    draws: &mut GrenadeDraws,
) {
    let dead: Vec<_> = effects
        .grenades
        .keys()
        .copied()
        .filter(|id| {
            !game
                .projectiles
                .active
                .iter()
                .any(|p| p.id == *id && p.kind != ProjectileKind::CombineBall)
        })
        .collect();
    for id in dead {
        if let Some(entities) = effects.grenades.remove(&id) {
            for entity in entities {
                commands.entity(entity).try_despawn();
            }
        }
    }
    effects.grenade_draws = 0;
    for grenade in game
        .projectiles
        .active
        .iter()
        .filter(|p| p.kind != ProjectileKind::CombineBall)
    {
        let transform = rendering::entity_transform(
            grenade.position,
            hl2_simulation::physics::angles(grenade.angles),
        );
        if !effects.grenades.contains_key(&grenade.id) {
            let entities = effects
                .grenade_meshes
                .get(grenade.model())
                .into_iter()
                .flatten()
                .map(|(mesh, material)| {
                    commands
                        .spawn((
                            crate::campaign::MapOwned,
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            transform,
                            GrenadeDraw { id: grenade.id },
                        ))
                        .id()
                })
                .collect();
            effects.grenades.insert(grenade.id, entities);
        }
        effects.grenade_draws += effects.grenades[&grenade.id].len();
        for entity in &effects.grenades[&grenade.id] {
            if let Ok((mut current, mut visible)) = draws.get_mut(*entity) {
                *current = transform;
                *visible = Visibility::Visible;
            } else if let Ok(mut cmd) = commands.get_entity(*entity) {
                cmd.insert(transform);
            }
        }
    }
}

fn present_stuck_bolts(commands: &mut Commands, effects: &mut Effects, game: &Gameplay) {
    // Stuck crossbow bolts (CCrossbowBolt left in the world): crossbow_bolt.mdl at the
    // recorded position/angles; the record cap drops the oldest instance.
    let live: std::collections::BTreeSet<u64> =
        game.projectiles.stuck_bolts.iter().map(|b| b.id).collect();
    let gone: Vec<u64> = effects
        .stuck
        .keys()
        .copied()
        .filter(|id| !live.contains(id))
        .collect();
    for id in gone {
        for entity in effects.stuck.remove(&id).unwrap_or_default() {
            if let Ok(mut cmd) = commands.get_entity(entity) {
                cmd.try_despawn();
            }
        }
    }
    for bolt in &game.projectiles.stuck_bolts {
        if effects.stuck.contains_key(&bolt.id) {
            continue;
        }
        let transform = rendering::entity_transform(
            bolt.position,
            hl2_simulation::physics::angles(bolt.angles),
        );
        let entities = effects
            .grenade_meshes
            .get(hl2_simulation::weapon_crossbow::BOLT_MODEL)
            .into_iter()
            .flatten()
            .map(|(mesh, material)| {
                commands
                    .spawn((
                        crate::campaign::MapOwned,
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        transform,
                        Visibility::Visible,
                    ))
                    .id()
            })
            .collect();
        effects.stuck.insert(bolt.id, entities);
    }
}

fn agrees(actual: &Transform, expected: &Transform) -> bool {
    actual.translation.distance(expected.translation) < 0.001
        && actual.rotation.dot(expected.rotation).abs() > 0.99999
        && actual.scale.distance(expected.scale) < 0.001
}
pub fn observe(
    mut effects: ResMut<Effects>,
    game: Res<Gameplay>,
    sim: Res<Simulation>,
    decals: Query<(&DecalDraw, &Transform, &Visibility)>,
    (grenades, blend): (
        Query<(&GrenadeDraw, &Transform)>,
        crate::tick_blend::Blend<'_>,
    ),
) {
    let mut mismatches = 0;
    for (draw, transform, visible) in &decals {
        let Some(mark) = game.impacts.marks.iter().find(|m| m.id == draw.id) else {
            mismatches += 1;
            continue;
        };
        let (expected, should_show) =
            game.scene
                .states
                .get(mark.entity)
                .map_or((Transform::IDENTITY, true), |s| {
                    let (p, r) =
                        crate::tick_blend::drawn_pose(&game, &sim, blend.as_deref(), mark.entity)
                            .unwrap_or((s.origin, s.rotation));
                    let mut t = rendering::entity_transform(p, r);
                    t.scale = Vec3::splat(mark.scale);
                    (t, !s.killed && s.visible)
                });
        mismatches += usize::from(
            !agrees(transform, &expected) || (*visible != Visibility::Hidden) != should_show,
        );
    }
    for (draw, transform) in &grenades {
        let Some(p) = game.projectiles.active.iter().find(|p| p.id == draw.id) else {
            mismatches += 1;
            continue;
        };
        let expected =
            rendering::entity_transform(p.position, hl2_simulation::physics::angles(p.angles));
        mismatches += usize::from(!agrees(transform, &expected));
    }
    effects.pose_mismatches = mismatches;
    effects.observed_decals = decals.iter().count();
    effects.observed_grenades = grenades.iter().count();
}

#[cfg(test)]
mod tests {
    use super::launch_beam_active;

    #[test]
    fn final_still_holds_the_turn_on_the_last_tick_only_while_settling() {
        use super::Effects;
        use crate::{CaptureControl, camera, gameplay::Gameplay, simulation::Simulation};
        use bevy::prelude::{App, Projection, Time, Transform, Update};

        let mut clock = Time::<()>::default();
        clock.advance_by(std::time::Duration::from_millis(15));
        let mut app = App::new();
        app.insert_resource(clock)
            .init_resource::<CaptureControl>()
            .insert_resource(Simulation::new(
                &Default::default(),
                glam::Vec3::ZERO,
                0.,
                0.,
                true,
                Vec::new(),
            ))
            .insert_resource(Gameplay::synthetic(Default::default()))
            .insert_resource(Effects::new(
                Default::default(),
                Default::default(),
                Vec::new(),
            ))
            .add_systems(Update, camera::present_player_view);
        let id = app
            .world_mut()
            .spawn((
                camera::ViewmodelCamera,
                Transform::IDENTITY,
                Projection::default(),
            ))
            .id();
        let pose = |app: &App| {
            let world = app.world();
            (
                *world.get::<Transform>(id).unwrap(),
                world.resource::<Effects>().viewmodel_camera,
            )
        };
        app.update();
        let before = pose(&app);
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.yaw = 0.75;
            sim.paused = true;
            sim.finished = true;
        }
        // The last real turn still moves the camera before Last starts the wait.
        app.update();
        let turned = pose(&app);
        assert_ne!(before, turned);
        for pending in [false, true, false, false, false, false, false] {
            assert!(
                !app.world_mut()
                    .resource_mut::<CaptureControl>()
                    .final_wait
                    .advance(pending)
            );
            app.update();
            assert_eq!(pose(&app), turned);
        }
        {
            let mut control = app.world_mut().resource_mut::<CaptureControl>();
            assert!(control.final_wait.advance(false));
            control.requested = true;
        }
        app.update();
        assert_ne!(pose(&app), turned, "the capture no longer holds the view");
    }

    #[test]
    fn launch_beam_requires_nonnegative_elapsed_time_within_window() {
        assert!(!launch_beam_active(0.0, 40.0));
        assert!(!launch_beam_active(39.99, 40.0));
        assert!(launch_beam_active(40.0, 40.0));
        assert!(launch_beam_active(40.05, 40.0));
        assert!(!launch_beam_active(40.1, 40.0));
    }
}
