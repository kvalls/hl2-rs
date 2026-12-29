//! Sprites and beams that add to the picture's display values.
//!
//! Source's Sprite shader reads and writes without sRGB (`$nosrgb`, sprite_dx9.cpp): its glows and
//! beams add to the values the screen shows and stop at white. Our targets convert in hardware and
//! blend in linear light, where the same quads are far too dim over anything lit. So they are drawn
//! after everything else of their view, against its depth, into a layer that holds display values,
//! and one fullscreen pass adds the layer to the frame. A view without such a quad in sight has
//! neither. Translucent things in front of a quad do not dim it.
use super::main_pass::DrawSplits;
use crate::bloom::fullscreen_pass::{self, Fullscreen, group_of};
use bevy::{
    camera::{MainPassResolutionOverride, Viewport},
    core_pipeline::{FullscreenShader, core_3d::Transparent3d},
    ecs::{
        entity::Entity,
        prelude::{Component, Query, Res, ResMut, Resource, World},
        schedule::IntoScheduleConfigs,
        system::{Commands, Local, SystemParam},
    },
    log::error,
    prelude::{App, AssetServer, Handle, Msaa, Plugin, Shader},
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        render_phase::ViewSortedRenderPhases,
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, LoadOp, Operations, PipelineCache, RenderPassColorAttachment,
            RenderPassDescriptor, ShaderStages, StoreOp, TextureDescriptor, TextureDimension,
            TextureFormat, TextureSampleType, TextureUsages, TextureView, TextureViewId,
            binding_types::texture_2d,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
};
use std::collections::HashMap;

/// Display values up to white, as the screen's own.
pub(crate) const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

pub(super) struct GammaLayerPlugin;
impl Plugin for GammaLayerPlugin {
    fn build(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init)
            .add_systems(Render, prepare.in_set(RenderSystems::Prepare));
    }
}

/// The pass that adds a layer to its frame.
#[derive(Resource)]
struct AddPass {
    layout: BindGroupLayoutDescriptor,
    fullscreen: FullscreenShader,
    shader: Handle<Shader>,
}

fn init(mut commands: Commands, fullscreen: Res<FullscreenShader>, assets: Res<AssetServer>) {
    let texels = || texture_2d(TextureSampleType::Float { filterable: false });
    commands.insert_resource(AddPass {
        layout: BindGroupLayoutDescriptor::new(
            "gamma_layer_layout",
            &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texels(), texels())),
        ),
        fullscreen: fullscreen.clone(),
        shader: assets.load("shaders/gamma_layer.wesl"),
    });
}

/// A view's layer of this frame, and what adds it to either of the view's main textures.
#[derive(Component)]
pub(super) struct GammaLayer {
    texture: CachedTexture,
    sampled: Option<CachedTexture>,
    pipeline: CachedRenderPipelineId,
    groups: [(TextureViewId, BindGroup); 2],
}

impl GammaLayer {
    /// Whether the layer kept from the last frame has these textures.
    fn is_of(&self, frame: &[&TextureView; 2], textures: &Textures) -> bool {
        let id = |texture: &CachedTexture| texture.default_view.id();
        id(&self.texture) == id(&textures.0)
            && self.sampled.as_ref().map(id) == textures.1.as_ref().map(id)
            && frame.iter().all(|v| group_of(&self.groups, v).is_some())
    }
}

/// The layer, and with several samples the one that is drawn to and resolved into it.
struct Textures(CachedTexture, Option<CachedTexture>);

fn textures(
    cache: &mut TextureCache,
    device: &RenderDevice,
    target: &ViewTarget,
    samples: u32,
) -> Textures {
    let mut get = |label, sample_count, usage| {
        let descriptor = TextureDescriptor {
            label: Some(label),
            size: target.main_texture().size(),
            mip_level_count: 1,
            sample_count,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
        };
        cache.get(device, descriptor)
    };
    let drawn = TextureUsages::RENDER_ATTACHMENT;
    Textures(
        get("gamma_layer", 1, drawn | TextureUsages::TEXTURE_BINDING),
        (samples > 1).then(|| get("gamma_layer_sampled", samples, drawn)),
    )
}

type Views<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static ExtractedView,
        &'static ViewTarget,
        &'static Msaa,
        Option<&'static GammaLayer>,
    ),
