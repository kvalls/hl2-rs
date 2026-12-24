//! prop_physics_create (SDK props.cpp CC_Prop_Physics_Create -> CreatePhysicsProp) for any
//! installed model (DESIGN 14r part B). A model the map already loaded spawns at once;
//! another loads on a worker thread through the map's model loader (late precache: the
//! native engine loads it synchronously and hitches; ours appears a few frames later)
//! and is inserted when ready.
use crate::{
    assets::MaterialData,
    effects::{self, Effects},
    gameplay::Gameplay,
    rendering::{
        self, ModelCache, SourceMaterial,
        runtime_prebuilt::{
            BodyPrebuildContext, MaterialDefs, PrebuiltBodyDraw, install_prebuilt_prop_draws,
            prebuild_body_draws,
        },
    },
    simulation::Simulation,
    ui_host::Console,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use hl2_simulation::npc_probe::{Hull, NpcCollisionWorld, Query};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

struct PrebuiltProp {
    world: modkit_core::World,
    hull: (glam::Vec3, glam::Vec3),
    prebuilt_images: Vec<(String, Image)>,
    material_defs: BTreeMap<String, MaterialData>,
    prebuilt_gibs: BTreeMap<String, Vec<(String, Mesh)>>,
    draws: Option<Vec<PrebuiltBodyDraw>>,
}

type Slot = Arc<Mutex<Option<Result<PrebuiltProp, String>>>>;

/// The materials and textures already loaded, which a worker need not read again.
pub(crate) struct Known {
    sizes: [usize; 2],
    pub defs: BTreeMap<String, MaterialData>,
    pub def_names: BTreeSet<String>,
    pub textures: BTreeSet<String>,
}

/// The map's content for worker loads and the loads in flight (outcomes go to the
/// gameplay spawn log).
#[derive(Resource)]
pub struct RuntimeProps {
    vfs: Arc<source_assets::vpk::Vfs>,
    jobs: Vec<Job>,
    known: Option<Arc<Known>>,
}
pub(crate) struct Request {
    pub model: String,
    pub placement: ModelPlacement,
    pub pickup: Option<modkit_core::Entity>,
}

#[derive(Clone, Copy)]
pub(crate) enum ModelPlacement {
    Aim(glam::Vec3, glam::Vec3),
    At(glam::Vec3),
}

impl Gameplay {
    /// Queue a model entity from a supplied world position using the normal asset worker.
    pub fn queue_model_at(
        &mut self,
        entity: modkit_core::Entity,
        origin: glam::Vec3,
    ) -> Result<(), String> {
        self.queue_model(entity, ModelPlacement::At(origin))
    }

    pub(crate) fn queue_model(
        &mut self,
        entity: modkit_core::Entity,
        placement: ModelPlacement,
    ) -> Result<(), String> {
        let class = entity.class();
        let model = if class == "prop_physics" {
            entity.get("model").map(model_path)
        } else if source_assets::models::physical_pickup(class) {
            source_assets::models::supply_model(class)
                .map(str::to_owned)
                .or_else(|| self.weapons.get(class).map(|w| w.world_model.clone()))
                .filter(|model| !model.is_empty())
                .or_else(|| self.ai.weapon_model(class))
        } else {
            None
        };
        let model = model.ok_or_else(|| format!("Can't create {class}: no supported model"))?;
        self.pickup_requests.push(Request {
            model,
            placement,
            pickup: Some(entity),
        });
        Ok(())
    }
}

struct Job {
    request: Request,
    started: std::time::Instant,
    result: Slot,
}
impl RuntimeProps {
    /// The map's mounted content.
    pub fn vfs(&self) -> &Arc<source_assets::vpk::Vfs> {
        &self.vfs
    }
    pub fn new(vfs: Arc<source_assets::vpk::Vfs>) -> Self {
        Self {
            vfs,
            jobs: Vec::new(),
            known: None,
        }
    }

    pub(crate) fn has_pending(&self) -> bool {
        !self.jobs.is_empty()
    }
    pub(crate) fn known(&mut self, cache: &ModelCache) -> Arc<Known> {
        let sizes = [cache.definitions.len(), cache.textures.len()];
        if let Some(known) = self.known.as_ref().filter(|k| k.sizes == sizes) {
            return known.clone();
        }
        let known = Arc::new(Known {
            sizes,
            def_names: cache.definitions.keys().cloned().collect(),
            defs: cache.definitions.clone(),
            textures: cache.textures.keys().cloned().collect(),
        });
        self.known = Some(known.clone());
        known
    }
}

#[derive(SystemParam)]
pub struct HostState<'w> {
    game: ResMut<'w, Gameplay>,
    sim: ResMut<'w, Simulation>,
    console: ResMut<'w, Console>,
    texture_caps: Option<Res<'w, crate::TextureCaps>>,
}

