//! O53: render-state switch counts for the main 3D pass (diagnostics only).
//!
//! Installed with `--profile`, so ordinary play pays nothing. The counts per
//! frame say whether batching or material reuse could cut CPU and driver cost:
//! draws far above material groups means batching would help, material
//! switches close to draws means sorting by material would.
use std::sync::{Arc, Mutex, MutexGuard};

use crate::performance::Performance;

use bevy::{
    app::App,
    asset::{AssetId, UntypedAssetId},
    core_pipeline::{
        core_3d::{AlphaMask3d, Opaque3d, Opaque3dBatchSetKey, Transparent3d},
        prepass::OpaqueNoLightmap3dBatchSetKey,
        schedule::{Core3d, Core3dSystems},
    },
    ecs::{
        prelude::Resource,
        schedule::IntoScheduleConfigs,
        system::{Res, SystemParam},
    },
    mesh::Mesh,
    pbr::{RenderMaterialInstances, RenderMeshInstances, Transmissive3d},
    render::{
        Render, RenderApp, RenderSystems,
        render_phase::{
            BinnedPhaseItem, BinnedRenderPhase, SortedPhaseItem, SortedRenderPhase,
            ViewBinnedRenderPhases, ViewSortedRenderPhases,
        },
        render_resource::CachedRenderPipelineId,
        renderer::ViewQuery,
        view::ExtractedView,
    },
};

/// One frame's counts, summed over every view drawn that frame.
#[derive(Clone, Copy, Default)]
struct Counts {
    views: u64,
    binned_batch_sets: u64,
    binned_bins: u64,
    binned_pipeline_switches: u64,
    binned_material_switches: u64,
    sorted_items: u64,
    sorted_draws: u64,
    sorted_pipeline_switches: u64,
    sorted_material_switches: u64,
    sorted_mesh_switches: u64,
}

impl Counts {
    fn merge(&mut self, other: &Counts) {
        self.views += other.views;
        self.binned_batch_sets += other.binned_batch_sets;
        self.binned_bins += other.binned_bins;
        self.binned_pipeline_switches += other.binned_pipeline_switches;
        self.binned_material_switches += other.binned_material_switches;
        self.sorted_items += other.sorted_items;
        self.sorted_draws += other.sorted_draws;
        self.sorted_pipeline_switches += other.sorted_pipeline_switches;
        self.sorted_material_switches += other.sorted_material_switches;
        self.sorted_mesh_switches += other.sorted_mesh_switches;
    }
}

/// Counts changes between adjacent queued state IDs. The driver can skip
/// draws, and a material ID need not identify a unique GPU bind group.
struct SwitchStream<K> {
    previous: Option<K>,
    switches: u64,
}

impl<K> Default for SwitchStream<K> {
    fn default() -> Self {
        Self {
            previous: None,
            switches: 0,
        }
    }
}

impl<K: Copy + PartialEq> SwitchStream<K> {
    fn record(&mut self, key: K) {
        if self.previous.is_some_and(|previous| previous != key) {
            self.switches += 1;
        }
        self.previous = Some(key);
    }
}

/// What a binned phase's batch set key says about the state it binds.
trait BatchKey {
    fn pipeline(&self) -> CachedRenderPipelineId;
    fn material_group(&self) -> Option<u32>;
}

impl BatchKey for Opaque3dBatchSetKey {
    fn pipeline(&self) -> CachedRenderPipelineId {
        self.pipeline
    }

    fn material_group(&self) -> Option<u32> {
        self.material_bind_group_index
    }
}

impl BatchKey for OpaqueNoLightmap3dBatchSetKey {
    fn pipeline(&self) -> CachedRenderPipelineId {
        self.pipeline
    }

    fn material_group(&self) -> Option<u32> {
        self.material_bind_group_index
    }
}

/// The state bound in binned draw order, one entry per batch set.
#[derive(Default)]
struct BatchStream {
    pipeline: SwitchStream<CachedRenderPipelineId>,
    material: SwitchStream<Option<u32>>,
}

impl BatchStream {
    fn record(&mut self, key: &impl BatchKey) {
        self.pipeline.record(key.pipeline());
        self.material.record(key.material_group());
    }

    fn merge_into(&self, counts: &mut Counts) {
        counts.binned_pipeline_switches += self.pipeline.switches;
        counts.binned_material_switches += self.material.switches;
    }
}

