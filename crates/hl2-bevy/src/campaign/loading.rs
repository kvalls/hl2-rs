//! Coordinate pending requests with the authoritative active worker, not UI queue flags.
use super::Request;
use crate::ui_host;

/// Resolve zero-time map-spawn I/O and the authored background view before revealing it.
/// Gameplay maps retain their ordinary first-tick startup and command-line overrides.
pub(super) fn install_view(
    request: &Request,
    options: &crate::Options,
    loaded: &mut crate::assets::LoadedMap,
    sim: &mut crate::simulation::Simulation,
    eye: glam::Vec3,
) {
    sim.change_map_with_physics(&loaded.world, loaded.physics.take(), eye, request.direct);
    sim.background_level = request.background;
    sim.background_audio_pending = loaded.pending_audio.is_some();
    if request.direct {
        if let Some(yaw) = options.yaw {
            sim.yaw = yaw;
        }
        if options.pitch != 0. {
            sim.pitch = options.pitch;
        }
        if options.fly {
            sim.fly = true;
        }
    }
    if request.background {
        sim.prepare_background_view(&mut loaded.gameplay);
    }
}

pub(super) fn activate_request(
    mut request: Request,
    options: &crate::Options,
    campaign: &mut super::Campaign,
    ui: &mut ui_host::Console,
    game: &crate::gameplay::Gameplay,
    sim: &mut crate::simulation::Simulation,
    (audio, pending, allow_bc_textures): (
        Option<&crate::audio::Audio>,
        Option<&crate::audio::deferred::PendingAudio>,
        bool,
    ),
) -> bool {
    if reuse_background(
        &request,
        campaign,
        ui,
        sim,
        audio.is_some_and(crate::audio::Audio::is_ready),
    ) {
        return false;
    }
    if !request.background {
        let requested_game = request.explicit_game.then_some(request.game.as_str());
        let current_game = campaign.loaded_map.as_ref().map(|m| m.game.as_str());
        match source_assets::install::check_map_with_mount(
            &options.game,
            &request.map,
            requested_game,
            current_game,
            campaign
                .mounted_game
                .as_ref()
                .map(|(game, vfs)| (game.as_str(), vfs.as_ref())),
        ) {
            Ok(game) => request.game = game,
            Err(err) => {
                let message = err.retail_message(&request.map);
                ui.source
                    .print(source_ui::console::panel::Level::Error, &message);
                campaign.failures.push(message.clone());
                // A rejected console command has no dialog of its own. If the
                // installed background is still warming, it keeps its cover.
                if campaign.reveal.is_none() {
                    if ui.source.loading_dialog.is_some() {
                        ui.source.loading_failed(&message);
                    }
                    finish_failed_transition(ui, sim);
                }
                if !options.map_dependent.is_empty() && options.map.as_deref() == Some(&request.map)
                {
                    eprintln!("{message}");
                    std::process::exit(1);
                }
                return false;
            }
        }
    }
    if let Some(pending) = pending {
        pending.cancel();
    }
    match begin(
        request,
        options,
        ui,
        game,
        sim,
        (campaign.audio_reuse.clone(), allow_bc_textures),
    ) {
        Ok(job) => {
            campaign.reveal = None;
            campaign.job = Some(job);
            true
        }
        Err(error) => {
            ui.source.log(&error);
            if campaign.reveal.is_none() {
                ui.source.loading_failed(&error);
                finish_failed_transition(ui, sim);
            }
            campaign.failures.push(error);
            false
        }
    }
}

pub(super) fn begin(
    mut request: Request,
    options: &crate::Options,
    ui: &mut ui_host::Console,
    game: &crate::gameplay::Gameplay,
    sim: &mut crate::simulation::Simulation,
    (reuse, allow_bc_textures): (std::sync::Arc<crate::audio::reuse::AudioReuse>, bool),
) -> Result<super::Job, String> {
    sim.background_audio_pending = false;
    let started = std::time::Instant::now();
    let result = spawn_worker(&mut request, options, ui, game, reuse, allow_bc_textures)?;
    sim.notify_loading(ui, &request.map, request.background, None);
    start(&request, ui);
    sim.loading = true;
    Ok(super::Job {
        request,
        result,
        started,
    })
}

