//! One render pass for a 3D camera's opaque, alpha-mask, skybox and transparent draws (O1).
//! Bevy's `Core3d` encodes `main_opaque_pass_3d` and `main_transparent_pass_3d` as two render
//! passes, so every camera stores its multisampled colour and depth to memory after the opaque
//! draws and loads them again for the transparent ones. At 4x MSAA in Retina that round trip cost
//! about as much as the viewmodel camera's own drawing. Water refraction keeps a pass boundary so the scene copy
//! contains the opaque draws.
use bevy::{
    app::{App, Plugin},
    camera::{MainPassResolutionOverride, Viewport},
    core_pipeline::{
        core_3d::{
            AlphaMask3d, Opaque3d, Transparent3d, main_opaque_pass_3d, main_transparent_pass_3d,
        },
        schedule::{Core3d, Core3dSystems},
        skybox::{SkyboxBindGroup, SkyboxPipelineId},
    },
    ecs::{
        prelude::{Component, Query, Resource, World},
        schedule::{IntoScheduleConfigs, ScheduleCleanupPolicy},
        system::{Local, Res, ResMut, SystemParam},
    },
    log::error,
    pbr::{PreparedMaterial, RenderMaterialInstances, Transmissive3d, main_transmissive_pass_3d},
    render::{
        Render, RenderApp, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        erased_render_asset::ErasedRenderAssets,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases, sort_phase_system},
        render_resource::{PipelineCache, RenderPassDescriptor, StoreOp},
        renderer::{RenderContext, ViewQuery},
        sync_world::MainEntity,
        view::{
            ExtractedView, RetainedViewEntity, ViewDepthStencilTexture, ViewTarget,
            ViewUniformOffset,
        },
    },
};

/// How a draw contributes to the refraction copy.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) enum RefractionOrder {
    SurfaceOverlay,
    BlendedSurface,
    Glass,
}

/// The world-space point a translucent draw sorts by when its mesh cannot say: effect quad
/// batches draw a shared template mesh (positions live in a storage buffer), so Bevy's
/// mesh-centre sort puts every beam and sprite at the world origin.
#[derive(Component, Clone, Copy, Default, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct SortCenter(pub bevy::math::Vec3);

/// What a translucent draw goes with, in drawing order: the world, the others, or the gamma layer
/// (`gamma_layer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Overlay,
    Ordinary,
    Gamma,
}

/// Where a view's sorted translucent draws part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Split {
    /// How many draw with the world, ahead of the refraction copy.
    overlays: usize,
    /// Where the quads of the gamma layer begin.
    pub(super) gamma: usize,
    pub(super) draws: usize,
}

impl Split {
    /// The split of draws in this order, and whether they lie part by part already.
    fn of(parts: impl Iterator<Item = Part>) -> (Self, bool) {
        let (mut split, mut last, mut sorted) = (Self::default(), Part::Overlay, true);
        for part in parts {
            split.overlays += usize::from(part == Part::Overlay);
            split.gamma += usize::from(part != Part::Gamma);
            split.draws += 1;
            sorted &= last <= part;
            last = part;
        }
        (split, sorted)
    }
}

#[derive(Resource, Default)]
pub(super) struct DrawSplits(std::collections::HashMap<RetainedViewEntity, Split>);

impl DrawSplits {
    /// A view's split; one without translucent draws has an empty one.
    pub(super) fn of(&self, view: &RetainedViewEntity) -> Split {
        self.0.get(view).copied().unwrap_or_default()
    }
    pub(super) fn has_gamma(&self, view: &RetainedViewEntity) -> bool {
        let split = self.of(view);
        split.gamma < split.draws
    }
}

pub struct MainPassPlugin;

impl Plugin for MainPassPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            ExtractComponentPlugin::<RefractionOrder>::default(),
            ExtractComponentPlugin::<SortCenter>::default(),
            super::gamma_layer::GammaLayerPlugin,
        ));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app.init_resource::<DrawSplits>().add_systems(
            Render,
            sort_refraction_background
                .after(sort_phase_system::<Transparent3d>)
                .after(sort_phase_system::<Transmissive3d>)
                .in_set(RenderSystems::PhaseSort),
        );
        for removed in [
            render_app.remove_systems_in_set(
                Core3d,
                main_opaque_pass_3d,
                ScheduleCleanupPolicy::RemoveSystemsOnly,
            ),
            render_app.remove_systems_in_set(
                Core3d,
                main_transparent_pass_3d,
                ScheduleCleanupPolicy::RemoveSystemsOnly,
            ),
        ] {
            debug_assert_eq!(removed.ok(), Some(1), "Bevy's main 3D pass systems");
        }
        render_app.add_systems(
            Core3d,
            (
                main_pass_3d.before(main_transmissive_pass_3d),
                water_transparent_pass.after(main_transmissive_pass_3d),
                super::gamma_layer::draw.after(water_transparent_pass),
            )
                .in_set(Core3dSystems::MainPass),
        );
    }
}