/// Counts the binned phase's batch sets, visible bins and state switches.
/// The bins inside multidraw batch sets are unavailable here.
fn count_binned<BPI>(phase: &BinnedRenderPhase<BPI>, counts: &mut Counts)
where
    BPI: BinnedPhaseItem,
    BPI::BatchSetKey: BatchKey,
{
    let mut stream = BatchStream::default();
    for key in phase.multidrawable_meshes.keys() {
        counts.binned_batch_sets += 1;
        stream.record(key);
    }
    for (key, _) in &phase.batchable_meshes {
        counts.binned_batch_sets += 1;
        counts.binned_bins += 1;
        stream.record(&key.0);
    }
    for (key, bin) in &phase.unbatchable_meshes {
        counts.binned_batch_sets += 1;
        counts.binned_bins += bin.entities.len() as u64;
        stream.record(&key.0);
    }
    for (key, bin) in &phase.non_mesh_items {
        counts.binned_batch_sets += 1;
        counts.binned_bins += bin.entities.len() as u64;
        stream.record(&key.0);
    }
    stream.merge_into(counts);
}

/// What a sorted phase item says about its pipeline.
trait SortedPipeline {
    fn pipeline(&self) -> CachedRenderPipelineId;
}

impl SortedPipeline for Transparent3d {
    fn pipeline(&self) -> CachedRenderPipelineId {
        self.pipeline
    }
}

impl SortedPipeline for Transmissive3d {
    fn pipeline(&self) -> CachedRenderPipelineId {
        self.pipeline
    }
}

/// Counts a sorted phase's draws (batches, as the draw loop skips them) and the
/// pipeline, material and mesh switches between them.
fn count_sorted<I: SortedPhaseItem + SortedPipeline>(
    phase: &SortedRenderPhase<I>,
    materials: &RenderMaterialInstances,
    meshes: &RenderMeshInstances,
    counts: &mut Counts,
) {
    counts.sorted_items += phase.items.len() as u64;
    let mut pipeline = SwitchStream::default();
    let mut material: SwitchStream<Option<UntypedAssetId>> = SwitchStream::default();
    let mut mesh: SwitchStream<Option<AssetId<Mesh>>> = SwitchStream::default();
    let mut items = phase.items.values();
    while let Some(item) = items.next() {
        let batch = item.batch_range().len();
        if batch == 0 {
            continue;
        }
        counts.sorted_draws += 1;
        let entity = item.main_entity();
        pipeline.record(item.pipeline());
        material.record(
            materials
                .instances
                .get(&entity)
                .map(|instance| instance.asset_id),
        );
        mesh.record(meshes.mesh_asset_id(entity));
        // The draw loop renders the batch once and skips its remaining items.
        for _ in 1..batch {
            items.next();
        }
    }
    counts.sorted_pipeline_switches += pipeline.switches;
    counts.sorted_material_switches += material.switches;
    counts.sorted_mesh_switches += mesh.switches;
}

#[derive(Default)]
struct Totals {
    frame: Counts,
    sum: Counts,
    frames: u64,
}

impl Totals {
    fn record_view(&mut self, mut view: Counts) {
        if view.binned_batch_sets != 0 || view.sorted_draws != 0 {
            view.views = 1;
            self.frame.merge(&view);
        }
    }

    fn finish_frame(&mut self, loading: bool) {
        // Loading can start after counting the first view. Never carry its
        // partial counts across the transition to the next gameplay frame.
        let frame = core::mem::take(&mut self.frame);
        if !loading {
            self.sum.merge(&frame);
            self.frames += 1;
        }
    }
}

/// Shared between the render world (which counts and folds) and the main world
/// (which reports it in the diagnostics JSON).
#[derive(Resource, Clone, Default)]
pub struct RenderSwitches(Arc<Mutex<Totals>>);

impl RenderSwitches {
    fn lock(&self) -> MutexGuard<'_, Totals> {
        self.0.lock().expect("render switch counts")
    }

    /// Mean counts per rendered frame, for the monitor report.
    pub fn report(&self) -> serde_json::Value {
        let totals = self.lock();
        let frames = totals.frames.max(1) as f64;
        let per = |count: u64| ((count as f64 / frames) * 1000.).round() / 1000.;
        serde_json::json!({
            "scope": "queued states per main 3D view: opaque + alpha mask (bins exclude multidraw), transparent + transmissive. Excludes shadows, 2D/HUD and the simple pass of sky and monitor cameras. These are phase counts, not driver calls.",
            "frames": totals.frames,
            "views_per_frame": per(totals.sum.views),
            "binned_batch_sets_per_frame": per(totals.sum.binned_batch_sets),
            "binned_bins_per_frame": per(totals.sum.binned_bins),
            "binned_pipeline_switches_per_frame": per(totals.sum.binned_pipeline_switches),
            "binned_material_switches_per_frame": per(totals.sum.binned_material_switches),
            "sorted_items_per_frame": per(totals.sum.sorted_items),
            "sorted_draws_per_frame": per(totals.sum.sorted_draws),
            "sorted_pipeline_switches_per_frame": per(totals.sum.sorted_pipeline_switches),
            "sorted_material_switches_per_frame": per(totals.sum.sorted_material_switches),
            "sorted_mesh_switches_per_frame": per(totals.sum.sorted_mesh_switches),
        })
    }
}

