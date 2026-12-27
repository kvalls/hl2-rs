//! Composes the shader variants of material pipelines on all cores (O49). Where Bevy compiles
//! pipelines on the render thread (macOS) it also composes each variant's WESL there, one after
//! another, and that was most of the time a loaded map waited behind its loading screen.
//!
//! `tag` ends a material's `specialize`: it names each stage's shader after the source shader
//! and the final definitions. Bevy does not know that name, so the pipeline waits. `supply`,
//! which runs just before Bevy works through its queue, composes every variant waited for in
//! parallel with Bevy's own `ShaderCache` and hands the plain WGSL over under that name. Bevy
//! then compiles the pipeline in the same frame as before.
mod ahead;

use bevy::{
    asset::{AssetEvent, AssetId, AssetIndex, Assets, Handle, uuid::Uuid},
    ecs::{
        message::MessageReader,
        schedule::IntoScheduleConfigs,
        system::{Res, ResMut},
    },
    platform::collections::{HashMap, HashSet},
    prelude::Resource,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_resource::{
            CachedPipeline, CachedPipelineState, PipelineCache, PipelineDescriptor, RenderPipeline,
            RenderPipelineDescriptor,
        },
        renderer::RenderDevice,
    },
    shader::{
        Shader, ShaderCache, ShaderCacheError, ShaderCacheSource, ShaderDefVal, ValidateShader,
    },
};
use std::{
    hash::{Hash, Hasher},
    sync::atomic::{AtomicUsize, Ordering},
};

/// Bevy compiles pipelines on background threads elsewhere; waiting for them here would add
/// stalls to play that it does not have.
const ENABLED: bool = cfg!(target_os = "macos");
/// The top 16 bits of a variant name's low half; the rest is the hash of its definitions.
const MARKER: u64 = 0x4c32;
const HASH_BITS: u32 = 48;

/// Names the shader of every stage of a finished material pipeline after its variant. Must be
/// the last step of `specialize`: later changes to the definitions would not be compiled.
pub(crate) fn tag(descriptor: &mut RenderPipelineDescriptor) {
    if ENABLED {
        tag_stages(descriptor);
    }
}

fn tag_stages(descriptor: &mut RenderPipelineDescriptor) {
    let vertex = &mut descriptor.vertex;
    tag_stage(&mut vertex.shader, &vertex.shader_defs);
    if let Some(fragment) = &mut descriptor.fragment {
        tag_stage(&mut fragment.shader, &fragment.shader_defs);
    }
}

fn tag_stage(shader: &mut Handle<Shader>, defs: &[ShaderDefVal]) {
    if let AssetId::Index { index, .. } = shader.id() {
        *shader = Handle::Uuid(variant_name(index, defs), Default::default());
    }
}

fn variant_name(index: AssetIndex, defs: &[ShaderDefVal]) -> Uuid {
    let mut hasher = std::hash::DefaultHasher::new();
    defs.hash(&mut hasher);
    let hash = hasher.finish() & ((1 << HASH_BITS) - 1);
    Uuid::from_u64_pair(index.to_bits(), MARKER << HASH_BITS | hash)
}

/// The shader `id` is a variant of, if it is the variant name for `defs`.
fn variant_source(id: AssetId<Shader>, defs: &[ShaderDefVal]) -> Option<AssetId<Shader>> {
    let AssetId::Uuid { uuid } = id else {
        return None;
    };
    let index = AssetIndex::from_bits(uuid.as_u64_pair().0);
    (variant_name(index, defs) == uuid).then(|| index.into())
}

/// A variant some waiting pipeline needs.
#[derive(Clone)]
struct Variant {
    name: AssetId<Shader>,
    source: AssetId<Shader>,
    defs: Vec<ShaderDefVal>,
}

fn shaders(
    descriptor: &RenderPipelineDescriptor,
) -> impl Iterator<Item = (&Handle<Shader>, &Vec<ShaderDefVal>)> {
    let vertex = &descriptor.vertex;
    let fragment = descriptor.fragment.as_ref();
    std::iter::once((&vertex.shader, &vertex.shader_defs))
        .chain(fragment.map(|f| (&f.shader, &f.shader_defs)))
}

fn variants(descriptor: &PipelineDescriptor) -> impl Iterator<Item = Variant> {
    let descriptor = match descriptor {
        PipelineDescriptor::RenderPipelineDescriptor(descriptor) => Some(descriptor),
        _ => None,
    };
    let stages = descriptor.into_iter().flat_map(|d| shaders(d));
    stages.filter_map(|(shader, defs)| {
        let name = shader.id();
        let source = variant_source(name, defs)?;
        Some(Variant {
            name,
            source,
            defs: defs.clone(),
        })
    })
}