#[derive(SystemParam)]
struct MainPhases<'w> {
    opaque: Res<'w, ViewBinnedRenderPhases<Opaque3d>>,
    alpha_mask: Res<'w, ViewBinnedRenderPhases<AlphaMask3d>>,
    transparent: Res<'w, ViewSortedRenderPhases<Transparent3d>>,
    transmissive: Res<'w, ViewSortedRenderPhases<Transmissive3d>>,
    pipelines: Res<'w, PipelineCache>,
    splits: Res<'w, DrawSplits>,
}

/// Whether a translucent draw goes ahead of the others: surface overlays always, blended
/// surfaces only when they lie behind glass in view (`distance` is the phase's sort key, which
/// grows toward the camera).
fn draws_early(order: Option<RefractionOrder>, distance: f32, glass: Option<f32>) -> bool {
    match order {
        Some(RefractionOrder::SurfaceOverlay) => true,
        Some(RefractionOrder::BlendedSurface) => glass.is_some_and(|z| distance < z),
        _ => false,
    }
}

type EntityMap<T> = bevy::platform::collections::HashMap<MainEntity, T>;

#[derive(SystemParam)]
struct SortInputs<'w, 's> {
    order: Query<'w, 's, (&'static MainEntity, &'static RefractionOrder)>,
    centers: Query<'w, 's, (&'static MainEntity, &'static SortCenter)>,
    views: Query<'w, 's, &'static ExtractedView>,
    instances: Res<'w, RenderMaterialInstances>,
    materials: Res<'w, ErasedRenderAssets<PreparedMaterial>>,
}

/// Draws with a [`SortCenter`] take its view depth, then the phase is sorted back to front again.
fn resort_by_centers(
    phase: &mut bevy::render::render_phase::SortedRenderPhase<Transparent3d>,
    view: Option<&ExtractedView>,
    centers: &EntityMap<bevy::math::Vec3>,
) {
    let Some(view) = view.filter(|_| !centers.is_empty()) else {
        return;
    };
    let rangefinder = view.rangefinder3d();
    let mut moved = false;
    for item in phase.items.values_mut() {
        if let Some(center) = centers.get(&item.entity.1) {
            item.distance = rangefinder.distance(center);
            moved = true;
        }
    }
    if moved {
        phase.sort();
    }
}

/// Surface overlays (map decals and overlays, projected shadows) draw with the world, before
/// every other translucent draw, as in Source: sorted by mesh origin they could land after a
/// nearer beam or sprite and cover it. With glass in view, blended surfaces behind it also move
/// ahead of the refraction copy. Effect quads first take their real depth ([`SortCenter`]). Those of
/// the gamma layer go last.
fn sort_refraction_background(
    transmissive: Res<ViewSortedRenderPhases<Transmissive3d>>,
    mut transparent: ResMut<ViewSortedRenderPhases<Transparent3d>>,
    SortInputs {
        order,
        centers,
        views,
        instances,
        materials,
    }: SortInputs,
    (mut order_by_entity, mut center_by_entity): (
        Local<EntityMap<RefractionOrder>>,
        Local<EntityMap<bevy::math::Vec3>>,
    ),
    mut splits: ResMut<DrawSplits>,
) {
    splits.0.clear();
    // Material phase items identify their mesh by its main-world entity.
    order_by_entity.clear();
    order_by_entity.extend(order.iter().map(|(&entity, &order)| (entity, order)));
    center_by_entity.clear();
    center_by_entity.extend(centers.iter().map(|(&entity, center)| (entity, center.0)));
    for (view, transparent) in transparent.0.iter_mut() {
        if transparent.items.is_empty() {
            continue;
        }
        let extracted = views.iter().find(|v| v.retained_view_entity == *view);
        resort_by_centers(transparent, extracted, &center_by_entity);
        let glass_depth = transmissive.get(view).and_then(|phase| {
            phase.items.values().find_map(|item| {
                matches!(
                    order_by_entity.get(&item.entity.1),
                    Some(RefractionOrder::Glass)
                )
                .then_some(item.distance)
            })
        });
        let part = |item: &Transparent3d| {
            let mesh = item.entity.1;
            let order = order_by_entity.get(&mesh).copied();
            if draws_early(order, item.distance, glass_depth) {
                Part::Overlay
            } else if crate::effects::adds_in_gamma(mesh, &instances, &materials) {
                Part::Gamma
            } else {
                Part::Ordinary
            }
        };
        let (split, sorted) = Split::of(transparent.items.values().map(part));
        if !sorted {
            // Keeps the back-to-front order within each part, including coplanar decals.
            transparent.items.sort_by_cached_key(|_, item| part(item));
        }
        splits.0.insert(*view, split);
    }
}