pub(super) fn spawn_worker(
    request: &mut Request,
    options: &crate::Options,
    ui: &ui_host::Console,
    game: &crate::gameplay::Gameplay,
    audio_reuse: std::sync::Arc<crate::audio::reuse::AudioReuse>,
    allow_bc_textures: bool,
) -> Result<super::ResultSlot, String> {
    let transfer = request.transfer.take();
    let map = request.map.clone();
    let map_game = request.game.clone();
    let root = options.game.clone();
    let canvas = ui.source.canvas.clone();
    let new_game = request.direct;
    let background = request.background;
    let config = ui.source.config.clone();
    let progress = ui.source.loading_progress();
    let (extra_npc_classes, mut extra_weapons, extra_npc_weapons) = if background {
        Default::default()
    } else {
        (
            options.script_npc_classes.clone(),
            options.script_weapons.clone(),
            options.script_npc_weapons.clone(),
        )
    };
    if !new_game && !background {
        extra_weapons.extend(game.inventory.owned.keys().cloned());
    }
    let draw_options = (options.cpu_skinning, options.world_partition);
    let world_extensions = options.world_extensions.clone();
    super::assets::work::Work::spawn("hl2-owned-map-loader", move |cancel| {
        let geometry_cancel = cancel.clone();
        let mut silent = crate::assets::loading::load_silent(
            crate::assets::loading::LoadInput {
                root: &root,
                game: &map_game,
                map: &map,
                canvas,
                new_game,
                config: &config,
                progress: &progress,
            },
            crate::assets::loading::LoadMode {
                background,
                cancel,
                audio_reuse,
                allow_bc_textures,
                transfer,
                extra_npc_classes,
                extra_weapons,
                extra_npc_weapons,
                world_extensions,
            },
        )?;
        geometry_cancel.check()?;
        // The draw geometry is built here so the install frame only creates materials, joints
        // and draws (O49), while the sounds still decode.
        let started = std::time::Instant::now();
        let (cpu_skinning, world_partition) = draw_options;
        silent.map.geometry = Some(crate::rendering::MapGeometry::build(
            &silent.map,
            cpu_skinning,
            world_partition,
        ));
        silent.map.load_timings.insert(
            "draw_geometry".into(),
            started.elapsed().as_secs_f64() * 1000.,
        );
        silent.with_sound()
    })
}

pub(super) fn notify_finished(
    request: &Request,
    sim: &mut crate::simulation::Simulation,
    ui: &mut ui_host::Console,
) {
    sim.notify_loading(ui, &request.map, request.background, Some(true));
}