/// The shader Bevy found missing when it last tried the pipeline.
fn missing(state: &CachedPipelineState) -> Option<AssetId<Shader>> {
    match state {
        CachedPipelineState::Err(ShaderCacheError::ShaderNotLoaded(id)) => Some(*id),
        _ => None,
    }
}

/// Whether a pipeline may lack a variant. Bevy queues one that found a shader missing again on
/// its next pass and tries it on the one after, so both states wait.
fn unfinished(state: &CachedPipelineState) -> bool {
    matches!(state, CachedPipelineState::Queued) || missing(state).is_some()
}

fn waiting(cache: &PipelineCache) -> impl Iterator<Item = &CachedPipeline> {
    let waiting: HashSet<_> = cache.waiting_pipelines().collect();
    let count = if waiting.is_empty() { 0 } else { usize::MAX };
    (cache.pipelines().enumerate().take(count))
        .filter(move |(id, pipeline)| waiting.contains(id) && unfinished(&pipeline.state))
        .map(|(_, pipeline)| pipeline)
}

/// The shader sources as Bevy's own cache holds them, and the variants it was handed.
#[derive(Resource, Default)]
pub(crate) struct Sources {
    shaders: HashMap<AssetId<Shader>, Shader>,
    supplied: HashMap<AssetId<Shader>, Shader>,
    /// Variants whose imports were not loaded yet; tried again once another shader arrives.
    blocked: HashSet<AssetId<Shader>>,
    /// Variants that do not compose; Bevy was handed a text it refuses.
    broken: HashSet<AssetId<Shader>>,
    /// A shader was edited while running. Its text may be invalid, which only Bevy's own pass
    /// can report without ending the game (see `ahead`).
    edited: bool,
    /// The pipelines compiled ahead for Bevy's pass of this frame.
    compiled: Vec<RenderPipeline>,
}

impl Sources {
    /// The path of the shader a variant was made from.
    pub(crate) fn path(&self, variant: AssetId<Shader>) -> Option<&str> {
        self.supplied.get(&variant)?.path.split('#').next()
    }

    fn insert(&mut self, id: AssetId<Shader>, shader: &Shader, globals: &[ShaderDefVal]) {
        let mut shader = shader.clone();
        shader.shader_defs.splice(0..0, globals.iter().cloned());
        // Strong handles: only the asset itself may keep its imports loaded.
        shader.file_dependencies.clear();
        self.shaders.insert(id, shader);
        self.blocked.clear();
    }

    /// The variants waiting pipelines need and Bevy lacks, each once.
    fn wanted(&mut self, cache: &PipelineCache) -> Vec<Variant> {
        let mut wanted = HashMap::new();
        for pipeline in waiting(cache) {
            for variant in variants(&pipeline.descriptor) {
                if missing(&pipeline.state) == Some(variant.name) {
                    // Bevy asks again only after starting a new cache (a recovered device).
                    if self.supplied.contains_key(&variant.name) {
                        self.supplied.clear();
                    }
                }
                wanted.insert(variant.name, variant);
            }
        }
        wanted
            .into_values()
            .filter(|v| !self.supplied.contains_key(&v.name) && !self.blocked.contains(&v.name))
            .filter(|v| !self.broken.contains(&v.name))
            .filter(|v| self.shaders.contains_key(&v.source))
            .collect()
    }
}

/// The definitions Bevy's `PipelineCache` puts before every shader's own.
fn global_defs(device: &RenderDevice) -> Vec<ShaderDefVal> {
    let bindings = device.limits().max_storage_buffers_per_shader_stage;
    let name = "AVAILABLE_STORAGE_BUFFER_BINDINGS";
    vec![
        ShaderDefVal::UInt(name.into(), bindings),
        ShaderDefVal::Bool(format!("{name}__GE_3").into(), bindings >= 3),
        ShaderDefVal::Bool(format!("{name}__GE_6").into(), bindings >= 6),
    ]
}