#[derive(SystemParam)]
pub struct RenderAssets<'w> {
    cache: ResMut<'w, ModelCache>,
    effects: ResMut<'w, Effects>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<SourceMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    inverse_binds: ResMut<'w, Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
    baked: rendering::BakedLight<'w>,
}

fn prepare_prop_worker(
    vfs: &source_assets::vpk::Vfs,
    name: &str,
    class: &str,
    known: &Known,
    config: &hl2_ui::config::Config,
    allow_bc: bool,
) -> Result<PrebuiltProp, String> {
    let prepared = crate::assets::prepare_model_with_options(
        vfs,
        name,
        class,
        &known.def_names,
        config,
        allow_bc,
    )
    .map_err(|e| format!("{e:#}"))?;
    let filtering = config.video.texture_sampling().0;
    let (prebuilt_images, material_defs) =
        rendering::model_cache::prebuild_materials(prepared.materials, &known.textures, filtering);
    let prebuilt_gibs = effects::prebuild_models(prepared.gibs, &material_defs, &known.defs);
    let empty_faces = BTreeMap::new();
    let empty_eyes = BTreeMap::new();
    let draws = prepared.world.model_instances.first().map(|instance| {
        let asset_key = instance.asset_key();
        let rig_present = prepared
            .world
            .rigs
            .get(&asset_key)
            .is_some_and(|r| !r.bones.is_empty() && r.bones.len() < 256);
        prebuild_body_draws(
            &prepared.world,
            instance,
            0,
            &BodyPrebuildContext {
                defs: MaterialDefs {
                    primary: &material_defs,
                    secondary: Some(&known.defs),
                },
                faces: &empty_faces,
                eyes: &empty_eyes,
                cpu_skinning: false,
                split_faces: !rig_present,
            },
        )
    });
    Ok(PrebuiltProp {
        world: prepared.world,
        hull: prepared.hull,
        prebuilt_images,
        material_defs,
        prebuilt_gibs,
        draws,
    })
}

/// CC_Prop_Physics_Create's model name: "models/" + the argument, ".mdl" by default.
pub fn model_path(argument: &str) -> String {
    let name = argument.trim().replace('\\', "/").to_lowercase();
    let name = name.strip_prefix("models/").unwrap_or(&name);
    if name.ends_with(".mdl") {
        format!("models/{name}")
    } else {
        format!("models/{name}.mdl")
    }
}
/// A prop request's load: on a worker, unless a map prop_physics already brought the model in.
fn start_job(
    props: &mut RuntimeProps,
    host: &HostState<'_>,
    cache: &ModelCache,
    request: Request,
) -> Job {
    let slot: Slot = Arc::default();
    let key = format!("{}#0", request.model);
    if host.game.world.model_physics.contains_key(&key)
        || request
            .pickup
            .as_ref()
            .is_some_and(|e| e.class() != "prop_physics")
            && host.game.world.model_assets.contains_key(&key)
    {
        *slot.lock().expect("prop slot") = Some(Err(String::new()));
    } else {
        let vfs = props.vfs.clone();
        let known = props.known(cache);
        let config = host.console.source.config.clone();
        let allow_bc = host.texture_caps.as_deref().is_some_and(|c| c.bc);
        let name = request.model.clone();
        let class = request
            .pickup
            .as_ref()
            .map_or("prop_physics", |e| e.class())
            .to_owned();
        let out = slot.clone();
        if let Err(error) = crate::priority::spawn_background("hl2-prop-precache", move || {
            let result = prepare_prop_worker(&vfs, &name, &class, &known, &config, allow_bc);
            *out.lock().expect("prop slot") = Some(result);
        }) {
            *slot.lock().expect("prop slot") =
                Some(Err(format!("prop precache thread failed: {error}")));
        }
    }
    Job {
        request,
        started: std::time::Instant::now(),
        result: slot,
    }
}
fn queue_jobs(props: &mut RuntimeProps, host: &mut HostState<'_>, cache: &ModelCache) {
    let props_to_spawn = std::mem::take(&mut host.game.prop_requests)
        .into_iter()
        .map(|(model, eye, forward)| Request {
            model,
            placement: ModelPlacement::Aim(eye, forward),
            pickup: None,
        });
    for request in props_to_spawn.chain(std::mem::take(&mut host.game.pickup_requests)) {
        let job = start_job(props, host, cache, request);
        props.jobs.push(job);
    }
}

