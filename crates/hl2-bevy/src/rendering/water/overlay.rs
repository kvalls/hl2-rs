//! Water volumes select a fullscreen Refract material on the main camera only.
use crate::bloom::{self, fullscreen_pass as pass};
use bevy::{
    core_pipeline::{
        FullscreenShader,
        schedule::{Core3d, Core3dSystems},
        tonemapping::tonemapping,
    },
    prelude::{
        App, AssetServer, Assets, Commands, Component, Entity, Handle, Image, IntoScheduleConfigs,
        Local, Msaa, Query, Res, Resource, Shader, Vec4, World,
    },
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, PipelineCache, Sampler, SamplerBindingType, ShaderStages,
            ShaderType, TextureFormat, TextureSampleType, TextureViewId, UniformBuffer,
            binding_types::{sampler, texture_2d, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::GpuImage,
        view::{ExtractedView, ViewTarget},
    },
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Default, ShaderType)]
struct Params {
    warp: Vec4,
    tint: Vec4,
}
#[derive(Component, Clone, PartialEq, ExtractComponent)]
#[extract_app(bevy::render::RenderApp)]
pub(crate) struct Warp {
    normal: Handle<Image>,
    data: Params,
}
#[derive(Resource)]
pub(crate) struct Overlays(Vec<Warp>);
impl Overlays {
    pub(crate) fn at(&self, index: usize, time: f64) -> Option<Warp> {
        let mut view = self.0.get(index)?.clone();
        view.data.warp.x = (time * f64::from(view.data.warp.x)).fract() as f32;
        view.data.warp.y = (time * f64::from(view.data.warp.y)).fract() as f32;
        Some(view)
    }
}
pub(super) fn install(items: Vec<crate::assets::water::Overlay>, commands: &mut Commands) {
    commands.queue(move |world: &mut World| {
        if items.is_empty() {
            world.remove_resource::<Overlays>();
            return;
        }
        let mut images = world.resource_mut::<Assets<Image>>();
        let overlays = items
            .into_iter()
            .map(|item| {
                let n = item.normal;
                let normal = images.add(super::super::material::image(
                    n.width, n.height, n.rgba, true,
                ));
                let e = item.effect;
                let [x, y] = e.scroll;
                let [r, g, b] = item.tint;
                Warp {
                    normal,
                    data: Params {
                        warp: Vec4::new(x, y, e.amount, u8::from(e.blur) as f32),
                        tint: Vec4::new(r, g, b, 1.),
                    },
                }
            })
            .collect();
        world.insert_resource(Overlays(overlays));
    });
}

pub(super) struct Plugin;
impl bevy::app::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<Warp>::default());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .add_systems(RenderStartup, init)
                .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
                .add_systems(
                    Core3d,
                    draw.in_set(Core3dSystems::PostProcess)
                        .after(bloom::MotionBlurSet)
                        .before(bloom::BloomSet)
                        .before(tonemapping),
                );
        }
    }
}
#[derive(Resource)]
struct Layout {
    desc: BindGroupLayoutDescriptor,
    linear: Sampler,
    shader: Handle<Shader>,
}
fn init(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>) {
    let tex = || texture_2d(TextureSampleType::Float { filterable: true });
    let filter = || sampler(SamplerBindingType::Filtering);
    commands.insert_resource(Layout {
        desc: BindGroupLayoutDescriptor::new(
            "water_warp",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    tex(),
                    filter(),
                    tex(),
                    filter(),
                    uniform_buffer::<Params>(false),
                ),
            ),
        ),
        linear: pass::linear_sampler(&device),
        shader: assets.load("shaders/water_warp.wesl"),
    });
}

#[derive(Component, Clone)]
struct Ready {
    pipeline: CachedRenderPipelineId,
    groups: [(TextureViewId, BindGroup); 2],
    normal: TextureViewId,
}
#[derive(Default)]
struct State {
    buffer: UniformBuffer<Params>,
    ready: Option<Ready>,
}
type View<'a> = (
    Entity,
    &'a Warp,
    &'a ViewTarget,
    &'a ExtractedView,
    &'a Msaa,
);
fn prepare(
    mut commands: Commands,
    (layout, cache, vertex): (Res<Layout>, Res<PipelineCache>, Res<FullscreenShader>),
    (device, queue, images): (
        Res<RenderDevice>,
        Res<RenderQueue>,
        Res<RenderAssets<GpuImage>>,
    ),
    mut pipelines: Local<HashMap<(TextureFormat, u32), CachedRenderPipelineId>>,
    mut states: Local<HashMap<Entity, State>>,
    views: Query<View>,
) {
    states.retain(|id, _| {
        if views.contains(*id) {
            return true;
        }
        if let Ok(mut entity) = commands.get_entity(*id) {
            entity.remove::<Ready>();
        }
        false
    });
    for (id, warp, target, view, msaa) in &views {
        let Some(normal) = images.get(&warp.normal) else {
            commands.entity(id).remove::<Ready>();
            states.remove(&id);
            continue;
        };
        let key = (view.target_format, msaa.samples());
        let pipeline = *pipelines.entry(key).or_insert_with(|| {
            pass::queue_pipeline(
                &cache,
                &pass::Fullscreen {
                    label: "water_warp",
                    entry: "water_warp",
                    layout: &layout.desc,
                    vertex: &vertex,
                    shader: &layout.shader,
                },
                key,
            )
        });
        let state = states.entry(id).or_default();
        state.buffer.set(warp.data);
        state.buffer.write_buffer(&device, &queue);
        let sources = [target.main_texture_view(), target.main_texture_other_view()];
        if state.ready.as_ref().is_some_and(|r| {
            r.pipeline == pipeline
                && r.normal == normal.texture_view.id()
                && sources
                    .iter()
                    .all(|v| pass::group_of(&r.groups, v).is_some())
        }) {
            continue;
        }
        let Some(buffer) = state.buffer.binding() else {
            continue;
        };
        let bind_layout = cache.get_bind_group_layout(&layout.desc);
        let groups = sources.map(|source| {
            let entries = BindGroupEntries::sequential((
                source,
                &layout.linear,
                &normal.texture_view,
                &normal.sampler,
                buffer.clone(),
            ));
            (
                source.id(),
                device.create_bind_group(Some("water_warp"), &bind_layout, &entries),
            )
        });
        let ready = Ready {
            pipeline,
            groups,
            normal: normal.texture_view.id(),
        };
        commands.entity(id).insert(ready.clone());
        state.ready = Some(ready);
    }
}
fn draw(
    view: ViewQuery<(&ViewTarget, &Ready, &Warp)>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, ready, _) = view.into_inner();
    let Some(pipe) = cache.get_render_pipeline(ready.pipeline) else {
        return;
    };
    let Some(group) = pass::group_of(&ready.groups, target.main_texture_view()) else {
        return;
    };
    pass::draw(&mut ctx, "water_warp", target, (pipe, group));
}

#[test]
fn underwater_scroll_uses_absolute_scene_time() {
    let overlays = Overlays(vec![Warp {
        normal: Handle::default(),
        data: Params {
            warp: Vec4::new(0.25, 0.5, 0.04, 1.),
            ..Default::default()
        },
    }]);
    let at = |time| overlays.at(0, time).unwrap().data.warp;
    assert_eq!(at(5.), Vec4::new(0.25, 0.5, 0.04, 1.));
    assert_eq!(at(1.), at(5.));
    assert!(overlays.at(1, 5.).is_none());
}
