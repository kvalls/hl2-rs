//! Per-frame run diagnostics, captures and the unattended exit.
use super::{
    CaptureControl, FlyCamera, Options, RunStatus, Status, audio, bevy_to_source, campaign,
    canvas_renderer, capture_complete, effects, eyes, flashlight, gameplay, material_proxies,
    monitor_capture_complete, monitors, performance, rendering, shadows, simulation, sky,
    studio_decals, tonemap, ui_host, video, visibility,
};
use crate::rendering::variant_warmup::PipelineBacklog;
use bevy::prelude::{
    AppExit, Assets, Camera, Commands, Entity, Image, Mesh, Mesh3d, MeshMaterial3d, MessageWriter,
    Name, Query, Res, ResMut, Transform, ViewVisibility, Visibility, With, info,
};
use bevy::render::{renderer::RenderAdapterInfo, view::screenshot::Screenshot};

type EntityDrawQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static rendering::SourceEntity,
        &'static Transform,
        &'static Visibility,
        Option<&'static visibility::PvsDraw>,
        Option<&'static rendering::NpcWeaponDraw>,
    ),
    With<Mesh3d>,
>;
type HostResources<'w> = (
    Res<'w, Options>,
    Res<'w, simulation::Simulation>,
    Res<'w, gameplay::Gameplay>,
    Res<'w, canvas_renderer::Hud>,
    Res<'w, audio::Audio>,
    Res<'w, sky::Sky>,
    Res<'w, monitors::Monitors>,
    Res<'w, eyes::Eyes>,
    Res<'w, effects::Effects>,
    Res<'w, ui_host::Console>,
    Res<'w, campaign::Campaign>,
    Option<Res<'w, shadows::MapShadows>>,
    Res<'w, flashlight::HostFlashlight>,
);
type DiagnosticQueries<'w, 's> = (
    Query<'w, 's, &'static Transform, With<FlyCamera>>,
    EntityDrawQuery<'w, 's>,
    Query<'w, 's, Entity, With<campaign::MapOwned>>,
    Query<'w, 's, Entity, With<Camera>>,
    Res<'w, Assets<Mesh>>,
    Res<'w, Assets<Image>>,
    Query<'w, 's, (&'static ViewVisibility, &'static rendering::DrawTriangles)>,
    Query<
        'w,
        's,
        (
            &'static Name,
            &'static material_proxies::TwoTextureDraw,
            &'static MeshMaterial3d<rendering::SourceMaterial>,
        ),
    >,
    Query<
        'w,
        's,
        (
            &'static Name,
            &'static material_proxies::FlipbookDraw,
            &'static MeshMaterial3d<rendering::SourceMaterial>,
        ),
    >,
);
type RenderResources<'w> = (
    Option<Res<'w, RenderAdapterInfo>>,
    Res<'w, visibility::SourceVisibility>,
    Res<'w, tonemap::Tonemap>,
    Res<'w, Assets<rendering::SourceMaterial>>,
    Res<'w, crate::material_slots::MaterialSlots>,
    crate::tick_blend::Blend<'w>,
    Option<Res<'w, rendering::water::WaterReflection>>,
    Option<Res<'w, rendering::switches::RenderSwitches>>,
);
/// Exit writer and optional diagnostics read by `monitor`.
type ExitResources<'w> = (
    MessageWriter<'w, AppExit>,
    Option<Res<'w, performance::Performance>>,
    Option<Res<'w, bevy::diagnostic::DiagnosticsStore>>,
    Res<'w, studio_decals::StudioDecals>,
    Option<Res<'w, video::GameFrame>>,
    Res<'w, PipelineBacklog>,
);
pub(super) fn monitor(
    mut commands: Commands,
    (
        options,
        simulation,
        game,
        hud,
        audio,
        sky,
        monitors,
        eyes,
        effects,
        console,
        campaign,
        shadows,
        flashlight,
    ): HostResources,
    mut control: ResMut<CaptureControl>,
    status: Res<Status>,
    (adapter, pvs, tonemap, source_materials, material_slots, blend, water, switches): RenderResources,
    (cameras, draws, map_entities, all_cameras, meshes, images, geometry, two_textures, flipbooks): DiagnosticQueries,
    (mut exit, performance, render_diagnostics, studio, frame, backlog): ExitResources,
) {
    let _timing = performance::scope(performance.as_deref(), "diagnostics");
    if simulation.loading() {
        control.final_wait = Default::default();
        return;
    }
    control.frames += 1;
    let waiting = control.wait_for_still(&simulation, &options, &backlog);
    let mut report = status.0.lock().expect("status lock");
    report.frames = control.frames;
    let snapshot = control.needs_report(&simulation, &options, waiting, console.quit_requested);
    if snapshot || report.map_metadata.get("map") != campaign.metadata.get("map") {
        report.map_metadata = campaign.metadata.clone();
    }
    if snapshot {
        report.simulation = simulation.report();
        report.simulation["gameplay"] = simulation.gameplay_report(&game);
        let (mismatches, owned_meshes, doors) =
            draw_consistency(&draws, &simulation, &game, blend.as_deref());
        report.presentation = serde_json::json!({"source_visibility":pvs.report(),"owned_meshes":owned_meshes,"pose_or_visibility_mismatches":mismatches,"station_entrance_draws":doors,"hud":simulation.hud_report(&hud),"audio":audio.report(),"sky":sky.report(),"monitors":monitors.report(&game),"eyes":eyes.report(),"effects":effects.report(),"studio_decals":studio.report(),"console":console.report(),"campaign":campaign.report(),"tonemap":tonemap.report(),"shadows":shadows.as_deref().map(shadows::MapShadows::report),"flashlight":flashlight.report(game.scene.flashlight.state()),"water_reflection":water.as_deref().map(rendering::water::WaterReflection::report),
        "lifecycle":{"map_entities":map_entities.iter().count(),"cameras":all_cameras.iter().count(),"live_mesh_assets":meshes.len(),"live_image_assets":images.len(),"material_slots":material_slots.len()}});
        report.presentation["two_texture_materials"] = material_proxies::report(
            two_textures.iter(),
            (&source_materials, &material_slots),
            game.scene.time,
        );
        report.presentation["flipbook_materials"] =
            material_proxies::flipbook_report(flipbooks.iter(), &source_materials, game.scene.time);
        report.presentation["env_fires"] = env_fire_report(&game.scene.env_fires);
        report.presentation["breakable_surfs"] =
            serde_json::json!(game.scene.breakable_surfs.summaries());
        report.presentation["render_candidates"] = performance::render_candidates(geometry.iter());
        if let Some(switches) = switches {
            report.presentation["render_switches"] = switches.report();
        }
        if let Some(performance) = performance.as_deref() {
            performance.write_report(&mut report.presentation, render_diagnostics.as_deref());
        }
        if let Some(adapter) = adapter {
            report.adapter = Some(adapter.name.clone());
            report.backend = Some(format!("{:?}", adapter.backend));
        }
        if let Ok(camera) = cameras.single() {
            report.camera_source = bevy_to_source(camera.translation).to_array();
            report.simulation["camera_forward"] =
                serde_json::json!(bevy_to_source(*camera.forward()).to_array());
        }
        if let Some(name) = &simulation.shots.reporting {
            let shot = report.presentation.clone();
            report.shots.insert(name.clone(), shot);
        }
    }
    if waiting {
        if control.final_wait.expired() {
            bevy::log::error!("final capture: render pipelines did not settle");
            exit.write(AppExit::error());
        }
        return;
    }
    advance_capture(
        &mut commands,
        &mut control,
        &mut report,
        &CaptureContext {
            options: &options,
            simulation: &simulation,
            game: &game,
            monitors: &monitors,
            frame: frame.as_deref(),
        },
        &mut exit,
    );
}

