//! Compiles waiting pipelines on all cores just before Bevy compiles the same ones one after
//! another. Bevy cannot be handed a finished pipeline, but Metal then answers its request from
//! the system's shader cache; without that a pipeline takes about a tenth of a second, and a
//! map needs well over a hundred.
//!
//! wgpu is built without `std` here, so its error scopes are shared by all threads and unusable
//! in them: a variant that is not valid WGSL is reported as an uncaught rendering error.
use super::{on_threads, shaders, waiting};
use bevy::{
    asset::AssetId,
    platform::collections::HashMap,
    render::{
        render_resource::{
            BindGroupLayout, PipelineCache, PipelineCompilationOptions, PipelineDescriptor,
            PipelineLayoutDescriptor, RawFragmentState, RawRenderPipelineDescriptor,
            RawVertexBufferLayout, RawVertexState, RenderPipeline, RenderPipelineDescriptor,
            ShaderModule, ShaderModuleDescriptor, ShaderSource,
        },
        renderer::RenderDevice,
    },
    shader::{Shader, Source, ValidateShader},
};
use std::{
    borrow::Cow,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

type Shaders = HashMap<AssetId<Shader>, Shader>;
type Modules = HashMap<AssetId<Shader>, OnceLock<ShaderModule>>;

/// Compiles the waiting pipelines made only of `supplied` variants, on up to `threads` threads.
/// Keep the result until Bevy has compiled them too.
pub(super) fn compile(
    device: &RenderDevice,
    cache: &PipelineCache,
    supplied: &Shaders,
    threads: usize,
) -> Vec<RenderPipeline> {
    let mut modules = Modules::default();
    let mut jobs = Vec::new();
    for pipeline in waiting(cache) {
        let PipelineDescriptor::RenderPipelineDescriptor(descriptor) = &pipeline.descriptor else {
            continue;
        };
        if shaders(descriptor).all(|(s, _)| supplied.contains_key(&s.id())) {
            for (shader, _) in shaders(descriptor) {
                modules.entry(shader.id()).or_default();
            }
            let layouts: Vec<_> = descriptor
                .layout
                .iter()
                .map(|layout| cache.get_bind_group_layout(layout))
                .collect();
            jobs.push((&**descriptor, layouts));
        }
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some((descriptor, layouts)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let module = |id| modules[&id].get_or_init(|| shader_module(device, &supplied[&id]));
            done.push(pipeline(device, descriptor, layouts, module));
        }
        done
    };
    on_threads(threads.min(jobs.len()), work)
        .into_iter()
        .flatten()
        .collect()
}

/// As Bevy creates it, so that the generated Metal source is the same.
fn shader_module(device: &RenderDevice, shader: &Shader) -> ShaderModule {
    let Source::Wgsl(text) = &shader.source else {
        unreachable!("supplied variants are WGSL");
    };
    let descriptor = ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(Cow::Borrowed(text)),
    };
    match shader.validate_shader {
        ValidateShader::Enabled => device.create_and_validate_shader_module(descriptor),
        // SAFETY: this project's and Bevy's own shaders, which Bevy compiles the same way.
        ValidateShader::Disabled => unsafe { device.create_shader_module(descriptor) },
    }
}

fn pipeline<'a>(
    device: &RenderDevice,
    descriptor: &RenderPipelineDescriptor,
    layouts: &[BindGroupLayout],
    module: impl Fn(AssetId<Shader>) -> &'a ShaderModule,
) -> RenderPipeline {
    let layouts: Vec<_> = layouts.iter().map(|layout| Some(layout.value())).collect();
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &layouts,
        immediate_size: descriptor.immediate_size,
    });
    let vertex = &descriptor.vertex;
    let buffers: Vec<_> = vertex
        .buffers
        .iter()
        .map(|buffer| {
            Some(RawVertexBufferLayout {
                array_stride: buffer.array_stride,
                attributes: &buffer.attributes,
                step_mode: buffer.step_mode,
            })
        })
        .collect();
    let fragment = descriptor.fragment.as_ref();
    let vertex_constants = constants(&vertex.constants);
    let fragment_constants = fragment
        .map(|f| constants(&f.constants))
        .unwrap_or_default();
    let options = |constants| PipelineCompilationOptions {
        constants,
        zero_initialize_workgroup_memory: descriptor.zero_initialize_workgroup_memory,
    };
    device.create_render_pipeline(&RawRenderPipelineDescriptor {
        label: descriptor.label.as_deref(),
        layout: Some(&layout),
        vertex: RawVertexState {
            module: module(vertex.shader.id()),
            entry_point: vertex.entry_point.as_deref(),
            buffers: &buffers,
            compilation_options: options(&vertex_constants),
        },
        primitive: descriptor.primitive,
        depth_stencil: descriptor.depth_stencil.clone(),
        multisample: descriptor.multisample,
        fragment: fragment.map(|fragment| RawFragmentState {
            module: module(fragment.shader.id()),
            entry_point: fragment.entry_point.as_deref(),
            targets: &fragment.targets,
            compilation_options: options(&fragment_constants),
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn constants<'a>(constants: &'a [(Cow<'static, str>, f64)]) -> Vec<(&'a str, f64)> {
    constants
        .iter()
        .map(|(name, value)| (&**name, *value))
        .collect()
}