/// Completes the UI transition for a loaded map, keeping simulation pause and cursor lock in
/// sync with any startup commands (`+showconsole`, `+gamemenucommand`) opened on load.
pub(super) fn finish_level_ui(
    request: &Request,
    game: &str,
    map: &str,
    ui: &mut ui_host::Console,
    sim: &mut crate::simulation::Simulation,
    cursor: Option<&mut bevy::window::CursorOptions>,
) {
    let background = request.direct && request.background;
    ui.source.level_loaded_for_map(game, map, background);
    sim.paused = ui.source.paused();
    if request.direct
        && !request.background
        && !sim.paused
        && let Some(cursor) = cursor
    {
        cursor.grab_mode = bevy::window::CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

pub(super) fn start(request: &Request, ui: &mut ui_host::Console) {
    if request.background {
        ui.source
            .start_background_loading(&request.game, &request.map);
    } else if !request.direct {
        ui.source.start_level_change(&request.game, &request.map);
    } else {
        ui.source
            .start_loading_for_game(&request.game, &request.map);
    }
}

pub(super) fn preserve_gameplay_request(request: &Request, ui: &mut ui_host::Console) {
    if request.background {
        return;
    }
    if ui.background_request {
        ui.source
            .log("Gameplay map load in progress; background map request ignored");
        ui.background_request = false;
        ui.map_request = None;
        ui.map_request_game = None;
    } else if !ui.source.is_background_loading() {
        return;
    }
    // A later gameplay command can replace the queued background but leave its cover up.
    start(request, ui);
}

/// A completed background must not replace a newer requested world or loading dialog.
/// Identical pending backgrounds are coalesced into this completion.
pub(super) fn superseded(request: &Request, ui: &mut ui_host::Console) -> bool {
    if !request.background || ui.map_request.is_none() {
        return false;
    }
    if ui.background_request
        && ui.map_request.as_deref() == Some(&request.map)
        && ui.map_request_game.as_deref() == Some(&request.game)
    {
        ui.map_request = None;
        ui.map_request_game = None;
        ui.background_request = false;
        return false;
    }
    true
}

/// A rapid switch back can keep the already installed background after discarding its
/// replacement. Finish the presentation without loading or installing that world twice.
pub(super) fn reuse_background(
    request: &Request,
    campaign: &super::Campaign,
    ui: &mut ui_host::Console,
    sim: &mut crate::simulation::Simulation,
    audio_ready: bool,
) -> bool {
    if !audio_ready
        || !request.background
        || !campaign.last_event.as_ref().is_some_and(|event| {
            event.background && event.game == request.game && event.map == request.map
        })
    {
        return false;
    }
    ui.source
        .level_loaded_for_map(&request.game, &request.map, true);
    sim.loading = false;
    true
}

pub(super) fn completed(
    campaign: &mut super::Campaign,
    ui: &mut ui_host::Console,
) -> Option<(super::Job, Result<crate::assets::LoadedMap, String>)> {
    campaign.loading_frames += 1;
    ui.source.update_loading();
    if let Some(job) = &campaign.job
        && job.request.background
        && ui.map_request.is_some()
        && !(ui.background_request
            && ui.map_request.as_deref() == Some(&job.request.map)
            && ui.map_request_game.as_deref() == Some(&job.request.game))
    {
        job.result.cancel.cancel();
    }
    let result = campaign.job.as_ref()?.result.poll()?;
    Some((campaign.job.take().expect("completed map job"), result))
}

/// The loading screen stays over a newly installed map until the render world has no pipelines
/// left to compile. Bevy creates a pipeline only when a view first draws with it (on macOS
/// synchronously), so the first frames of a new map would hitch in play; held behind the
/// loading screen with the world frozen, they compile where the player sees only the loading
/// screen, as Source finishes caching its materials before the plaque goes. Rendering lags the
/// main world by a frame, so the backlog is trusted from the second held frame; the cap keeps a
/// pipeline that never finishes from holding the screen.
const MIN_REVEAL_FRAMES: u16 = 2;
const MAX_REVEAL_FRAMES: u16 = 60;
// At startup the renderer also compiles shared pipelines. Even a warm cache can take
// more than 90 frames. Bound that wait in real time and in frames for uncapped runs.
const MAX_BACKGROUND_FRAMES: u16 = 1200;
const MAX_BACKGROUND_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// A newly installed map waiting behind the loading screen.
pub(super) struct Reveal {
    request: Request,
    held: u16,
    background_deadline: Option<std::time::Instant>,
}

/// Keep the current loading presentation while the installed view renders behind it.
/// The menu camera is already resolved by `install_view`, before any fixed tick.
pub(super) fn hold_reveal(
    request: Request,
    campaign: &mut super::Campaign,
    sim: &mut crate::simulation::Simulation,
) {
    sim.loading = true;
    campaign.reveal = Some(Reveal {
        background_deadline: request
            .background
            .then(|| std::time::Instant::now() + MAX_BACKGROUND_WAIT),
        request,
        held: 0,
    });
}

/// Holds a reveal until the pipeline backlog is empty, then finishes the level's UI.
/// Returns false when the host can process a queued request, including validation.
pub(super) fn advance_reveal(
    campaign: &mut super::Campaign,
    backlog: Option<&crate::rendering::variant_warmup::PipelineBacklog>,
    ui: &mut ui_host::Console,
    sim: &mut crate::simulation::Simulation,
    cursor: Option<&mut bevy::window::CursorOptions>,
) -> bool {
    let Some(reveal) = campaign.reveal.as_mut() else {
        return false;
    };
    preserve_gameplay_request(&reveal.request, ui);
    if superseded(&reveal.request, ui) {
        // A bare map command can fail validation before it owns a dialog.
        // Retain only the installed background's own cover until a worker starts.
        let (game, map) = (&reveal.request.game, &reveal.request.map);
        ui.source.record_installed_background(game, map);
        let cover = ui.source.background_transition_state();
        if ui.background_request
            || !cover.is_active()
            || cover.target_category() != Some(game.as_str())
            || cover.target_map() != Some(map.as_str())
        {
            campaign.reveal = None;
        }
        return false;
    }
    reveal.held = reveal.held.saturating_add(1);
    // Warm-up frames still to draw count as compiling: they draw what play would show later.
    let compiling = backlog.is_some_and(|b| b.waiting() > 0 || b.warming());
    let within_limit = match reveal.background_deadline {
        Some(end) => reveal.held <= MAX_BACKGROUND_FRAMES && std::time::Instant::now() < end,
        None => reveal.held <= MAX_REVEAL_FRAMES,
    };
    if reveal.held <= MIN_REVEAL_FRAMES || compiling && within_limit {
        return true;
    }
    let reveal = campaign.reveal.take().expect("held reveal");
    let loaded = campaign.loaded_map.as_ref().expect("installed map");
    sim.loading = false;
    finish_level_ui(&reveal.request, &loaded.game, &loaded.map, ui, sim, cursor);
    notify_finished(&reveal.request, sim, ui);
    false
}

#[cfg(test)]
pub(super) fn exercise_menu_wait_during_worker(app: &mut bevy::prelude::App) {
    app.update();
    assert!(app.world().resource::<super::Campaign>().job.is_some());
    assert!(
        app.world()
            .resource::<crate::simulation::Simulation>()
            .loading()
    );
    let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
    assert!(!ui.background_request, "worker has consumed the queue flag");
    assert!(ui.source.activate_menu(0).is_empty());
    assert!(!ui.source.menu_report()["visible"].as_bool().unwrap());
    ui.source.input(&source_ui::input::Input {
        keys: [source_ui::input::Key::Right].into(),
        ..Default::default()
    });
    assert!(ui.source.chapters_report().is_none());
    ui.source.escape_pressed();
    ui.source.escape_released();
    assert_eq!(ui.source.mode(), hl2_ui::console::Mode::MainMenu);
    assert!(ui.source.is_background_loading());
    assert_eq!(ui.source.menu_category(), "episodic");
}

/// Transfer gameplay state only after a worker succeeds and wins request arbitration.
pub(super) fn carry_state(
    request: &Request,
    loaded: &mut crate::assets::LoadedMap,
    game: &mut crate::gameplay::Gameplay,
    (physics, shift): (&hl2_simulation::physics::Physics, glam::Vec3),
) {
    if !request.direct {
        // What he drives comes along, moved like he is.
        let crossing = game.scene.vehicle_crossing(physics, shift);
        loaded.gameplay.scene.bring_vehicle(crossing);
        // changelevel keeps the global table and the player's damage state.
        let previous = game.scene.globals.clone();
        loaded.gameplay.scene.globals.carry(&previous);
        super::carry_player_state(&mut loaded.gameplay, game);
        loaded.gameplay.inventory = std::mem::take(&mut game.inventory);
        // Kill attribution is per map: objectives read the new map's log from its start.
        loaded.gameplay.inventory.kill_log.clear();
        loaded
            .gameplay
            .inventory
            .rebase_clock(game.scene.time, loaded.gameplay.scene.time);
        // The carried inventory gates pickups on the new map's loaded weapons.
        loaded.gameplay.sync_pickup_blocked();
    }
}

fn finish_failed_transition(ui: &ui_host::Console, sim: &mut crate::simulation::Simulation) {
    sim.loading_failed();
    // Scripted input skips the regular UI pause sync. An open error still holds the old game.
    sim.paused |= ui.source.paused();
}

pub(super) fn failed(
    request: &Request,
    error: String,
    options: &crate::Options,
    campaign: &mut super::Campaign,
    ui: &mut ui_host::Console,
    sim: &mut crate::simulation::Simulation,
) {
    sim.notify_loading(ui, &request.map, request.background, Some(false));
    if request.background {
        let warning = format!("Warning: background map {} failed: {error}", request.map);
        ui.source.log(&warning);
        campaign.failures.push(warning);
        ui.source
            .background_load_failed_for_map(&request.game, &request.map, &error);
        finish_failed_transition(ui, sim);
        return;
    }
    let error = format!("Map transition failed for {}: {error}", request.map);
    ui.source.log(&error);
    ui.source.loading_failed(&error);
    campaign.failures.push(error.clone());
    finish_failed_transition(ui, sim);
    if !options.map_dependent.is_empty() && options.map.as_deref() == Some(&request.map) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

pub(super) fn record_loaded(
    campaign: &mut super::Campaign,
    loaded: &crate::assets::LoadedMap,
    job: &super::Job,
) {
    campaign.mounted_game = Some((loaded.game.clone(), loaded.vfs.clone()));
    campaign.metadata = crate::assets::map_metadata(loaded);
    campaign.metadata["loading_ms"]["request_to_worker_ms"] =
        (job.started.elapsed().as_secs_f64() * 1000.).into();
    campaign.loaded_map = Some(hl2_ui::console::GameMap::new(
        &loaded.game,
        &loaded.world.name,
    ));
    campaign.last_event = Some(super::MapLoaded {
        game: loaded.game.clone(),
        map: loaded.world.name.clone(),
        background: job.request.background,
    });
}

#[cfg(test)]
mod tests {
    use super::{Request, preserve_gameplay_request, superseded, ui_host};
    fn simulation() -> crate::simulation::Simulation {
        crate::simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        )
    }

    fn request(background: bool) -> Request {
        Request {
            map: "background01".into(),
            game: "hl2".into(),
            explicit_game: true,
            landmark: String::new(),
            transfer: None,
            direct: true,
            background,
        }
    }
    fn queued(background: bool, game: &str, map: &str) -> ui_host::Console {
        let mut ui = ui_host::Console::new(Default::default());
        ui.map_request = Some(map.into());
        ui.map_request_game = Some(game.into());
        ui.background_request = background;
        ui
    }
    #[test]
    fn failed_changelevel_pauses_the_scripted_world_but_accepts_dialog_input() {
        let (options, _) = crate::Options::parse_from([], Default::default()).unwrap();
        let mut sim = simulation();
        let mut game = crate::gameplay::Gameplay::synthetic(Default::default());
        let mut ui = ui_host::Console::new(Default::default());
        ui.source.level_loaded_for_map("hl2", "current", false);
        sim.commands = serde_json::from_str(r#"[{"tick":22,"ui":[{"action":"escape"}]}]"#).unwrap();
        // Let the initial spawn hold end before the transition.
        for _ in 0..20 {
            sim.step(Some(&mut game), Some(&mut ui));
        }
        let before = (game.scene.time, sim.player.ticks);
        assert!(before.0 > 0.21);
        let req = Request {
            direct: false,
            map: "next".into(),
            ..request(false)
        };
        super::start(&req, &mut ui);
        sim.loading = true;
        super::failed(
            &req,
            "decode failed".into(),
            &options,
            &mut Default::default(),
            &mut ui,
            &mut sim,
        );
        assert!(ui.source.paused() && ui.source.modal_dialog_open());
        sim.step(Some(&mut game), Some(&mut ui));
        assert_eq!(sim.host_tick, 21);
        assert_eq!((game.scene.time, sim.player.ticks), before);
        sim.step(Some(&mut game), Some(&mut ui));
        assert!(sim.finished && !ui.source.modal_dialog_open());
        assert_eq!(ui.source.loaded_map.as_ref().unwrap().map, "current");
        assert_eq!((game.scene.time, sim.player.ticks), before);
    }
    #[test]
    fn gameplay_worker_restores_modal_after_rejecting_background_request() {
        let mut ui = queued(true, "ep2", "ep2_background01");
        ui.source
            .start_background_loading("ep2", "ep2_background01");
        preserve_gameplay_request(&request(false), &mut ui);
        assert!(ui.map_request.is_none());
        assert!(!ui.background_request);
        assert!(ui.source.modal_dialog_open());
        assert!(!ui.source.is_background_loading());
    }
    #[test]
    fn gameplay_reveal_preserves_the_modal_against_a_delayed_background_request() {
        let mut sim = simulation();
        let mut game = crate::gameplay::Gameplay::synthetic(Default::default());
        let mut ui = ui_host::Console::new(Default::default());
        ui.source.level_loaded_for_map("hl2", "background01", true);
        let req = Request {
            map: "next".into(),
            ..request(false)
        };
        super::start(&req, &mut ui);
        let mut campaign = crate::campaign::Campaign {
            loaded_map: Some(hl2_ui::console::GameMap::new(&req.game, &req.map)),
            ..Default::default()
        };
        super::hold_reveal(req, &mut campaign, &mut sim);
        // A buffered command can arrive after the worker finishes, before the UI switches.
        let effects = ui.source.submit("map_background background02");
        sim.console_effects(&mut ui, &mut game, effects);
        assert!(ui.background_request && ui.source.is_background_loading());
        for _ in 0..super::MIN_REVEAL_FRAMES {
            assert!(super::advance_reveal(
                &mut campaign,
                None,
                &mut ui,
                &mut sim,
                None
            ));
            assert!(ui.source.modal_dialog_open() && !ui.source.is_background_loading());
            assert!(ui.map_request.is_none() && !ui.background_request);
        }
        assert!(!super::advance_reveal(
            &mut campaign,
            None,
            &mut ui,
            &mut sim,
            None
        ));
        assert_eq!(ui.source.loaded_map, campaign.loaded_map);
        assert!(!sim.loading() && !ui.source.paused());
    }
    #[test]
    fn buffered_gameplay_request_supersedes_a_background_without_leaving_its_overlay() {
        let mut sim = simulation();
        let mut game = crate::gameplay::Gameplay::synthetic(Default::default());
        let mut ui = ui_host::Console::new(Default::default());
        ui.source.level_loaded_for_map("hl2", "background01", true);
        let active = Request {
            map: "current".into(),
            ..request(false)
        };
        super::start(&active, &mut ui);
        sim.loading = true;
        let effects = ui.source.submit("map_background background02; map missing");
        sim.console_effects(&mut ui, &mut game, effects);
        assert_eq!(ui.map_request.as_deref(), Some("missing"));
        assert!(!ui.background_request);
        assert!(ui.source.is_background_loading());

        preserve_gameplay_request(&active, &mut ui);
        assert_eq!(ui.map_request.as_deref(), Some("missing"));
        assert!(ui.source.modal_dialog_open() && !ui.source.is_background_loading());
        assert_eq!(ui.source.loading_dialog.as_ref().unwrap().map, active.map);
        super::finish_level_ui(&active, &active.game, &active.map, &mut ui, &mut sim, None);
        assert!(!ui.source.is_background_loading());
    }
    #[test]
    fn background_completion_preserves_newer_background_or_chapter_request() {
        for background in [true, false] {
            let mut ui = queued(background, "ep2", "ep2_outland_01");
            assert!(superseded(&request(true), &mut ui));
            assert_eq!(ui.map_request.as_deref(), Some("ep2_outland_01"));
        }
        let mut ui = queued(true, "lostcoast", "background01");
        assert!(
            superseded(&request(true), &mut ui),
            "identity includes the game"
        );
    }
    #[test]
    fn identical_pending_background_is_coalesced_but_browser_close_keeps_worker() {
        let mut ui = queued(true, "hl2", "background01");
        assert!(!superseded(&request(true), &mut ui));
        assert!(ui.map_request.is_none());
        assert!(!ui.background_request);
        ui.source.set_mode(hl2_ui::console::Mode::NewGame);
        ui.source.set_mode(hl2_ui::console::Mode::MainMenu);
        assert!(!superseded(&request(true), &mut ui));
    }
    #[test]
    fn a_held_reveal_waits_for_the_pipeline_backlog_then_finishes_loading() {
        let backlog = crate::rendering::variant_warmup::PipelineBacklog::default();
        let mut sim = simulation();
        let mut campaign = crate::campaign::Campaign {
            loaded_map: Some(hl2_ui::console::GameMap::new("hl2", "d1_trainstation_02")),
            ..Default::default()
        };
        let mut ui = queued(false, "hl2", "d1_trainstation_02");
        super::hold_reveal(request(false), &mut campaign, &mut sim);
        backlog.set_waiting(3);
        for _ in 0..5 {
            assert!(super::advance_reveal(
                &mut campaign,
                Some(&backlog),
                &mut ui,
                &mut sim,
                None
            ));
            assert!(sim.loading);
        }
        backlog.set_waiting(0);
        assert!(!super::advance_reveal(
            &mut campaign,
            Some(&backlog),
            &mut ui,
            &mut sim,
            None
        ));
        assert!(campaign.reveal.is_none() && !sim.loading);
        // A pipeline that never finishes cannot hold the screen past the cap.
        super::hold_reveal(request(false), &mut campaign, &mut sim);
        backlog.set_waiting(1);
        let mut frames = 0;
        while super::advance_reveal(&mut campaign, Some(&backlog), &mut ui, &mut sim, None) {
            frames += 1;
        }
        assert_eq!(frames, super::MAX_REVEAL_FRAMES as usize);
        // Warm-up frames still to draw hold the screen like a backlog, past the two-frame floor,
        // and a flag left set still releases at the cap.
        backlog.set_waiting(0);
        backlog.set_warming(true);
        super::hold_reveal(request(false), &mut campaign, &mut sim);
        for _ in 0..u32::from(super::MIN_REVEAL_FRAMES) + 3 {
            assert!(super::advance_reveal(
                &mut campaign,
                Some(&backlog),
                &mut ui,
                &mut sim,
                None
            ));
        }
        backlog.set_warming(false);
        assert!(!super::advance_reveal(
            &mut campaign,
            Some(&backlog),
            &mut ui,
            &mut sim,
            None
        ));
        backlog.set_warming(true);
        super::hold_reveal(request(false), &mut campaign, &mut sim);
        let mut frames = 0;
        while super::advance_reveal(&mut campaign, Some(&backlog), &mut ui, &mut sim, None) {
            frames += 1;
        }
        assert_eq!(frames, super::MAX_REVEAL_FRAMES as usize);
    }
    #[test]
    fn menu_waits_for_the_first_complete_view_and_never_grabs_the_cursor() {
        let backlog = crate::rendering::variant_warmup::PipelineBacklog::default();
        let mut campaign = crate::campaign::Campaign {
            loaded_map: Some(hl2_ui::console::GameMap::new("hl2", "background01")),
            ..Default::default()
        };
        let mut sim = simulation();
        sim.background_level = true;
        let mut ui = ui_host::Console::new(Default::default());
        let mut cursor = bevy::window::CursorOptions::default();
        let req = request(true);
        super::start(&req, &mut ui);
        super::hold_reveal(req, &mut campaign, &mut sim);
        backlog.set_waiting(2);
        for _ in 0..100 {
            assert!(super::advance_reveal(
                &mut campaign,
                Some(&backlog),
                &mut ui,
                &mut sim,
                Some(&mut cursor)
            ));
        }
        assert!(sim.loading() && !sim.world_running());
        assert!(!campaign.is_gameplay_ready());
        assert!(ui.source.is_background_loading());
        assert!(ui.source.activate_menu(0).is_empty());
        backlog.set_waiting(0);
        assert!(!super::advance_reveal(
            &mut campaign,
            Some(&backlog),
            &mut ui,
            &mut sim,
            Some(&mut cursor)
        ));
        assert!(sim.world_running() && campaign.is_gameplay_ready());
        assert!(ui.source.background_level() && !ui.source.is_loading());
        assert_eq!(ui.source.loaded_map, campaign.loaded_map);
        assert_eq!(cursor.grab_mode, bevy::window::CursorGrabMode::None);
        assert!(cursor.visible);
    }
    #[test]
    fn background_wait_has_time_and_frame_limits_and_respects_newer_requests() {
        let backlog = crate::rendering::variant_warmup::PipelineBacklog::default();
        backlog.set_warming(true);
        let mut campaign = crate::campaign::Campaign {
            loaded_map: Some(hl2_ui::console::GameMap::new("hl2", "background01")),
            ..Default::default()
        };
        let mut sim = simulation();
        let mut ui = ui_host::Console::new(Default::default());
        for timeout in [true, false] {
            super::start(&request(true), &mut ui);
            super::hold_reveal(request(true), &mut campaign, &mut sim);
            let reveal = campaign.reveal.as_mut().unwrap();
            if timeout {
                reveal.background_deadline = Some(std::time::Instant::now());
                reveal.held = super::MIN_REVEAL_FRAMES;
            } else {
                reveal.held = super::MAX_BACKGROUND_FRAMES;
            }
            assert!(!super::advance_reveal(
                &mut campaign,
                Some(&backlog),
                &mut ui,
                &mut sim,
                None
            ));
            assert!(!sim.loading() && !ui.source.is_loading());
        }
        super::hold_reveal(request(true), &mut campaign, &mut sim);
        let mut ui = queued(false, "hl2", "d1_trainstation_02");
        ui.source.level_loaded_for_map("hl2", "previous", false);
        ui.source
            .start_loading_for_game("hl2", "d1_trainstation_02");
        assert!(!super::advance_reveal(
            &mut campaign,
            Some(&backlog),
            &mut ui,
            &mut sim,
            None
        ));
        assert!(campaign.reveal.is_none() && sim.loading());
        assert!(ui.source.modal_dialog_open());
        assert_eq!(ui.map_request.as_deref(), Some("d1_trainstation_02"));
        assert_eq!(ui.source.loaded_map, campaign.loaded_map);
        ui.source.loading_failed("bad replacement");
        ui.source.escape();
        ui.source.escape();
        assert!(ui.source.background_level() && ui.source.paused());
    }
    #[test]
    fn rejected_buffered_map_does_not_fail_the_installed_background_under_its_cover() {
        let (mut options, _) = crate::Options::parse_from([], Default::default()).unwrap();
        // A regular file cannot supply maps. No installed content or worker is needed.
        options.game = std::env::current_exe().unwrap();
        let mut sim = simulation();
        sim.background_level = true;
        let mut game = crate::gameplay::Gameplay::synthetic(Default::default());
        let mut ui = ui_host::Console::new(Default::default());
        let req = request(true);
        let mut campaign = crate::campaign::Campaign {
            loaded_map: Some(hl2_ui::console::GameMap::new(&req.game, &req.map)),
            ..Default::default()
        };
        // Buffered commands still tick under the cover, unlike physical input.
        assert!(
            ui.source
                .submit("wait; map missing_after_install")
                .is_empty()
        );
        ui.source.queue_startup_commands(vec!["showconsole".into()]);
        super::start(&req, &mut ui);
        super::hold_reveal(req, &mut campaign, &mut sim);
        let deadline = campaign.reveal.as_ref().unwrap().background_deadline;
        let effects = ui.source.tick(0.016);
        sim.console_effects(&mut ui, &mut game, effects);
        assert_eq!(ui.map_request.as_deref(), Some("missing_after_install"));
        assert!(ui.source.is_background_loading());

        let backlog = crate::rendering::variant_warmup::PipelineBacklog::default();
        backlog.set_waiting(1);
        assert!(!super::advance_reveal(
            &mut campaign,
            Some(&backlog),
            &mut ui,
            &mut sim,
            None
        ));
        assert!(!crate::campaign::start_or_continue_job(
            &options,
            (&mut campaign, &mut ui, &mut game, &mut sim),
            None,
            (None, None, false),
        ));
        assert!(campaign.job.is_none() && ui.map_request.is_none());
        assert_eq!(campaign.failures.len(), 1);
        assert!(campaign.failures[0].contains("missing_after_install"));
        assert!(!ui.source.background_transition_state().is_failed());
        assert!(ui.source.is_background_loading() && ui.source.startup_pending());
        assert!(sim.loading() && !sim.world_running());
        assert_eq!(
            campaign.reveal.as_ref().unwrap().background_deadline,
            deadline
        );

        backlog.set_waiting(0);
        for _ in 0..=super::MIN_REVEAL_FRAMES {
            if !super::advance_reveal(&mut campaign, Some(&backlog), &mut ui, &mut sim, None) {
                break;
            }
        }
        assert!(campaign.is_gameplay_ready() && !sim.loading());
        assert!(ui.source.background_transition_state().is_finished());
        assert_eq!(ui.source.loaded_map, campaign.loaded_map);
        assert!(ui.source.console_open() && !ui.source.startup_pending());
    }

    fn delayed_map_at_limit(
        map: &str,
        held: u16,
    ) -> (
        crate::campaign::Campaign,
        ui_host::Console,
        crate::gameplay::Gameplay,
        crate::simulation::Simulation,
    ) {
        let req = request(true);
        let mut campaign = crate::campaign::Campaign {
            loaded_map: Some(hl2_ui::console::GameMap::new(&req.game, &req.map)),
            ..Default::default()
        };
        let mut ui = ui_host::Console::new(Default::default());
        let mut game = crate::gameplay::Gameplay::synthetic(Default::default());
        let mut sim = simulation();
        sim.background_level = true;
        assert!(ui.source.submit(&format!("wait; map {map}")).is_empty());
        ui.source.queue_startup_commands(vec!["showconsole".into()]);
        super::start(&req, &mut ui);
        super::hold_reveal(req, &mut campaign, &mut sim);
        let reveal = campaign.reveal.as_mut().unwrap();
        reveal.held = held;
        // Test the frame bound independently of machine speed.
        reveal.background_deadline =
            Some(std::time::Instant::now() + std::time::Duration::from_secs(120));
        let effects = ui.source.tick(0.016);
        sim.console_effects(&mut ui, &mut game, effects);
        assert_eq!(ui.map_request.as_deref(), Some(map));
        (campaign, ui, game, sim)
    }

    #[test]
    fn valid_buffered_map_at_reveal_limit_starts_before_startup_commands() {
        let (mut campaign, mut ui, mut game, mut sim) =
            delayed_map_at_limit("next", super::MAX_BACKGROUND_FRAMES);
        let backlog = crate::rendering::variant_warmup::PipelineBacklog::default();
        backlog.set_waiting(1);
        assert!(!super::advance_reveal(
            &mut campaign,
            Some(&backlog),
            &mut ui,
            &mut sim,
            None
        ));
        assert!(ui.source.startup_pending() && !ui.source.console_open());
        assert!(sim.loading());

        // Just the header passes preflight. Observe dispatch without polling for a decoded map.
        let (mut options, _) = crate::Options::parse_from([], Default::default()).unwrap();
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("hl2-map-dispatch-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir_all(root.join("hl2/maps")).unwrap();
        std::fs::write(root.join("hl2/maps/next.bsp"), b"VBSP\x14\0\0\0").unwrap();
        options.game = root.clone();
        let started = crate::campaign::start_or_continue_job(
            &options,
            (&mut campaign, &mut ui, &mut game, &mut sim),
            None,
            (None, None, false),
        );
        let job = campaign.job.take();
        let request = job.map(|job| {
            job.result.cancel.cancel();
            let _ = job.result.wait();
            job.request
        });
        std::fs::remove_dir_all(&root).unwrap();
        assert!(started && campaign.failures.is_empty());
        let request = request.unwrap();
        assert!(request.direct && !request.background);
        assert_eq!(request.game, "hl2");
        assert_eq!(request.map, "next");
        assert!(campaign.reveal.is_none() && ui.map_request.is_none());
        assert!(sim.loading() && ui.source.modal_dialog_open());
        assert_eq!(ui.source.loading_dialog.as_ref().unwrap().map, "next");
        assert!(ui.source.startup_pending() && !ui.source.console_open());
    }

    #[test]
    fn repeated_rejected_maps_do_not_extend_the_background_reveal_limit() {
        use crate::campaign::Campaign;
        use crate::simulation::Simulation;
        use bevy::prelude::{App, Update};

        let (campaign, ui, game, sim) =
            delayed_map_at_limit("missing", super::MAX_BACKGROUND_FRAMES - 1);
        let (mut options, _) = crate::Options::parse_from([], Default::default()).unwrap();
        options.game = std::env::current_exe().unwrap();
        let backlog = crate::rendering::variant_warmup::PipelineBacklog::default();
        backlog.set_waiting(1);
        let mut app = App::new();
        crate::campaign::loading_owned_tests::init_map_assets(&mut app)
            .init_resource::<crate::Status>()
            .init_resource::<crate::rendering::actor_poses::ActorPoses>()
            .insert_resource(options)
            .insert_resource(campaign)
            .insert_resource(ui)
            .insert_resource(game)
            .insert_resource(sim)
            .insert_resource(backlog)
            .add_systems(Update, crate::campaign::poll);
        app.update();
        let first = app.world().resource::<Campaign>();
        assert_eq!(first.failures.len(), 1);
        assert_eq!(
            first.reveal.as_ref().unwrap().held,
            super::MAX_BACKGROUND_FRAMES
        );
        assert!(app.world().resource::<Simulation>().loading());
        {
            let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
            assert!(ui.source.is_background_loading() && ui.source.startup_pending());
            ui.map_request = Some("missing_again".into());
        }
        app.update();
        let campaign = app.world().resource::<Campaign>();
        assert_eq!(campaign.failures.len(), 2);
        assert!(campaign.failures[1].contains("missing_again"));
        assert!(campaign.is_gameplay_ready());
        assert!(!app.world().resource::<Simulation>().loading());
        let ui = app.world().resource::<ui_host::Console>();
        assert!(ui.source.background_transition_state().is_finished());
        assert!(ui.source.console_open() && !ui.source.startup_pending());
    }

    #[test]
    fn rapid_switch_back_reuses_installed_background_and_finishes_loading() {
        let mut campaign = crate::campaign::Campaign::default();
        campaign.last_event = Some(crate::campaign::MapLoaded {
            game: "hl2".into(),
            map: "background01".into(),
            background: true,
        });
        let mut ui = queued(true, "hl2", "background01");
        ui.source.start_background_loading("hl2", "background01");
        let mut sim = simulation();
        sim.loading = true;
        assert!(super::reuse_background(
            &request(true),
            &campaign,
            &mut ui,
            &mut sim,
            true
        ));
        assert!(!sim.loading);
        assert!(!ui.source.is_background_loading());
        assert!(!ui.source.is_loading());
        sim.loading = true;
        assert!(
            !super::reuse_background(&request(true), &campaign, &mut ui, &mut sim, false),
            "a cancelled or failed late-audio result requires a fresh load, not permanent silent reuse"
        );
        assert!(sim.loading);
        campaign.last_event.as_mut().unwrap().background = false;
        assert!(!super::reuse_background(
            &request(true),
            &campaign,
            &mut ui,
            &mut sim,
            true
        ));
    }
    #[test]
    fn newer_background_and_gameplay_requests_cancel_active_background_work() {
        use std::{sync::mpsc, time::Duration};
        for background in [true, false] {
            let (started_tx, started_rx) = mpsc::channel();
            let (finished_tx, finished_rx) = mpsc::channel();
            let work = crate::assets::work::Work::spawn("superseded-map-test", move |cancel| {
                started_tx.send(()).unwrap();
                while cancel.check().is_ok() {
                    std::thread::yield_now();
                }
                finished_tx.send(()).unwrap();
                cancel.check()?;
                unreachable!()
            })
            .unwrap();
            let token = work.cancel.clone();
            started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let mut campaign = crate::campaign::Campaign::default();
            campaign.job = Some(crate::campaign::Job {
                request: request(true),
                result: work,
                started: std::time::Instant::now(),
            });
            let mut ui = queued(background, "ep2", "ep2_background01");
            let _ = super::completed(&mut campaign, &mut ui);
            assert!(token.cancelled());
            finished_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert_eq!(ui.map_request.as_deref(), Some("ep2_background01"));
            assert!(campaign.failures.is_empty());
        }
    }
    #[test]
    fn direct_load_with_showconsole_keeps_simulation_paused_and_cursor_unlocked() {
        use bevy::window::{CursorGrabMode, CursorOptions};
        let mut gameplay_req = request(false);
        gameplay_req.map = "d1_trainstation_02".into();

        let mut ui = ui_host::Console::new(Default::default());
        ui.source
            .queue_startup_commands(vec!["showconsole".to_owned()]);
        let mut sim = simulation();
        let mut cursor = CursorOptions::default();
        super::finish_level_ui(
            &gameplay_req,
            "hl2",
            "d1_trainstation_02",
            &mut ui,
            &mut sim,
            Some(&mut cursor),
        );
        assert!(ui.source.console_open());
        assert!(ui.source.paused());
        assert!(sim.paused());
        assert_eq!(cursor.grab_mode, CursorGrabMode::None);
        assert!(cursor.visible);

        let mut plain_ui = ui_host::Console::new(Default::default());
        let mut plain_sim = simulation();
        let mut plain_cursor = CursorOptions::default();
        super::finish_level_ui(
            &gameplay_req,
            "hl2",
            "d1_trainstation_02",
            &mut plain_ui,
            &mut plain_sim,
            Some(&mut plain_cursor),
        );
        assert!(!plain_sim.paused());
        assert_eq!(plain_cursor.grab_mode, CursorGrabMode::Locked);
        assert!(!plain_cursor.visible);
    }
}