/// Whether each owned draw matches its pose as drawn this frame (the tick pose blended across
/// the tick, as `place_entities` draws it) and its visibility, and the checked doors.
fn draw_consistency(
    draws: &EntityDrawQuery,
    simulation: &simulation::Simulation,
    game: &gameplay::Gameplay,
    blend: Option<&crate::tick_blend::TickBlend>,
) -> (usize, usize, Vec<serde_json::Value>) {
    let mut mismatches = 0;
    let mut owned_meshes = 0;
    let mut doors = Vec::new();
    for (owner, transform, visibility, pvs, weapon) in draws {
        owned_meshes += 1;
        let state = &game.scene.states[owner.0];
        let (origin, rotation) = crate::tick_blend::drawn_pose(game, simulation, blend, owner.0)
            .unwrap_or((state.origin, state.rotation));
        let expected = rendering::entity_transform(origin, rotation);
        let hidden =
            rendering::draw_hidden(game, owner.0, weapon) || pvs.is_some_and(|pvs| pvs.culled);
        if transform.translation.distance(expected.translation) > 0.001
            || transform.rotation.dot(expected.rotation).abs() < 0.99999
            || (*visibility == Visibility::Hidden) != hidden
        {
            mismatches += 1;
        }
        if game.world.entities[owner.0].get("targetname") == Some("station_entrance") {
            doors.push(serde_json::json!({"entity":owner.0,"origin":bevy_to_source(transform.translation).to_array(),
            "bevy_rotation":transform.rotation.to_array(),"hidden":hidden}));
        }
    }
    (mismatches, owned_meshes, doors)
}