type MainView<'w, 's> = ViewQuery<
    'w,
    's,
    (
        &'static ExtractedCamera,
        &'static ExtractedView,
        &'static ViewTarget,
        &'static ViewDepthStencilTexture,
        Option<&'static SkyboxPipelineId>,
        Option<&'static SkyboxBindGroup>,
        &'static ViewUniformOffset,
        Option<&'static MainPassResolutionOverride>,
    ),
>;

fn main_pass_3d(world: &World, view: MainView, phases: MainPhases, ctx: RenderContext) {
    draw_main(world, view, phases, ctx, false);
}

fn water_transparent_pass(world: &World, view: MainView, phases: MainPhases, ctx: RenderContext) {
    draw_main(world, view, phases, ctx, true);
}

fn draw_main(
    world: &World,
    view: MainView,
    phases: MainPhases,
    mut ctx: RenderContext,
    delayed_transparent: bool,
) {
    let view_entity = view.entity();
    let (camera, extracted_view, target, depth, skybox, skybox_group, uniform, resolution) =
        view.into_inner();
    let key = &extracted_view.retained_view_entity;
    let (Some(opaque), Some(alpha_mask)) = (phases.opaque.get(key), phases.alpha_mask.get(key))
    else {
        return;
    };
    let has_transmission = phases
        .transmissive
        .get(key)
        .is_some_and(|p| !p.items.is_empty());
    let transparent = phases.transparent.get(key).filter(|p| !p.items.is_empty());
    let split = phases.splits.of(key);
    if delayed_transparent && (!has_transmission || split.overlays == split.gamma) {
        return;
    }
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let color_attachments = [Some(target.get_color_attachment())];
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("main_pass_3d"),
        color_attachments: &color_attachments,
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = diagnostics.pass_span(&mut pass, "main_pass_3d");
    if let Some(viewport) =
        Viewport::from_viewport_and_override(camera.viewport.as_ref(), resolution)
    {
        pass.set_camera_viewport(&viewport);
    }
    if !delayed_transparent
        && !opaque.is_empty()
        && let Err(err) = opaque.render(&mut pass, world, view_entity)
    {
        error!("Error encountered while rendering the opaque phase {err:?}");
    }
    if !delayed_transparent
        && !alpha_mask.is_empty()
        && let Err(err) = alpha_mask.render(&mut pass, world, view_entity)
    {
        error!("Error encountered while rendering the alpha mask phase {err:?}");
    }
    if !delayed_transparent
        && let (Some(skybox), Some(SkyboxBindGroup(group))) = (skybox, skybox_group)
        && let Some(pipeline) = phases.pipelines.get_render_pipeline(skybox.0)
    {
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &group.0, &[uniform.offset, group.1]);
        pass.draw(0..3, 0..1);
    }
    if let Some(transparent) = transparent {
        let range = if delayed_transparent {
            split.overlays..split.gamma
        } else if has_transmission {
            0..split.overlays
        } else {
            0..split.gamma
        };
        if !range.is_empty()
            && let Err(err) = transparent.render_range(&mut pass, world, view_entity, range)
        {
            error!("Error encountered while rendering the transparent phase {err:?}");
        }
    }
    span.end(&mut pass);
}

#[cfg(test)]
mod tests {
    use super::{Part, RefractionOrder, Split, draws_early};

    #[test]
    fn a_views_draws_part_into_overlays_the_others_and_the_gamma_layer() {
        use Part::{Gamma, Ordinary, Overlay};
        let of = |parts: &[Part]| {
            let (split, sorted) = Split::of(parts.iter().copied());
            ((split.overlays, split.gamma, split.draws), sorted)
        };
        assert_eq!(of(&[]), ((0, 0, 0), true));
        assert_eq!(of(&[Overlay, Ordinary, Ordinary]), ((1, 3, 3), true));
        assert_eq!(of(&[Overlay, Ordinary, Gamma]), ((1, 2, 3), true));
        assert_eq!(of(&[Gamma, Ordinary, Overlay, Gamma]), ((1, 2, 4), false));
    }

    #[test]
    fn surface_overlays_draw_early_without_glass() {
        // A map decal must not draw after a nearer lamp beam and cover its glow.
        assert!(draws_early(Some(RefractionOrder::SurfaceOverlay), 5., None));
        assert!(draws_early(
            Some(RefractionOrder::SurfaceOverlay),
            5.,
            Some(1.)
        ));
    }

    #[test]
    fn blended_surfaces_draw_early_only_behind_glass() {
        assert!(!draws_early(
            Some(RefractionOrder::BlendedSurface),
            1.,
            None
        ));
        assert!(draws_early(
            Some(RefractionOrder::BlendedSurface),
            1.,
            Some(2.)
        ));
        assert!(!draws_early(
            Some(RefractionOrder::BlendedSurface),
            3.,
            Some(2.)
        ));
        assert!(!draws_early(Some(RefractionOrder::Glass), 1., Some(2.)));
        assert!(!draws_early(None, 1., Some(2.)));
    }
}