fn extract(
    mut sources: ResMut<Sources>,
    mut cache: ResMut<PipelineCache>,
    device: Res<RenderDevice>,
    shaders: Extract<Res<Assets<Shader>>>,
    mut events: Extract<MessageReader<AssetEvent<Shader>>>,
) {
    if sources.shaders.is_empty() {
        let globals = global_defs(&device);
        for (id, shader) in shaders.iter() {
            sources.insert(id, shader, &globals);
        }
        events.clear();
        return;
    }
    for event in events.read() {
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = event else {
            if let AssetEvent::Removed { id } = event {
                sources.shaders.remove(id);
            }
            continue;
        };
        let Some(shader) = shaders.get(*id) else {
            continue;
        };
        sources.insert(*id, shader, &global_defs(&device));
        if matches!(event, AssetEvent::Modified { .. }) {
            // An edited shader may be in any variant: compose them all again.
            sources.edited = true;
            let supplied = std::mem::take(&mut sources.supplied).into_keys();
            for name in supplied.chain(std::mem::take(&mut sources.broken)) {
                cache.remove_shader(name);
            }
        }
    }
}

/// Runs just before Bevy's own pass over its pipeline queue.
fn supply(
    mut sources: ResMut<Sources>,
    mut cache: ResMut<PipelineCache>,
    device: Res<RenderDevice>,
) {
    // Bevy compiled the last batch by now.
    sources.compiled.clear();
    // Finds out which variants the pipelines queued this frame lack.
    cache.process_queue();
    let wanted = sources.wanted(&cache);
    if wanted.is_empty() {
        return;
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut new = Vec::new();
    for (variant, text) in compose_all(&sources.shaders, wanted, threads) {
        let source = &sources.shaders[&variant.source];
        let wgsl = match text {
            Ok(wgsl) => wgsl,
            Err(ShaderCacheError::ProcessShaderError(error)) => {
                bevy::log::error!("failed to compose {}:\n{error}", source.path);
                // Not WGSL: Bevy gives the pipeline up instead of waiting for it for ever.
                let broken = Shader::from_wgsl("composition failed", source.path.clone());
                cache.set_shader(variant.name, broken);
                sources.broken.insert(variant.name);
                continue;
            }
            Err(_) => {
                sources.blocked.insert(variant.name);
                continue;
            }
        };
        let mut shader = Shader::from_wgsl(wgsl, format!("{}#{}", source.path, variant.name));
        shader.validate_shader = source.validate_shader.clone();
        sources.supplied.insert(variant.name, shader.clone());
        new.push((variant.name, shader));
    }
    if !sources.edited {
        sources.compiled = ahead::compile(&device, &cache, &sources.supplied, threads);
    }
    for (name, shader) in new {
        cache.set_shader(name, shader);
    }
    // Queues again what was waiting for them; Bevy's own pass follows and compiles it.
    cache.process_queue();
}

/// The results of `work` run on `count` threads at once.
fn on_threads<R: Send>(count: usize, work: impl Fn() -> R + Sync) -> Vec<R> {
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..count).map(|_| scope.spawn(&work)).collect();
        threads
            .into_iter()
            .map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

type Composed = (Variant, Result<String, ShaderCacheError>);

/// Composes `wanted` on up to `threads` threads, each with a `ShaderCache` of its own.
fn compose_all(
    sources: &HashMap<AssetId<Shader>, Shader>,
    wanted: Vec<Variant>,
    threads: usize,
) -> Vec<Composed> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut composer = ShaderCache::new((), composed_text);
        for (id, shader) in sources {
            composer.set_shader(*id, shader.clone());
        }
        let mut done = Vec::new();
        while let Some(variant) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
            let text = composer
                .get(0, variant.source, &variant.defs)
                .map(|text| text.to_string());
            done.push((variant.clone(), text));
        }
        done
    };
    on_threads(threads.min(wanted.len()), work)
        .into_iter()
        .flatten()
        .collect()
}

fn composed_text(
    _: &(),
    source: ShaderCacheSource,
    _: &ValidateShader,
) -> Result<String, ShaderCacheError> {
    match source {
        ShaderCacheSource::Wgsl(text) => Ok(text),
        ShaderCacheSource::SpirV(_) => Err(ShaderCacheError::ProcessShaderError(
            "material shaders are WESL".into(),
        )),
    }
}

pub(crate) struct ShaderVariantsPlugin;
impl bevy::app::Plugin for ShaderVariantsPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        if !ENABLED {
            return;
        }
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .init_resource::<Sources>()
                .add_systems(ExtractSchedule, extract)
                .add_systems(
                    Render,
                    supply
                        .after(RenderSystems::Prepare)
                        .before(RenderSystems::Render),
                );
        }
    }
}

#[cfg(test)]
mod tests;