impl CaptureControl {
    /// Skip repeated serialization while settling. A separate request or a failed
    /// wait still needs the diagnostic state for that exact frame.
    fn needs_report(
        &self,
        simulation: &simulation::Simulation,
        options: &Options,
        waiting: bool,
        quitting: bool,
    ) -> bool {
        self.frames == 1
            || self.requested
            || (simulation.finished && (!waiting || self.final_wait.expired()))
            || simulation.shots.reporting.is_some()
            || options.reached(self.frames, simulation.host_tick)
            || quitting
    }

    /// Keep separate deadlines for the original images and the final burst request.
    fn readback_exit(&mut self, options: &Options, report: &RunStatus) -> Option<AppExit> {
        const LIMIT: u64 = 600;
        let requested = self.requested_frame?;
        if (options.capture.is_some() && !report.capture_completed)
            || (options.monitor_capture.is_some() && !report.monitor_capture_completed)
        {
            return (self.frames > requested + LIMIT).then(AppExit::error);
        }
        let burst = &report.capture_burst;
        if burst.failed != 0 {
            // Callbacks can arrive out of order. Stop asking for new pictures
            // and let any earlier requests finish before reporting the error.
            let last = requested + u64::from(burst.scheduled);
            return (burst.saved + burst.failed == burst.scheduled || self.frames > last + LIMIT)
                .then(AppExit::error);
        }
        let completed = *self.completed_frame.get_or_insert(self.frames);
        let burst_end = requested + u64::from(options.capture_burst);
        // Keep five trailing frames for prompt saves and at least one after a delayed callback.
        let mut earliest = completed.max(burst_end) + 5;
        if options.capture_burst != 0 {
            if !burst.complete(options.capture_burst) {
                return (self.frames > burst_end + LIMIT).then(AppExit::error);
            }
            let saved = *self.burst_saved_frame.get_or_insert(self.frames);
            earliest = earliest.max(saved + 1);
        }
        (self.frames >= earliest).then_some(AppExit::Success)
    }

    /// After the last tick freezes, let the renderer settle before requesting readback.
    /// Keep explicitly timed and startup captures immediate.
    fn wait_for_still(
        &mut self,
        simulation: &simulation::Simulation,
        options: &Options,
        backlog: &PipelineBacklog,
    ) -> bool {
        if !simulation.finished
            || self.requested
            || options.capture.is_none()
            || options.capture_live
            || options.capture_burst != 0
            || options.capture_every.is_some()
            || options.frames.is_some()
            || options.ticks.is_some()
            || options.capture_window
            || options.main_menu
        {
            return false;
        }
        !self
            .final_wait
            .advance(backlog.warming() || backlog.waiting() != 0)
    }
}

