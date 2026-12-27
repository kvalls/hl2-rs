//! Optional bounded CPU stage measurements; disabled for ordinary play.
mod frame_stages;
mod gpu_completion;
mod pacing;
mod pipeline_compiles;
mod samples;
pub mod status;
#[cfg(feature = "trace")]
pub(crate) mod trace_writer;
use bevy::prelude::*;
pub(crate) use pacing::background_interval;
use samples::Samples;
/// The whole-frame stage (`frame_stages`).
pub(crate) const FRAME_TOTAL: &str = "frame_total";
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Instant,
};
#[derive(Resource, Default, Clone)]
pub struct Performance(
    Arc<Mutex<BTreeMap<&'static str, Samples>>>,
    Arc<Mutex<Option<gpu_completion::Stats>>>,
    Arc<Mutex<pipeline_compiles::Compiles>>,
    /// Set while a map loads or its reveal is held: those frames are behind the loading screen,
    /// not play, so neither world records stage samples or compile events for them.
    Arc<std::sync::atomic::AtomicBool>,
);
pub struct Scope<'a> {
    performance: Option<&'a Performance>,
    name: &'static str,
    start: Instant,
}
pub fn scope<'a>(performance: Option<&'a Performance>, name: &'static str) -> Scope<'a> {
    Scope {
        performance,
        name,
        start: Instant::now(),
    }
}
fn push_sample(all: &mut BTreeMap<&'static str, Samples>, name: &'static str, ms: f64) {
    all.entry(name).or_default().record(ms);
}
impl Drop for Scope<'_> {
    fn drop(&mut self) {
        if let Some(performance) = self.performance {
            performance.record_sample(self.name, self.start.elapsed().as_secs_f64() * 1000.);
        }
    }
}
impl Performance {
    pub(crate) fn set_camera_drawing(&self, direct: bool) {
        if let Some(stats) = self.1.lock().expect("GPU profiling state").as_mut() {
            stats.camera_indirect_drawing_disabled = direct;
        }
    }
    fn record_sample(&self, name: &'static str, ms: f64) {
        self.record_stages([(name, ms)]);
    }
    pub fn record_ms(&self, name: &'static str, ms: f64) {
        self.record_sample(name, ms);
    }
    pub fn write_report(
        &self,
        output: &mut serde_json::Value,
        diagnostics: Option<&bevy::diagnostic::DiagnosticsStore>,
    ) {
        output["cpu_stages"] = self.report();
        output["pipeline_compiles"] = self.2.lock().expect("pipeline compile log").report();
        output["background_profile_interval_ms"] = self
            .1
            .lock()
            .expect("GPU profiling state")
            .as_ref()
            .map(|_| background_interval(true, None).as_secs_f64() * 1000.)
            .into();
        output["gpu_completion"] =
            serde_json::to_value(&*self.1.lock().expect("GPU profiling state"))
                .expect("GPU profiling report");
        if let Some(diagnostics) = diagnostics {
            output["render_diagnostics"] = render_report(diagnostics);
        }
    }
    pub fn report(&self) -> serde_json::Value {
        let all = self.0.lock().expect("CPU timing");
        serde_json::Value::Object(
            all.iter()
                .map(|(name, samples)| ((*name).into(), samples.report()))
                .collect(),
        )
    }
}

/// Bevy's render CPU/GPU timings and pipeline counters, with their original units.
pub fn render_report(diagnostics: &bevy::diagnostic::DiagnosticsStore) -> serde_json::Value {
    serde_json::Value::Object(
        diagnostics
            .iter()
            .map(|d| {
                (
                    d.path().to_string(),
                    serde_json::json!({"mean":d.average(),"latest":d.value(),"unit":d.suffix}),
                )
            })
            .collect(),
    )
}