fn install_prop_job(
    commands: &mut Commands,
    host: &mut HostState<'_>,
    render: &mut RenderAssets<'_>,
    job: &Job,
    result: Result<PrebuiltProp, String>,
) {
    let load_ms = job.started.elapsed().as_secs_f64() * 1000.;
    let (hull, prebuilt_draws) = match result {
        Ok(prepared) => {
            render.cache.add_prebuilt_materials(
                &mut render.images,
                prepared.prebuilt_images,
                prepared.material_defs,
            );
            render.effects.add_prebuilt_models(
                prepared.prebuilt_gibs,
                &render.cache,
                &mut render.meshes,
                &mut render.materials,
            );
            host.game.merge_model(prepared.world);
            (Ok(Some(prepared.hull)), prepared.draws)
        }
        // Already loaded.
        Err(e) if e.is_empty() => (Ok(None), None),
        Err(e) => (
            Err(format!("Can't create {}: {e}", job.request.model)),
            None,
        ),
    };
    let started = std::time::Instant::now();
    let message = hull.and_then(|hull| create(&mut host.game, &mut host.sim, job, hull));
    let install_ms = started.elapsed().as_secs_f64() * 1000.;
    let message = match message {
        Ok(id) => {
            let world = host.game.world.clone();
            let (origin, rotation) = (
                host.game.scene.states[id].origin,
                host.game.scene.states[id].rotation,
            );
            let transform = rendering::entity_transform(origin, rotation);
            let draws = if let Some(prebuilt) = prebuilt_draws {
                install_prebuilt_prop_draws(
                    commands,
                    (
                        &mut render.meshes,
                        &mut render.materials,
                        &mut render.inverse_binds,
                    ),
                    &render.cache,
                    &world,
                    (id, transform),
                    prebuilt,
                )
            } else {
                rendering::build_model_draws(
                    commands,
                    (
                        &mut render.meshes,
                        &mut render.materials,
                        &mut render.inverse_binds,
                    ),
                    &render.cache,
                    &world,
                    id,
                    transform,
                    Default::default(),
                )
            };
            let class = world.entities[id].class();
            let body = host.sim.physics.entity_mass(id);
            let name = world.entities[id].get("targetname");
            host.game.spawn_log.push(serde_json::json!({
                "prop":job.request.model,"class":class,"name":name,"entity":id,"draws":draws,
                "load_ms":load_ms,"install_ms":install_ms,"origin":origin.to_array(),"mass":body
            }));
            format!(
                "Created {class} {} at {:.0} {:.0} {:.0} (entity {id}, {load_ms:.0} ms)",
                job.request.model, origin.x, origin.y, origin.z
            )
        }
        Err(e) => {
            host.game
                .spawn_log
                .push(serde_json::json!({"prop":job.request.model,"error":e,"load_ms":load_ms}));
            e
        }
    };
    host.console.source.log(message);
}