struct CaptureContext<'a> {
    options: &'a Options,
    simulation: &'a simulation::Simulation,
    game: &'a gameplay::Gameplay,
    monitors: &'a monitors::Monitors,
    frame: Option<&'a video::GameFrame>,
}

/// Requests the screenshots of an unattended run and ends it once they completed.
fn advance_capture(
    commands: &mut Commands,
    control: &mut CaptureControl,
    report: &mut RunStatus,
    context: &CaptureContext,
    exit: &mut MessageWriter<AppExit>,
) {
    let CaptureContext {
        options,
        simulation,
        game,
        monitors,
        frame,
    } = *context;
    // Captures read the game frame (the picture before it is scaled into the window), so they do
    // not depend on the window being shown; `--capture-window` reads the window.
    let capture_source = || match frame {
        Some(frame) if !options.capture_window => Screenshot::image(frame.image.clone()),
        _ => Screenshot::primary_window(),
    };
    if options.ends() {
        let readback = control.readback_exit(options, report);
        if (options.reached(control.frames, simulation.host_tick) || simulation.finished)
            && !simulation.loading()
            && !control.requested
        {
            control.requested = true;
            control.requested_frame = Some(control.frames);
            if options.capture.is_some() {
                commands.spawn(capture_source()).observe(capture_complete);
            }
            if options.monitor_capture.is_some() {
                commands
                    .spawn(Screenshot::image(monitors.target.clone()))
                    .observe(monitor_capture_complete);
            }
            if options.capture.is_none() && options.monitor_capture.is_none() {
                exit.write(AppExit::Success);
            }
        }
        if let (Some(path), Some(every)) = (&options.capture, options.capture_every) {
            crate::capture::timelapse(
                commands,
                control,
                (path, every),
                game.scene.time,
                capture_source,
            );
        }
        // Burst frames: PNG-N.png for each of the frames after the requested capture.
        if let (Some(path), Some(frame)) = (&options.capture, control.requested_frame) {
            let index = control.frames - frame;
            if readback.is_none()
                && report.capture_burst.failed == 0
                && (1..=u64::from(options.capture_burst)).contains(&index)
            {
                let burst = crate::capture::frame_path(path, index);
                // Scene time per burst frame, so live bursts can be compared over time.
                info!("capture burst {index} scene_time {:.4}", game.scene.time);
                report.capture_burst.scheduled += 1;
                commands
                    .spawn(capture_source())
                    .observe(crate::capture::save_burst_to(burst));
            }
        }
        if let Some(result) = readback {
            exit.write(result);
        }
    }
}

/// Burning env_fires and the system each draws.
fn env_fire_report(fires: &hl2_simulation::env_fire::EnvFires) -> serde_json::Value {
    let effects: Vec<_> = fires
        .effects()
        .map(|e| serde_json::json!({"id": e.id, "ignition": e.ignition, "system": e.system, "position": e.position.to_array()}))
        .collect();
    serde_json::json!({"burning": fires.burning(), "effects": effects})
}

#[cfg(test)]
mod tests {
    use super::{
        AppExit, CaptureControl, Options, PipelineBacklog, RunStatus, simulation::Simulation,
    };