/// Adds the counter to both worlds and the render schedule; called only with
/// `--profile` (from `performance::install`).
pub(crate) fn install(app: &mut App) {
    let switches = RenderSwitches::default();
    app.insert_resource(switches.clone());
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render
        .insert_resource(switches)
        .add_systems(Render, fold_frame.in_set(RenderSystems::Cleanup))
        .add_systems(Core3d, count_switches.in_set(Core3dSystems::MainPass));
}

#[derive(SystemParam)]
struct CountPhases<'w> {
    opaque: Res<'w, ViewBinnedRenderPhases<Opaque3d>>,
    alpha_mask: Res<'w, ViewBinnedRenderPhases<AlphaMask3d>>,
    transparent: Res<'w, ViewSortedRenderPhases<Transparent3d>>,
    transmissive: Res<'w, ViewSortedRenderPhases<Transmissive3d>>,
}

/// Counts one view's phases as queued, sorted and batched (the delayed
/// transparent pass redraws a subset already counted here). Loading frames are
/// skipped like the stage profiler's.
fn count_switches(
    view: ViewQuery<&ExtractedView>,
    phases: CountPhases,
    materials: Res<RenderMaterialInstances>,
    meshes: Res<RenderMeshInstances>,
    performance: Res<Performance>,
    switches: Res<RenderSwitches>,
) {
    if performance.loading() {
        return;
    }
    let key = &view.into_inner().retained_view_entity;
    let mut counts = Counts::default();
    if let Some(phase) = phases.opaque.get(key) {
        count_binned(phase, &mut counts);
    }
    if let Some(phase) = phases.alpha_mask.get(key) {
        count_binned(phase, &mut counts);
    }
    if let Some(phase) = phases.transparent.get(key) {
        count_sorted(phase, &materials, &meshes, &mut counts);
    }
    if let Some(phase) = phases.transmissive.get(key) {
        count_sorted(phase, &materials, &meshes, &mut counts);
    }
    switches.lock().record_view(counts);
}

/// Folds the frame's counts into the means once the graph finished.
fn fold_frame(performance: Res<Performance>, switches: Res<RenderSwitches>) {
    switches.lock().finish_frame(performance.loading());
}

#[cfg(test)]
mod tests {
    use super::{Counts, RenderSwitches, SwitchStream};

    #[test]
    fn switch_stream_counts_only_changes() {
        let mut stream = SwitchStream::default();
        stream.record(4u32);
        assert_eq!(stream.switches, 0, "the first id is a set, not a switch");
        stream.record(4);
        assert_eq!(stream.switches, 0);
        stream.record(7);
        stream.record(7);
        stream.record(4);
        assert_eq!(stream.switches, 2);
    }

    #[test]
    fn counts_merge_adds_every_kind() {
        let mut a = Counts {
            views: 1,
            sorted_draws: 3,
            ..Counts::default()
        };
        a.merge(&Counts {
            views: 2,
            sorted_draws: 4,
            binned_bins: 5,
            ..Counts::default()
        });
        assert_eq!((a.views, a.sorted_draws, a.binned_bins), (3, 7, 5));
    }

    #[test]
    fn views_count_their_own_draws_and_loading_clears_partial_counts() {
        let mut totals = super::Totals::default();
        totals.record_view(Counts {
            binned_batch_sets: 2,
            ..Default::default()
        });
        totals.record_view(Counts::default());
        assert_eq!(totals.frame.views, 1);
        totals.finish_frame(true);
        totals.record_view(Counts {
            sorted_draws: 3,
            ..Default::default()
        });
        totals.finish_frame(false);
        assert_eq!(totals.frames, 1);
        assert_eq!(totals.sum.views, 1);
        assert_eq!(totals.sum.binned_batch_sets, 0);
        assert_eq!(totals.sum.sorted_draws, 3);
    }

    #[test]
    fn report_divides_by_frames() {
        let switches = RenderSwitches::default();
        {
            let mut totals = switches.lock();
            totals.sum.views = 6;
            totals.sum.sorted_draws = 10;
            totals.frames = 2;
        }
        let report = switches.report();
        assert_eq!(report["views_per_frame"], 3.0);
        assert_eq!(report["sorted_draws_per_frame"], 5.0);
    }
}