/// Queued requests start loading; finished loads are merged, placed and drawn (at most one new
/// model install per frame so burst spawns amortize smoothly).
pub fn poll(
    mut commands: Commands,
    mut props: ResMut<RuntimeProps>,
    mut host: HostState<'_>,
    mut render: RenderAssets<'_>,
) {
    queue_jobs(&mut props, &mut host, &render.cache);
    for id in std::mem::take(&mut host.game.model_draws) {
        let world = host.game.world.clone();
        let state = &host.game.scene.states[id];
        let transform = rendering::entity_transform(state.origin, state.rotation);
        let assets = (
            &mut *render.meshes,
            &mut *render.materials,
            &mut *render.inverse_binds,
        );
        let cache = &render.cache;
        // A runtime brush entity has no model instance: its brush model draws instead.
        if rendering::build_model_draws(
            &mut commands,
            assets,
            cache,
            &world,
            id,
            transform,
            Default::default(),
        ) == 0
        {
            let assets = (&mut *render.meshes, &mut *render.materials);
            let cache = (&**cache, &render.baked);
            rendering::build_brush_draws(&mut commands, assets, cache, &world, (id, transform));
        }
    }
    let mut pending = Vec::new();
    let mut installed_heavy = false;
    for job in std::mem::take(&mut props.jobs) {
        if installed_heavy {
            pending.push(job);
            continue;
        }
        let finished = match job.result.lock() {
            Ok(mut slot) => Ok(slot.take()),
            Err(_) => Err(()),
        };
        let result = match finished {
            Ok(Some(result)) => result,
            Ok(None) => {
                pending.push(job);
                continue;
            }
            Err(_) => Err("model loader stopped".into()),
        };
        installed_heavy = result.is_ok();
        install_prop_job(&mut commands, &mut host, &mut render, &job, result);
    }
    props.jobs = pending;
}
/// CreatePhysicsProp: the model needs a .phy; its studio hull sweeps from the eye along
/// the aim (MASK_NPCSOLID); no hit (or all solid) creates nothing; the prop goes 1 unit
/// off the hit surface at angles 0 with the command's keyvalues.
fn create(
    game: &mut Gameplay,
    sim: &mut Simulation,
    job: &Job,
    hull: Option<(glam::Vec3, glam::Vec3)>,
) -> Result<usize, String> {
    if let Some(entity) = job.request.pickup.clone() {
        if entity.class() == "prop_physics"
            && !game
                .world
                .model_physics
                .contains_key(&format!("{}#0", job.request.model))
        {
            return Err(format!(
                "Can't create {}: the model has no physics (.phy)",
                job.request.model
            ));
        }
        return create_model_entity(game, &mut sim.physics, &job.request, entity);
    }
    let key = format!("{}#0", job.request.model);
    if !game.world.model_physics.contains_key(&key) {
        return Err(format!(
            "Can't create {}: the model has no physics (.phy)",
            job.request.model
        ));
    }
    let (mins, maxs) = match hull {
        Some(hull) => hull,
        None => game
            .world
            .model_assets
            .get(&key)
            .map(|surfaces| {
                surfaces.iter().flat_map(|s| &s.vertices).fold(
                    (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
                    |(lo, hi), v| (lo.min(v.position), hi.max(v.position)),
                )
            })
            .ok_or("model missing")?,
    };
    let ModelPlacement::Aim(eye, forward) = job.request.placement else {
        return Err("Prop request has no aim placement".into());
    };
    let end = eye + forward * hl2_simulation::ai::spawn::MAX_TRACE_LENGTH;
    let trace = sim
        .physics
        .npc_trace_hull(eye, end, Hull { mins, maxs }, Query::default());
    if trace.trace.fraction >= 1. || trace.trace.all_solid {
        return Err(format!(
            "Can't create {}: no surface along the aim",
            job.request.model
        ));
    }
    let origin = eye + (end - eye) * trace.trace.fraction + trace.trace.normal;
    let id = game.world.entities.len();
    let entity = modkit_core::Entity {
        properties: [
            ("classname", "prop_physics".to_owned()),
            (
                "origin",
                format!("{:.10} {:.10} {:.10}", origin.x, origin.y, origin.z),
            ),
            ("angles", "0 0 0".to_owned()),
            ("model", job.request.model.clone()),
            ("fademindist", "-1".to_owned()),
            ("fademaxdist", "0".to_owned()),
            ("fadescale", "1".to_owned()),
            ("inertiaScale", "1.0".to_owned()),
            ("physdamagescale", "0.1".to_owned()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect(),
    };
    let instance = modkit_core::ModelInstance {
        model: job.request.model.clone(),
        origin,
        angles: glam::Vec3::ZERO,
        scale: 1.,
        kind: "prop_physics".into(),
        solid: true,
        solid_mode: None,
        entity: Some(id),
        ..Default::default()
    };
    game.insert_entity(entity, Some(instance), &mut sim.physics)
        .map_err(|e| format!("Can't create {}: {e}", job.request.model))
}

/// Install a loose model at its supplied origin or at the pickup aim ray's hit.
fn create_model_entity(
    game: &mut Gameplay,
    physics: &mut hl2_simulation::physics::Physics,
    request: &Request,
    mut entity: modkit_core::Entity,
) -> Result<usize, String> {
    let origin = match request.placement {
        ModelPlacement::At(origin) => origin,
        ModelPlacement::Aim(eye, forward) => {
            let hit = physics
                .impact_ray(eye, forward, hl2_simulation::ai::spawn::MAX_TRACE_LENGTH)
                .ok_or("No surface along the aim")?;
            hit.position + glam::Vec3::Z * 12.
        }
    };
    let angles = entity
        .get("angles")
        .and_then(modkit_core::parse_vec3)
        .unwrap_or_default();
    let instance = modkit_core::ModelInstance {
        model: request.model.clone(),
        origin,
        angles,
        scale: 1.,
        kind: entity.class().into(),
        solid: true,
        solid_mode: None,
        entity: Some(game.world.entities.len()),
        ..Default::default()
    };
    entity.properties.retain(|(key, _)| {
        !key.eq_ignore_ascii_case("origin") && !key.eq_ignore_ascii_case("model")
    });
    entity.properties.extend([
        (
            "origin".into(),
            format!("{} {} {}", origin.x, origin.y, origin.z),
        ),
        ("model".into(), request.model.clone()),
    ]);
    game.insert_entity(entity, Some(instance), physics)
}

#[cfg(test)]
mod tests {
    use super::model_path;
    #[test]
    fn prop_physics_create_names_models_like_the_sdk() {
        // "models/" + the argument, ".mdl" by default (Q_DefaultExtension).
        assert_eq!(
            model_path("props_c17/oildrum001"),
            "models/props_c17/oildrum001.mdl"
        );
        assert_eq!(
            model_path(r"Props_Junk\Watermelon01.mdl"),
            "models/props_junk/watermelon01.mdl"
        );
        assert_eq!(
            model_path("models/props_junk/popcan01a.mdl"),
            "models/props_junk/popcan01a.mdl"
        );
    }
}