    fn scripted() -> (Options, Simulation) {
        let args = [
            "--no-setup",
            "--map",
            "test",
            "--movement-script",
            "test.json",
            "--capture",
            "test.png",
        ];
        let (options, _) =
            Options::parse_from(args.into_iter().map(String::from), Default::default()).unwrap();
        let script = serde_json::from_str(r#"[{"tick":1}]"#).unwrap();
        let sim = Simulation::new(&Default::default(), glam::Vec3::ZERO, 0., 0., true, script);
        (options, sim)
    }

    #[test]
    fn missing_primary_or_monitor_readback_times_out_after_600_frames() {
        let (mut options, _) = scripted();
        options.monitor_capture = Some("monitor.png".into());
        for (main, monitor) in [(false, true), (true, false), (false, false)] {
            let report = RunStatus {
                capture_completed: main,
                monitor_capture_completed: monitor,
                ..Default::default()
            };
            let mut control = CaptureControl {
                requested: true,
                requested_frame: Some(12),
                frames: 612,
                ..Default::default()
            };
            assert_eq!(control.readback_exit(&options, &report), None);
            control.frames += 1;
            assert_eq!(
                control.readback_exit(&options, &report),
                Some(AppExit::error())
            );
        }
    }

    #[test]
    fn ready_readbacks_keep_the_full_burst_and_five_trailing_frames() {
        let (mut options, _) = scripted();
        for (burst, latency) in [(0, 2_u64), (12, 4), (596, 2), (650, 2), (5, 600)] {
            options.capture_burst = burst;
            let mut control = CaptureControl {
                requested: true,
                requested_frame: Some(12),
                ..Default::default()
            };
            let end = latency.max(u64::from(burst)) + 5;
            for elapsed in 1..=end {
                control.frames = 12 + elapsed;
                let mut report = RunStatus {
                    capture_completed: elapsed >= latency,
                    ..Default::default()
                };
                // Acknowledge each burst one frame after its request.
                report.capture_burst.scheduled = burst.min(elapsed as u32);
                report.capture_burst.saved = burst.min((elapsed - 1) as u32);
                assert_eq!(
                    control.readback_exit(&options, &report),
                    (elapsed == end).then_some(AppExit::Success)
                );
            }
        }
    }

    #[test]
    fn staggered_readbacks_wait_for_every_requested_destination_before_exiting() {
        let (mut options, _) = scripted();
        // Completion delays count from the request frame. None means that image was not requested.
        for (main, monitor, end) in [
            (Some(600_u64), Some(2_u64), 605_u64),
            (Some(2), Some(600), 605),
            (None, Some(600), 605),
            (Some(600), None, 605),
            (Some(7), Some(2), 12),
        ] {
            options.capture = main.map(|_| "main.png".into());
            options.monitor_capture = monitor.map(|_| "monitor.png".into());
            let mut control = CaptureControl::default();
            let mut report = RunStatus::default();
            assert_eq!(control.readback_exit(&options, &report), None);
            control.requested = true;
            control.requested_frame = Some(41);
            for elapsed in 1..=end {
                control.frames = 41 + elapsed;
                report.capture_completed = main.is_some_and(|delay| elapsed >= delay);
                report.monitor_capture_completed = monitor.is_some_and(|delay| elapsed >= delay);
                assert_eq!(
                    control.readback_exit(&options, &report),
                    (elapsed == end).then_some(AppExit::Success),
                    "{main:?} {monitor:?} at {elapsed}",
                );
            }
        }
    }

    #[test]
    fn final_still_waits_for_six_clear_frames_without_advancing_the_last_tick() {
        let (options, mut sim) = scripted();
        let mut control = CaptureControl::default();
        let queue = PipelineBacklog::default();
        assert!(!control.wait_for_still(&sim, &options, &queue));
        sim.step(None, None);
        assert!(sim.finished);
        for pending in [0, 0, 0, 1, 0, 0, 0] {
            queue.set_waiting(pending);
            assert!(control.wait_for_still(&sim, &options, &queue));
            sim.step(None, None);
        }
        queue.set_warming(true);
        assert!(control.wait_for_still(&sim, &options, &queue));
        queue.set_warming(false);
        for frame in 1..=6 {
            sim.step(None, None);
            assert_eq!(control.wait_for_still(&sim, &options, &queue), frame < 6);
            assert_eq!(sim.host_tick, 1);
        }
        control.requested = true;
        queue.set_waiting(1);
        assert!(!control.wait_for_still(&sim, &options, &queue));
    }

    #[test]
    fn settling_preserves_first_frame_named_shot_quit_and_timeout_reports() {
        let (options, mut sim) = scripted();
        sim.step(None, None);
        let queue = PipelineBacklog::default();
        queue.set_waiting(1);
        let mut control = CaptureControl {
            frames: 1,
            ..Default::default()
        };
        assert!(control.wait_for_still(&sim, &options, &queue));
        assert!(control.needs_report(&sim, &options, true, false));
        control.frames += 1;
        assert!(!control.needs_report(&sim, &options, true, false));
        assert!(control.needs_report(&sim, &options, true, true));
        sim.shots.reporting = Some("last".into());
        assert!(control.needs_report(&sim, &options, true, false));
        sim.shots.reporting = None;
        for _ in 0..super::simulation::shots::PATIENCE {
            assert!(control.wait_for_still(&sim, &options, &queue));
        }
        assert!(control.final_wait.expired());
        assert!(control.needs_report(&sim, &options, true, false));
    }

    #[test]
    fn burst_failure_drains_earlier_writes_without_waiting_for_unscheduled_frames() {
        let (mut options, _) = scripted();
        options.capture_burst = 650;
        for (latest_save, end) in [(Some(4_u64), 5_u64), (Some(7), 7), (None, 604)] {
            let mut control = CaptureControl {
                requested: true,
                requested_frame: Some(12),
                ..Default::default()
            };
            let mut report = RunStatus::default();
            // The third callback fails before the main image and possibly
            // another burst image. No fourth request should be needed.
            report.capture_burst.scheduled = 3;
            report.capture_burst.failed = 1;
            for elapsed in 4..=end {
                control.frames = 12 + elapsed;
                report.capture_completed = elapsed >= 5;
                report.capture_burst.saved =
                    1 + u32::from(latest_save.is_some_and(|at| elapsed >= at));
                assert_eq!(
                    control.readback_exit(&options, &report),
                    (elapsed == end).then(AppExit::error),
                );
            }
        }
    }

    #[test]
    fn burst_readback_waits_for_late_images_and_fails_missing_or_failed_writes() {
        let (mut options, _) = scripted();
        options.capture_burst = 3;
        for (last_callback, failed, end) in [
            (Some(4_u64), false, 8_u64),
            (Some(7), false, 8),
            (Some(8), false, 9),
            (Some(603), false, 604),
            (None, false, 604),
            (Some(4), true, 4),
        ] {
            let mut control = CaptureControl {
                requested: true,
                requested_frame: Some(12),
                ..Default::default()
            };
            let mut report = RunStatus {
                capture_completed: true,
                ..Default::default()
            };
            for elapsed in 1..=end {
                control.frames = 12 + elapsed;
                report.capture_burst.scheduled = elapsed.min(3) as u32;
                report.capture_burst.saved = (elapsed - 1).min(2) as u32;
                if last_callback.is_some_and(|delay| elapsed >= delay) {
                    if failed {
                        report.capture_burst.failed = 1;
                    } else {
                        report.capture_burst.saved += 1;
                    }
                }
                let expected = if elapsed < end {
                    None
                } else if failed || last_callback.is_none() {
                    Some(AppExit::error())
                } else {
                    Some(AppExit::Success)
                };
                assert_eq!(
                    control.readback_exit(&options, &report),
                    expected,
                    "callback {last_callback:?}, failed {failed}, elapsed {elapsed}",
                );
            }
        }
    }

    #[test]
    fn immediate_capture_modes_never_wait_for_a_final_still() {
        let (options, mut sim) = scripted();
        sim.step(None, None);
        assert!(sim.finished);
        let queue = PipelineBacklog::default();
        queue.set_waiting(1);
        let modes: [fn(&mut Options); 8] = [
            |o| o.capture = None,
            |o| o.capture_live = true,
            |o| o.capture_burst = 3,
            |o| o.capture_every = Some(0.5),
            |o| o.frames = Some(30),
            |o| o.ticks = Some(1),
            |o| o.capture_window = true,
            |o| o.main_menu = true,
        ];
        for mode in modes {
            let mut opts = options.clone();
            mode(&mut opts);
            assert!(!CaptureControl::default().wait_for_still(&sim, &opts, &queue));
        }
    }
}