>;

/// Gives the views with such quads in sight their layer, and takes it from the others.
fn prepare(
    mut commands: Commands,
    (pass, cache, splits): (Res<AddPass>, Res<PipelineCache>, Res<DrawSplits>),
    (device, mut texture_cache): (Res<RenderDevice>, ResMut<TextureCache>),
    mut pipelines: Local<HashMap<(TextureFormat, u32), CachedRenderPipelineId>>,
    views: Views,
) {
    for (entity, view, target, msaa, known) in &views {
        if !splits.has_gamma(&view.retained_view_entity) {
            if known.is_some() {
                commands.entity(entity).remove::<GammaLayer>();
            }
            continue;
        }
        let textures = textures(&mut texture_cache, &device, target, msaa.samples());
        let frame = [target.main_texture_view(), target.main_texture_other_view()];
        let key = (view.target_format, msaa.samples());
        let pipeline = *pipelines.entry(key).or_insert_with(|| {
            let pass = Fullscreen {
                label: "add_gamma_layer",
                entry: "add_gamma_layer",
                layout: &pass.layout,
                vertex: &pass.fullscreen,
                shader: &pass.shader,
            };
            fullscreen_pass::queue_pipeline(&cache, &pass, key)
        });
        if known.is_some_and(|known| known.pipeline == pipeline && known.is_of(&frame, &textures)) {
            continue;
        }
        let layout = cache.get_bind_group_layout(&pass.layout);
        let groups = frame.map(|view| {
            let entries = BindGroupEntries::sequential((view, &textures.0.default_view));
            let label = Some("gamma_layer_bind_group");
            (
                view.id(),
                device.create_bind_group(label, &layout, &entries),
            )
        });
        commands.entity(entity).insert(GammaLayer {
            texture: textures.0,
            sampled: textures.1,
            pipeline,
            groups,
        });
    }
}

type LayerView<'w, 's> = ViewQuery<
    'w,
    's,
    (
        &'static ExtractedCamera,
        &'static ExtractedView,
        &'static ViewTarget,
        &'static ViewDepthStencilTexture,
        &'static GammaLayer,
        Option<&'static MainPassResolutionOverride>,
    ),
>;

#[derive(SystemParam)]
pub(super) struct Drawn<'w> {
    transparent: Res<'w, ViewSortedRenderPhases<Transparent3d>>,
    splits: Res<'w, DrawSplits>,
    pipelines: Res<'w, PipelineCache>,
}

/// Draws a view's quads into its layer, then adds the layer to the frame.
pub(super) fn draw(world: &World, view: LayerView, drawn: Drawn, mut ctx: RenderContext) {
    let view_entity = view.entity();
    let (camera, extracted, target, depth, layer, resolution) = view.into_inner();
    let key = &extracted.retained_view_entity;
    let (Some(phase), Some(pipeline), Some(group)) = (
        drawn.transparent.get(key),
        drawn.pipelines.get_render_pipeline(layer.pipeline),
        group_of(&layer.groups, target.main_texture_view()),
    ) else {
        return;
    };
    let split = drawn.splits.of(key);
    let quads = split.gamma..split.draws;
    if quads.is_empty() {
        return;
    }
    {
        let diagnostics = ctx.diagnostic_recorder();
        let diagnostics = diagnostics.as_deref();
        let resolved = &layer.texture.default_view;
        let (view, resolve_target, store) = match &layer.sampled {
            Some(sampled) => (&sampled.default_view, Some(&**resolved), StoreOp::Discard),
            None => (resolved, None, StoreOp::Store),
        };
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("gamma_layer"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target,
                ops: Operations {
                    load: LoadOp::Clear(Default::default()),
                    store,
                },
            })],
            depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let span = diagnostics.pass_span(&mut pass, "gamma_layer");
        if let Some(viewport) =
            Viewport::from_viewport_and_override(camera.viewport.as_ref(), resolution)
        {
            pass.set_camera_viewport(&viewport);
        }
        if let Err(err) = phase.render_range(&mut pass, world, view_entity, quads) {
            error!("Error encountered while rendering the gamma layer {err:?}");
        }
        span.end(&mut pass);
    }
    fullscreen_pass::draw(&mut ctx, "add_gamma_layer", target, (pipeline, group));
}