#[derive(Resource, Default)]
struct RenderTimers(BTreeMap<&'static str, Instant>);
/// Optional render-stage CPU wall timings. Ordering fences exist only with --profile.
pub fn install(app: &mut App) {
    use bevy::render::{Render, RenderApp, RenderSystems};
    let performance = gpu_completion::prepare(app);
    frame_stages::install(app);
    app.insert_resource(performance.clone())
        .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render
        .insert_resource(performance)
        .init_resource::<RenderTimers>()
        .add_systems(
            Render,
            pipeline_compiles::record.in_set(RenderSystems::Cleanup),
        );
    fence(
        render,
        None,
        &[
            ("render_commands", RenderSystems::ExtractCommands),
            ("render_assets", RenderSystems::PrepareAssets),
            ("render_meshes", RenderSystems::PrepareMeshes),
            ("render_create_views", RenderSystems::CreateViews),
            ("render_specialize", RenderSystems::Specialize),
            // Only `PrepareViews` (view targets, lights, clusters); the name is kept so
            // earlier recorded measurements stay comparable.
            ("render_views", RenderSystems::PrepareViews),
            ("render_queue", RenderSystems::Queue),
            ("render_sort", RenderSystems::PhaseSort),
            ("render_prepare", RenderSystems::Prepare),
            ("render_graph", RenderSystems::Render),
            ("render_cleanup", RenderSystems::Cleanup),
        ],
    );
    use RenderSystems as Set;
    fence(
        render,
        Some(Set::Prepare),
        &[
            ("render_resource_setup", Set::PrepareResources),
            ("render_batch", Set::PrepareResourcesBatchPhases),
            ("render_write", Set::PrepareResourcesWritePhaseBuffers),
            ("render_collect", Set::PrepareResourcesCollectPhaseBuffers),
            ("render_flush", Set::PrepareResourcesFlush),
            ("render_bindgroups", Set::PrepareBindGroups),
        ],
    );
    crate::rendering::switches::install(app);
}

/// Times `stages`, sets of the render schedule that run in this order (all inside `parent`): two
/// systems around each, between its neighbours, so that every interval holds only its own stage.
fn fence(
    render: &mut bevy::app::SubApp,
    parent: Option<bevy::render::RenderSystems>,
    stages: &[(&'static str, bevy::render::RenderSystems)],
) {
    for (at, (name, set)) in stages.iter().enumerate() {
        let name = *name;
        let mut begin = (move |mut timers: ResMut<RenderTimers>| {
            timers.0.insert(name, Instant::now());
        })
        .before(set.clone());
        if let Some((_, previous)) = at.checked_sub(1).map(|before| &stages[before]) {
            begin = begin.after(previous.clone());
        }
        let mut end = (move |mut timers: ResMut<RenderTimers>, performance: Res<Performance>| {
            if let Some(start) = timers.0.remove(name) {
                drop(Scope {
                    performance: Some(&performance),
                    name,
                    start,
                });
            }
        })
        .after(set.clone());
        if let Some((_, next)) = stages.get(at + 1) {
            end = end.before(next.clone());
        }
        let mut both = (begin, end).into_configs();
        if let Some(parent) = &parent {
            both = both.in_set(parent.clone());
        }
        render.add_systems(bevy::render::Render, both);
    }
}
/// Draw candidates and their triangles, all and visible in any view.
pub fn render_candidates<'a>(
    geometry: impl Iterator<
        Item = (
            &'a bevy::camera::visibility::ViewVisibility,
            &'a crate::rendering::DrawTriangles,
        ),
    >,
) -> serde_json::Value {
    let mut visible_meshes = 0;
    let mut visible_triangles = 0;
    let mut total_triangles = 0;
    let mut meshes = 0;
    for (visible, triangles) in geometry {
        meshes += 1;
        total_triangles += triangles.0;
        if visible.get() {
            visible_meshes += 1;
            visible_triangles += triangles.0;
        }
    }
    serde_json::json!({
        "tagged_meshes":meshes,"tagged_triangles":total_triangles,
        "visible_any_view_meshes":visible_meshes,"visible_any_view_triangles":visible_triangles,
        "scope":"world/entity candidates after PVS/frustum/layer checks; excludes sky and viewmodels; union of all views, not GPU draw-call counts"
    })
}

impl Performance {
    pub fn record_contribution(&self, name: &'static str, value: serde_json::Value) {
        if let Some(stats) = self.1.lock().expect("GPU profiling state").as_mut() {
            stats.contributions.insert(name, value);
        }
    }
    pub fn record_reduction(&self, world: bool, processed: u64, full: u64) {
        if let Some(stats) = self.1.lock().expect("GPU profiling state").as_mut() {
            stats.reduction(world, processed, full);
        }
    }
    pub fn record_stage(&self, name: &'static str, milliseconds: f64) {
        self.record_stages([(name, milliseconds)]);
    }
    fn record_stages(&self, stages: impl IntoIterator<Item = (&'static str, f64)>) {
        if self.loading() {
            return;
        }
        let mut all = self.0.lock().expect("CPU timing");
        for (name, milliseconds) in stages {
            push_sample(&mut all, name, milliseconds);
        }
    }
}

impl Performance {
    /// Whether the current frames are a map load or its held reveal (see the field).
    pub(crate) fn loading(&self) -> bool {
        self.3.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(crate) fn set_loading(&self, loading: bool) {
        self.3.store(loading, std::sync::atomic::Ordering::Relaxed);
    }
    /// Lists pipelines compiled from now on (the first gameplay frame).
    pub(crate) fn start_pipeline_log(&self) {
        self.2.lock().expect("pipeline compile log").start();
    }
    /// Drops the stage samples collected so far (menu, loading and warm-up frames).
    pub(crate) fn restart_stages(&self) {
        self.0.lock().expect("CPU timing").clear();
    }
    /// Samples kept so far for one stage.
    pub(crate) fn recorded(&self, name: &'static str) -> usize {
        self.0
            .lock()
            .expect("CPU timing")
            .get(name)
            .map_or(0, |samples| samples.count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_ms_skips_first_30_calls_and_records_from_31() {
        let perf = Performance::default();
        for i in 1..=35 {
            perf.record_ms("test_stage", f64::from(i));
        }
        assert_eq!(perf.recorded("test_stage"), 5);
        let report = perf.report();
        assert_eq!(report["test_stage"]["calls"], 35);
        assert_eq!(report["test_stage"]["samples"], 5);
        assert_eq!(report["test_stage"]["mean_ms"], 33.0);
        assert_eq!(report["test_stage"]["max_ms"], 35.0);
    }

    #[test]
    fn map_loads_and_held_reveals_record_no_stage_samples() {
        let perf = Performance::default();
        for _ in 0..31 {
            perf.record_ms("stage", 1.);
        }
        perf.set_loading(true);
        perf.record_ms("stage", 500.);
        perf.record_stage("render", 400.);
        perf.set_loading(false);
        perf.record_ms("stage", 2.);
        let report = perf.report();
        assert_eq!(report["stage"]["calls"], 32);
        assert_eq!(report["stage"]["max_ms"], 2.);
        assert!(report.get("render").is_none());
    }

    #[test]
    fn resetting_a_long_stage_recording_restores_exact_percentiles() {
        let perf = Performance::default();
        for _ in 0..5000 {
            perf.record_ms("stage", 100.);
        }
        assert_eq!(perf.report()["stage"]["percentiles_exact"], false);
        perf.restart_stages();
        assert_eq!(perf.report(), serde_json::json!({}));
        for _ in 0..35 {
            perf.record_ms("stage", 1.);
        }
        let report = perf.report();
        assert_eq!(report["stage"]["samples"], 5);
        assert_eq!(report["stage"]["percentiles_exact"], true);
        assert_eq!(report["stage"]["max_ms"], 1.);
    }
}
