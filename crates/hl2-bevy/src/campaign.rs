//! Asynchronous owned-map loading. Keep the current world intact until decoding succeeds.
use crate::{Options, StartupAssets, Status, assets, gameplay, simulation, ui_host};
use bevy::{
    prelude::*,
    window::{CursorOptions, PrimaryWindow},
};

#[derive(Component)]
pub(crate) struct MapOwned;

/// Observable completion marker recorded when a map has finished loading and is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapLoaded {
    /// Installation folder of the map's game (`hl2`, `lostcoast`, ...).
    pub game: String,
    pub map: String,
    pub background: bool,
}

struct Request {
    map: String,
    /// Installation folder of the map's game (`hl2`, `lostcoast`, ...).
    game: String,
    explicit_game: bool,
    landmark: String,
    transfer: Option<hl2_simulation::campaign::Transfer>,
    direct: bool,
    /// Load as the main-menu background level (menu shown, HUD hidden).
    background: bool,
}
mod load_times;
mod loading;
#[cfg(test)]
mod loading_owned_tests;
#[cfg(test)]
mod new_game_owned_tests;
mod not_loaded;

type ResultSlot = assets::work::Work<assets::LoadedMap>;
struct Job {
    request: Request,
    result: ResultSlot,
    started: std::time::Instant,
}
#[derive(Resource, Default)]
pub struct Campaign {
    mounted_game: Option<(String, std::sync::Arc<source_assets::vpk::Vfs>)>,
    audio_reuse: std::sync::Arc<crate::audio::reuse::AudioReuse>,
    job: Option<Job>,
    pub metadata: serde_json::Value,
    /// The currently active, fully loaded map and its game.
    pub loaded_map: Option<hl2_ui::console::GameMap>,
    pub last_event: Option<MapLoaded>,
    history: Vec<serde_json::Value>,
    failures: Vec<String>,
    loading_frames: u64,
    /// A newly installed map still behind the loading screen (`loading::hold_reveal`).
    reveal: Option<loading::Reveal>,
    settling: Option<load_times::Settling>,
}
impl Campaign {
    pub(crate) fn with_mount(loaded: &assets::LoadedMap) -> Self {
        Self {
            mounted_game: Some((loaded.game.clone(), loaded.vfs.clone())),
            ..default()
        }
    }
    #[cfg(test)]
    pub fn new(loaded: &assets::LoadedMap) -> Self {
        let name = loaded.world.name.clone();
        Self {
            metadata: assets::map_metadata(loaded),
            loaded_map: Some(hl2_ui::console::GameMap::new(&loaded.game, &name)),
            last_event: Some(MapLoaded {
                game: loaded.game.clone(),
                map: name,
                background: false,
            }),
            ..Self::with_mount(loaded)
        }
    }
    /// Whether map loading has finished and the map is in an observable gameplay-ready state.
    pub fn is_gameplay_ready(&self) -> bool {
        self.job.is_none() && self.reveal.is_none() && self.loaded_map.is_some()
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"loading":self.job.as_ref().map(|j|&j.request.map),"loading_frames":self.loading_frames,"audio_reuse":self.audio_reuse.report(),
            "active_map":self.metadata["map"],"loaded_map":self.loaded_map.as_ref().map(|m| &m.map),"loaded_game":self.loaded_map.as_ref().map(|m| &m.game),"gameplay_ready":self.is_gameplay_ready(),"last_event":self.last_event.as_ref().map(|e| &e.map),"last_event_game":self.last_event.as_ref().map(|e| &e.game),"failures":self.failures,
            "history":self.history,
            "limitations":"Only companions and physics props transfer with the player. General save and restore and full campaign progression remain unfinished."})
    }
}
type Host<'w> = (
    Res<'w, Options>,
    ResMut<'w, Campaign>,
    ResMut<'w, ui_host::Console>,
    ResMut<'w, gameplay::Gameplay>,
    ResMut<'w, simulation::Simulation>,
    Option<ResMut<'w, crate::visibility::SourceVisibility>>,
    Option<Res<'w, crate::audio::deferred::PendingAudio>>,
    Option<Res<'w, crate::audio::Audio>>,
    Option<Res<'w, crate::TextureCaps>>,
    Option<Res<'w, crate::rendering::variant_warmup::PipelineBacklog>>,
);
fn next_map_request(
    options: &Options,
    campaign: &Campaign,
    ui: &mut ui_host::Console,
    game: &mut gameplay::Gameplay,
) -> Option<Request> {
    let background = std::mem::take(&mut ui.background_request);
    let requested_game = ui.map_request_game.take();
    let current_game = campaign.loaded_map.as_ref().map(|m| m.game.clone());
    // Menu backgrounds name their game and level transitions stay in the running game;
    // a bare gameplay map (`map`, `--map`, respawn) resolves and validates inside `activate_request`.
    ui.map_request
        .take()
        .map(|map| {
            let explicit_game = requested_game.is_some();
            let game = requested_game.unwrap_or_else(|| {
                if background {
                    source_assets::install::game_for_map(
                        &options.game,
                        &map,
                        current_game.as_deref(),
                    )
                    .unwrap_or_else(|| source_assets::install::BASE_GAME.to_owned())
                } else {
                    String::new()
                }
            });
            Request {
                game,
                explicit_game,
                map,
                landmark: String::new(),
                transfer: None,
                direct: true,
                background,
            }
        })
        .or_else(|| {
            game.scene.transition.take().map(|(map, landmark)| Request {
                map,
                game: current_game
                    .clone()
                    .unwrap_or_else(|| source_assets::install::BASE_GAME.to_owned()),
                explicit_game: true,
                landmark,
                transfer: None,
                direct: false,
                background: false,
            })
        })
}

/// Keeps a running job's gameplay request, or activates the next map request. `false` when
/// there is nothing to wait for this frame.
fn start_or_continue_job(
    options: &Options,
    (campaign, ui, game, sim): (
        &mut Campaign,
        &mut ui_host::Console,
        &mut gameplay::Gameplay,
        &mut simulation::Simulation,
    ),
    visibility: Option<&mut crate::visibility::SourceVisibility>,
    audio: (
        Option<&crate::audio::Audio>,
        Option<&crate::audio::deferred::PendingAudio>,
        bool,
    ),
) -> bool {
    if let Some(job) = &campaign.job {
        loading::preserve_gameplay_request(&job.request, ui);
        return true;
    }
    let Some(mut request) = next_map_request(options, campaign, ui, game) else {
        return false;
    };
    if !request.direct {
        let mut visibility = visibility;
        let rows = hl2_simulation::campaign::landmark(&game.world, &request.landmark)
            .and_then(|p| visibility.as_deref_mut()?.actor_rows([p]));
        request.transfer = hl2_simulation::campaign::Transfer::capture(
            &game.world,
            &game.scene,
            &game.ai,
            &sim.physics,
            &request.landmark,
            |low, high| {
                Some(
                    visibility
                        .as_deref_mut()?
                        .actor_visible(rows.as_ref()?, low, high),
                )
            },
        );
    }
    loading::activate_request(request, options, campaign, ui, game, sim, audio)
}

fn ready_map(
    campaign: &mut Campaign,
    ui: &mut ui_host::Console,
    sim: &mut simulation::Simulation,
    options: &Options,
) -> Option<(Job, assets::LoadedMap)> {
    let (job, result) = loading::completed(campaign, ui)?;
    if job.result.cancel.cancelled() {
        return None;
    }
    if loading::superseded(&job.request, ui) {
        if let Err(error) = result {
            ui.source.log(&error);
            campaign.failures.push(error);
        }
        return None;
    }
    let loaded = match result {
        Ok(loaded) => loaded,
        Err(error) => {
            loading::failed(&job.request, error, options, campaign, ui, sim);
            return None;
        }
    };
    Some((job, loaded))
}

fn arrival_report(loaded: &assets::LoadedMap) -> Vec<serde_json::Value> {
    let game = &loaded.gameplay;
    game.scene
        .arrivals
        .iter()
        .map(|(&id, home)| {
            let entity = &loaded.world.entities[id];
            let state = &game.scene.states[id];
            let body = loaded
                .physics
                .as_ref()
                .and_then(|p| p.body_state(p.entity_body(id)?));
            serde_json::json!({
                "id":id,"home":home,"class":entity.class(),"name":entity.get("targetname"),
                "origin":body.as_ref().map_or(state.origin, |b| b.position).to_array(),
                "velocity":body.map(|b| b.velocity.to_array()),"value":state.value,
                "weapon":game.ai.weapon_class(id),"squad":game.ai.actors.get(&id).and_then(|actor| actor.squad.as_deref()),
                "active":state.is_visible() && !state.dead()
            })
        })
        .collect()
}

pub fn poll(
    mut commands: Commands,
    (
        options,
        mut campaign,
        mut ui,
        mut game,
        mut sim,
        mut visibility,
        pending_audio,
        audio,
        texture_caps,
        backlog,
    ): Host,
    mut assets: StartupAssets,
    old_draws: Query<Entity, With<MapOwned>>,
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
    status: Res<Status>,
    frame: Option<Res<crate::video::GameFrame>>,
) {
    if loading::advance_reveal(
        &mut campaign,
        backlog.as_deref(),
        &mut ui,
        &mut sim,
        windows.single_mut().ok().as_deref_mut(),
    ) {
        return;
    }
    load_times::settle(&mut campaign, backlog.as_deref());
    let audio = (
        audio.as_deref(),
        pending_audio.as_deref(),
        texture_caps.as_deref().is_some_and(|c| c.bc),
    );
    if !start_or_continue_job(
        &options,
        (&mut campaign, &mut ui, &mut game, &mut sim),
        visibility.as_deref_mut(),
        audio,
    ) {
        // A rejected command can leave the installed background under its own cover.
        // Count this update once, even if a command arrives on every remaining frame.
        if campaign.reveal.is_some() {
            loading::advance_reveal(&mut campaign, backlog.as_deref(), &mut ui, &mut sim, None);
        }
        return;
    }
    let Some((job, mut loaded)) = ready_map(&mut campaign, &mut ui, &mut sim, &options) else {
        return;
    };
    let previous_eye = glam::Vec3::from_array(sim.eye().to_array());
    let eye = arrival_eye(
        &job.request,
        &options,
        &game.world,
        &loaded.world,
        previous_eye,
    );
    let moved = (&sim.physics, eye - previous_eye);
    loading::carry_state(&job.request, &mut loaded, &mut game, moved);
    loaded.gameplay.consume_attacks();
    let not_loaded = not_loaded::of(&campaign.metadata, audio.0.map(crate::audio::Audio::errors));
    campaign.history.push(serde_json::json!({"from":game.world.name,"to":loaded.world.name,"direct":job.request.direct,"landmark":job.request.landmark,
        "arrivals":arrival_report(&loaded),"previous_eye":previous_eye.to_array(),"arrival_eye":eye.to_array(),"inventory":loaded.gameplay.inventory,"previous_time":game.scene.time,
        "not_loaded":not_loaded}));
    loading::record_loaded(&mut campaign, &loaded, &job);
    ui.exec_vfs = Some(loaded.vfs.clone());
    for entity in &old_draws {
        commands.entity(entity).try_despawn();
    }
    loading::install_view(&job.request, &options, &mut loaded, &mut sim, eye);
    loading::hold_reveal(job.request, &mut campaign, &mut sim);
    ui.source
        .log(format!("Loaded {}/{}", loaded.game, loaded.world.name));
    let install_times = crate::map_install::install_loaded_map(
        loaded,
        &mut commands,
        &mut assets,
        &status,
        &options,
        (
            ui.source.config.video.texture_sampling(),
            campaign.audio_reuse.clone(),
        ),
        frame.as_ref().map(|f| &f.image),
    );
    load_times::installed(&mut campaign, job.started, install_times);
    crate::capture::installed_frame(&mut commands, options.capture.as_ref());
}

fn arrival_eye(
    request: &Request,
    options: &Options,
    previous_world: &modkit_core::World,
    next_world: &modkit_core::World,
    previous_eye: glam::Vec3,
) -> glam::Vec3 {
    if request.direct {
        options
            .position
            .map(|p| glam::Vec3::from_array(p.to_array()))
            .unwrap_or(next_world.spawn().0)
    } else {
        hl2_simulation::campaign::arrival(
            previous_world,
            next_world,
            previous_eye,
            &request.landmark,
        )
    }
}

/// Player-owned transient state survives changelevel, but fresh direct loads start anew.
fn carry_player_state(next: &mut gameplay::Gameplay, game: &mut gameplay::Gameplay) {
    next.player_damage = std::mem::take(&mut game.player_damage);
    next.player_damage
        .rebase_clock(game.scene.time, next.scene.time);
    // His pace belongs to the suit's power: a sprint that nobody ends would drain it for good.
    next.body = std::mem::take(&mut game.body).carried();
    next.suit = std::mem::take(&mut game.suit);
    next.suit.rebase_clock(game.scene.time, next.scene.time);
    next.scene.flashlight = std::mem::take(&mut game.scene.flashlight);
    next.scene
        .flashlight
        .rebase_clock(game.scene.time, next.scene.time);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::window::WindowResolution;

    pub(super) fn test_options(game: &std::path::Path) -> crate::Options {
        let args = [
            "--no-setup".to_owned(),
            "--game".to_owned(),
            game.to_string_lossy().to_string(),
        ];
        let (options, installation) =
            crate::Options::parse_from(args, Default::default()).expect("valid options");
        options
            .finish_startup(installation)
            .expect("fixture installation")
    }

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn headless_bevy_app_submenu_entry_switches_background_map_and_scene() {
        let game = source_assets::install::discover().expect("owned install");
        let mut app = App::new();
        let options = test_options(&game);
        super::loading_owned_tests::init_map_assets(&mut app)
            .init_resource::<crate::Status>()
            .init_resource::<crate::rendering::actor_poses::ActorPoses>()
            .insert_resource(options)
            .insert_resource(Campaign {
                loaded_map: Some(hl2_ui::console::GameMap::new("hl2", "background01")),
                last_event: Some(MapLoaded {
                    game: "hl2".into(),
                    map: "background01".into(),
                    background: true,
                }),
                ..default()
            });

        let vfs = source_assets::vpk::Vfs::mount(&game).expect("mount game");
        let canvas = source_ui::canvas::Canvas::default();
        let mut console = hl2_ui::console::Console::load(&vfs, canvas);
        console.loaded_map = Some(hl2_ui::console::GameMap::new("hl2", "background01"));
        console.level_loaded(true);

        let sim = simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        );
        let gameplay = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        let ui = ui_host::Console::new(console);

        app.insert_resource(sim)
            .insert_resource(gameplay)
            .insert_resource(ui);

        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(1024, 768),
                ..default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ));

        let initial_scene_entity = app.world_mut().spawn(MapOwned).id();

        app.add_systems(Update, poll);
        app.add_systems(
            PostUpdate,
            (
                crate::rendering::present_entities,
                crate::sky::present.run_if(resource_exists::<crate::sky::Sky>),
                crate::effects::present.run_if(resource_exists::<crate::effects::Effects>),
            ),
        );

        // 1. Initial state assertion
        {
            let ui = app.world().resource::<ui_host::Console>();
            assert_eq!(ui.source.menu_category(), "main");
            assert_eq!(
                ui.source.loaded_map,
                Some(hl2_ui::console::GameMap::new("hl2", "background01"))
            );
            let campaign = app.world().resource::<Campaign>();
            assert_eq!(
                campaign.loaded_map,
                Some(hl2_ui::console::GameMap::new("hl2", "background01"))
            );
        }

        // 2. Enter Episode One submenu (row 1: SwitchExpansion episodic)
        let effects = {
            let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
            ui.source.activate_menu(1)
        };
        assert!(
            effects.contains(&hl2_ui::console::Effect::MainMenuMap(
                hl2_ui::console::GameMap::new("episodic", "ep1_background01")
            )),
            "Effect::MainMenuMap emitted for ep1_background01"
        );

        // Route effects to simulation
        let mut pending_effects = Some(effects);
        app.world_mut()
            .run_system_once(
                move |mut sim: ResMut<simulation::Simulation>,
                      mut ui: ResMut<ui_host::Console>,
                      mut game: ResMut<crate::gameplay::Gameplay>| {
                    if let Some(effects) = pending_effects.take() {
                        sim.console_effects(&mut ui, &mut game, effects);
                    }
                },
            )
            .unwrap();

        // 3. Assert background state changes before tick
        {
            let ui = app.world().resource::<ui_host::Console>();
            let sim = app.world().resource::<simulation::Simulation>();
            assert_eq!(ui.source.menu_category(), "episodic");
            assert_eq!(
                ui.source.config.gameplay.background_map.as_deref(),
                Some("ep1_background01"),
                "persisted background map setting updated to ep1_background01"
            );
            assert!(ui.background_request);
            assert_eq!(ui.map_request.as_deref(), Some("ep1_background01"));
            assert_eq!(ui.map_request_game.as_deref(), Some("episodic"));
            assert!(sim.loading());
        }

        // Check the menu wait after the worker consumes the pending-request flag.
        loading::exercise_menu_wait_during_worker(&mut app);
        let mut completed = false;
        for _ in 0..100 {
            app.update();
            let campaign = app.world().resource::<Campaign>();
            if campaign.is_gameplay_ready()
                && campaign.loaded_map.as_ref()
                    == Some(&hl2_ui::console::GameMap::new(
                        "episodic",
                        "ep1_background01",
                    ))
            {
                completed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(
            completed,
            "background map load completed asynchronously in headless app"
        );

        // 5. Assert completion and that scene swapped
        {
            let campaign = app.world().resource::<Campaign>();
            assert_eq!(
                campaign.loaded_map,
                Some(hl2_ui::console::GameMap::new(
                    "episodic",
                    "ep1_background01"
                ))
            );
            assert_eq!(
                campaign.last_event,
                Some(MapLoaded {
                    game: "episodic".into(),
                    map: "ep1_background01".into(),
                    background: true,
                })
            );

            let ui = app.world().resource::<ui_host::Console>();
            assert_eq!(
                ui.source.loaded_map,
                Some(hl2_ui::console::GameMap::new(
                    "episodic",
                    "ep1_background01"
                ))
            );
            assert_eq!(ui.source.menu_category(), "episodic");
            assert!(!ui.source.is_loading());

            let sim = app.world().resource::<simulation::Simulation>();
            assert!(!sim.loading());

            // Assert active background scene entities swapped
            assert!(
                app.world().get_entity(initial_scene_entity).is_err(),
                "old background scene entity despawned"
            );

            let mut query = app.world_mut().query_filtered::<Entity, With<MapOwned>>();
            let current_scene_entities: Vec<Entity> = query.iter(app.world()).collect();
            assert!(
                !current_scene_entities.is_empty(),
                "new background scene entities spawned with MapOwned"
            );
            assert!(
                !current_scene_entities.contains(&initial_scene_entity),
                "new background scene replaced the initial scene"
            );
        }

        // 6. From Episode One, switch to Lost Coast
        let ep1_scene_entity = {
            let mut query = app.world_mut().query_filtered::<Entity, With<MapOwned>>();
            query.iter(app.world()).next().expect("ep1 scene entity")
        };
        // In episodic submenu, row 5 is Back to main
        let back_effects = {
            let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
            ui.source.activate_menu(5)
        };
        assert!(
            !back_effects
                .iter()
                .any(|e| matches!(e, hl2_ui::console::Effect::MainMenuMap(_))),
            "Back button does not trigger redundant map reload"
        );

        // In main menu: row 4 is EXTRAS
        let _ = {
            let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
            ui.source.activate_menu(4)
        };
        // In extras: row 0 is LOST COAST (SwitchExpansion lostcoast)
        let lc_effects = {
            let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
            ui.source.activate_menu(0)
        };
        assert!(
            lc_effects.contains(&hl2_ui::console::Effect::MainMenuMap(
                hl2_ui::console::GameMap::new("lostcoast", "background01")
            )),
            "Effect::MainMenuMap emitted for lostcoast/background01"
        );
        let mut pending_effects = Some(lc_effects);
        app.world_mut()
            .run_system_once(
                move |mut sim: ResMut<simulation::Simulation>,
                      mut ui: ResMut<ui_host::Console>,
                      mut game: ResMut<crate::gameplay::Gameplay>| {
                    if let Some(effects) = pending_effects.take() {
                        sim.console_effects(&mut ui, &mut game, effects);
                    }
                },
            )
            .unwrap();

        assert_eq!(
            app.world()
                .resource::<ui_host::Console>()
                .source
                .config
                .gameplay
                .background_map
                .as_deref(),
            Some("background01"),
            "persisted background map updated to Lost Coast's background01"
        );
        assert_eq!(
            app.world()
                .resource::<ui_host::Console>()
                .source
                .config
                .gameplay
                .background_game
                .as_deref(),
            Some("lostcoast")
        );

        let mut completed = false;
        for _ in 0..100 {
            app.update();
            let campaign = app.world().resource::<Campaign>();
            if campaign.is_gameplay_ready()
                && campaign.loaded_map.as_ref()
                    == Some(&hl2_ui::console::GameMap::new("lostcoast", "background01"))
            {
                completed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(
            completed,
            "lostcoast background map load completed asynchronously in headless app"
        );

        {
            let campaign = app.world().resource::<Campaign>();
            assert_eq!(
                campaign.loaded_map,
                Some(hl2_ui::console::GameMap::new("lostcoast", "background01"))
            );
            assert_eq!(
                campaign.last_event,
                Some(MapLoaded {
                    game: "lostcoast".into(),
                    map: "background01".into(),
                    background: true,
                })
            );

            // Assert active background scene entities swapped again
            assert!(
                app.world().get_entity(ep1_scene_entity).is_err(),
                "ep1 scene entity despawned on lost coast load"
            );
        }
    }

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn headless_bevy_app_ep2_submenu_entry_switches_background_map() {
        let game = source_assets::install::discover().expect("owned install");
        let mut app = App::new();
        let options = test_options(&game);
        super::loading_owned_tests::init_map_assets(&mut app)
            .init_resource::<crate::Status>()
            .init_resource::<crate::rendering::actor_poses::ActorPoses>()
            .insert_resource(options)
            .insert_resource(Campaign {
                loaded_map: Some(hl2_ui::console::GameMap::new("hl2", "background01")),
                last_event: Some(MapLoaded {
                    game: "hl2".into(),
                    map: "background01".into(),
                    background: true,
                }),
                ..default()
            });

        let vfs = source_assets::vpk::Vfs::mount(&game).expect("mount game");
        let canvas = source_ui::canvas::Canvas::default();
        let mut console = hl2_ui::console::Console::load(&vfs, canvas);
        console.loaded_map = Some(hl2_ui::console::GameMap::new("hl2", "background01"));
        console.level_loaded(true);

        let sim = simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        );
        let gameplay = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        let ui = ui_host::Console::new(console);

        app.insert_resource(sim)
            .insert_resource(gameplay)
            .insert_resource(ui);

        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(1024, 768),
                ..default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ));

        let initial_scene_entity = app.world_mut().spawn(MapOwned).id();
        app.add_systems(Update, poll);
        app.add_systems(
            PostUpdate,
            (
                crate::rendering::present_entities,
                crate::sky::present.run_if(resource_exists::<crate::sky::Sky>),
                crate::effects::present.run_if(resource_exists::<crate::effects::Effects>),
            ),
        );

        // Enter Episode Two submenu (row 2: SwitchExpansion ep2)
        let effects = {
            let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
            ui.source.activate_menu(2)
        };
        assert!(
            effects.contains(&hl2_ui::console::Effect::MainMenuMap(
                hl2_ui::console::GameMap::new("ep2", "ep2_background01")
            )),
            "Effect::MainMenuMap emitted for ep2_background01"
        );
        let mut pending_effects = Some(effects);
        app.world_mut()
            .run_system_once(
                move |mut sim: ResMut<simulation::Simulation>,
                      mut ui: ResMut<ui_host::Console>,
                      mut game: ResMut<crate::gameplay::Gameplay>| {
                    if let Some(effects) = pending_effects.take() {
                        sim.console_effects(&mut ui, &mut game, effects);
                    }
                },
            )
            .unwrap();

        let mut completed = false;
        for _ in 0..100 {
            app.update();
            let campaign = app.world().resource::<Campaign>();
            if campaign.is_gameplay_ready()
                && campaign.loaded_map.as_ref()
                    == Some(&hl2_ui::console::GameMap::new("ep2", "ep2_background01"))
            {
                completed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(
            completed,
            "ep2 background map load completed asynchronously in headless app"
        );

        let campaign = app.world().resource::<Campaign>();
        assert_eq!(
            campaign.loaded_map,
            Some(hl2_ui::console::GameMap::new("ep2", "ep2_background01"))
        );
        assert_eq!(
            campaign.last_event,
            Some(MapLoaded {
                game: "ep2".into(),
                map: "ep2_background01".into(),
                background: true,
            })
        );
        assert!(
            app.world().get_entity(initial_scene_entity).is_err(),
            "initial scene entity despawned on ep2 background map load"
        );
    }

    #[test]
    fn headless_bevy_app_background_map_failure_logs_warning_and_does_not_crash() {
        let mut app = App::new();
        let temp = std::env::temp_dir().join(format!("hl2_mock_install_{}", std::process::id()));
        let _ = std::fs::create_dir_all(temp.join("hl2"));
        let _ = std::fs::write(
            temp.join("hl2/gameinfo.txt"),
            b"\"GameInfo\" { \"game\" \"Half-Life 2\" }",
        );
        // The launch check needs the shared content a real installation always has.
        for file in [
            "scripts/game_sounds_manifest.txt",
            "resource/ClientScheme.res",
            "models/weapons/v_pistol.mdl",
        ] {
            let path = temp.join("hl2").join(file);
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let _ = std::fs::write(path, b"fixture");
        }
        let options = test_options(&temp);
        super::loading_owned_tests::init_map_assets(&mut app)
            .init_resource::<crate::Status>()
            .init_resource::<crate::rendering::actor_poses::ActorPoses>()
            .insert_resource(options)
            .insert_resource(Campaign {
                loaded_map: Some(hl2_ui::console::GameMap::new("hl2", "background01")),
                ..default()
            });

        let mut console = hl2_ui::console::Console::default();
        console.loaded_map = Some(hl2_ui::console::GameMap::new("hl2", "background01"));
        console.level_loaded(true);

        let sim = simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        );
        let gameplay = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        let mut ui = ui_host::Console::new(console);
        ui.map_request = Some("invalid_nonexistent_background_map".into());
        ui.background_request = true;

        app.insert_resource(sim)
            .insert_resource(gameplay)
            .insert_resource(ui);

        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(1024, 768),
                ..default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ));

        app.add_systems(Update, poll);
        app.add_systems(
            PostUpdate,
            (
                crate::rendering::present_entities,
                crate::sky::present.run_if(resource_exists::<crate::sky::Sky>),
                crate::effects::present.run_if(resource_exists::<crate::effects::Effects>),
            ),
        );

        // Run updates until worker fails
        let mut failed = false;
        for _ in 0..50 {
            app.update();
            let campaign = app.world().resource::<Campaign>();
            if campaign.job.is_none() && !campaign.failures.is_empty() {
                failed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(failed, "background failure detected");

        let campaign = app.world().resource::<Campaign>();
        assert!(
            campaign
                .failures
                .iter()
                .any(|f| f
                    .contains("Warning: background map invalid_nonexistent_background_map failed")),
            "warning recorded in campaign.failures"
        );

        let ui = app.world().resource::<ui_host::Console>();
        assert!(
            ui.source.shell.panel.output.iter().any(|line| line
                .contains("Warning: background map invalid_nonexistent_background_map failed")),
            "warning logged to console"
        );
        assert!(!ui.source.is_loading());
        assert_eq!(ui.source.mode(), hl2_ui::console::Mode::MainMenu);
    }

    #[test]
    fn missing_console_map_logs_error_without_opening_loading_dialog() {
        let mut app = App::new();
        let temp =
            std::env::temp_dir().join(format!("hl2_missing_map_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        for file in [
            "hl2/gameinfo.txt",
            "hl2/scripts/game_sounds_manifest.txt",
            "hl2/resource/ClientScheme.res",
            "hl2/models/weapons/v_pistol.mdl",
            "hl2/maps/d2_coast_02.bsp",
        ] {
            let path = temp.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let bytes: &[u8] = if file.ends_with("gameinfo.txt") {
                b"\"GameInfo\" { \"game\" \"Half-Life 2\" }"
            } else if file.ends_with(".bsp") {
                b""
            } else {
                b"fixture"
            };
            std::fs::write(path, bytes).unwrap();
        }
        let options = test_options(&temp);
        super::loading_owned_tests::init_map_assets(&mut app)
            .init_resource::<crate::Status>()
            .init_resource::<crate::rendering::actor_poses::ActorPoses>()
            .insert_resource(options)
            .insert_resource(Campaign {
                loaded_map: Some(hl2_ui::console::GameMap::new("hl2", "background01")),
                ..default()
            });

        let mut console = hl2_ui::console::Console::default();
        console.loaded_map = Some(hl2_ui::console::GameMap::new("hl2", "background01"));
        console.level_loaded(true);
        console.toggle();
        assert_eq!(console.mode(), hl2_ui::console::Mode::Console);

        let sim = simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        );
        let gameplay = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        let ui = ui_host::Console::new(console);
        app.insert_resource(sim)
            .insert_resource(gameplay)
            .insert_resource(ui)
            .add_systems(Update, poll);

        for (bad_map, expected) in [
            (
                "d1_t",
                "CModelLoader::Map_IsValid:  No such map 'maps/d1_t.bsp'",
            ),
            (
                "d2_coast_02",
                "CModelLoader::Map_IsValid: 'maps/d2_coast_02.bsp' is not a valid BSP file",
            ),
        ] {
            let mut pending_effects = Some({
                let mut ui = app.world_mut().resource_mut::<ui_host::Console>();
                ui.source.submit(&format!("map {bad_map}"))
            });
            app.world_mut()
                .run_system_once(
                    move |mut sim: ResMut<simulation::Simulation>,
                          mut ui: ResMut<ui_host::Console>,
                          mut game: ResMut<crate::gameplay::Gameplay>| {
                        if let Some(effects) = pending_effects.take() {
                            sim.console_effects(&mut ui, &mut game, effects);
                        }
                    },
                )
                .unwrap();
            app.update();

            let ui = app.world().resource::<ui_host::Console>();
            assert!(ui.source.loading_dialog.is_none());
            assert_eq!(ui.source.mode(), hl2_ui::console::Mode::Console);
            let last = ui.source.shell.panel.output.back().unwrap();
            assert_eq!(last.level, source_ui::console::panel::Level::Error);
            assert_eq!(last.text, expected);

            let sim = app.world().resource::<simulation::Simulation>();
            assert!(!sim.loading());
            let campaign = app.world().resource::<Campaign>();
            assert!(campaign.job.is_none());
            assert_eq!(
                campaign.loaded_map,
                Some(hl2_ui::console::GameMap::new("hl2", "background01"))
            );
        }
        let _ = std::fs::remove_dir_all(&temp);
    }
}

#[cfg(test)]
mod flashlight_tests {
    use super::*;
    use hl2_simulation::{flashlight::Context, physics::Physics, suit_power::SPRINT_START};
    use modkit_core::movement::{Input, Player, TICK};

    /// Somebody in the suit who runs over a field.
    struct Runner {
        game: gameplay::Gameplay,
        physics: Physics,
        player: Player,
    }

    impl Runner {
        fn new(time: f64) -> Self {
            let mut game = gameplay::Gameplay::synthetic(Default::default());
            game.scene.time = time;
            game.inventory.suit = true;
            let mut player = Player::new(glam::Vec3::Z * 64.);
            player.velocity = glam::Vec3::X * 200.;
            Self {
                game,
                physics: Physics::new(&Default::default()),
                player,
            }
        }

        /// So many ticks with the sprint key up or down; whether he sprints after them.
        fn run(&mut self, ticks: usize, sprint: bool) -> bool {
            let mut sprints = false;
            for _ in 0..ticks {
                let context = Context {
                    suit: true,
                    now: self.game.scene.time,
                    ..Default::default()
                };
                (self.game.scene.flashlight).step(0, true, Some(TICK), context);
                let input = Input {
                    sprint,
                    ..Default::default()
                };
                sprints = (self.game)
                    .before_move(input, &self.player, &self.physics, true)
                    .sprint;
                self.game.scene.time += f64::from(TICK);
            }
            sprints
        }

        fn power(&mut self) -> f32 {
            self.game.scene.flashlight.power().unwrap().power
        }

        fn starts_heard(&self) -> usize {
            let sounds = self.game.scene.sounds.iter();
            sounds.filter(|sound| sound.name == SPRINT_START).count()
        }
    }

    #[test]
    fn a_sprint_goes_on_over_a_level_change_and_ends_with_the_key() {
        // Ticks for which the key stays down on the new map; 0: it came up while that loaded.
        for held in [0, 10] {
            let mut old = Runner::new(100.);
            assert!(!old.run(1, false) && old.run(200, true));
            assert_eq!(old.starts_heard(), 1);
            let before = old.power();
            assert!((60. ..65.).contains(&before), "{before}");

            let mut next = Runner::new(0.);
            carry_player_state(&mut next.game, &mut old.game);
            if held > 0 {
                assert!(next.run(held, true), "the held key sprints on");
            }
            assert!(!next.run(1, false), "and ends it when it comes up");
            assert_eq!(next.starts_heard(), 0, "no second start");
            // What the way and the end of the sprint cost, no more.
            let left = next.power();
            let spent = before - left;
            let expected = 12.5 * TICK * held as f32 + 1.25;
            assert!((spent - expected).abs() < 0.4, "{held}: {spent}");

            // Half a second later it fills again, 12.5 a second.
            next.run((0.4 / TICK) as usize, false);
            assert_eq!(next.power(), left);
            next.run((2.1 / TICK) as usize, false);
            let filled = next.power() - left;
            assert!((24. ..27.).contains(&filled), "{held}: {filled}");
            // A fresh press starts a fresh sprint.
            assert!(next.run(1, true));
            assert_eq!(next.starts_heard(), 1);
        }
    }

    #[test]
    fn power_that_ran_out_before_the_change_comes_back_after_it() {
        let mut old = Runner::new(100.);
        old.run(1, false);
        assert!(!old.run((9. / TICK) as usize, true), "eight seconds");
        let mut next = Runner::new(0.);
        carry_player_state(&mut next.game, &mut old.game);
        // The key is still down: that starts nothing, and nothing is spent.
        assert!(!next.run((2. / TICK) as usize, true));
        assert!(next.power() > 20., "{}", next.power());
        next.run(1, false);
        assert!(next.run(1, true), "a fresh press");
    }

    #[test]
    fn campaign_carries_flashlight_permissions_power_and_rebases_the_clock() {
        let mut old = gameplay::Gameplay::synthetic(Default::default());
        old.scene.time = 100.;
        let context = Context {
            suit: true,
            now: 100.,
            ..Default::default()
        };
        old.scene.flashlight.step(1, true, Some(1.), context);
        old.scene.flashlight.request_enabled(false);
        old.scene.flashlight.step(0, true, None, context);
        let power = old.scene.flashlight.state().unwrap().battery;
        let mut next = gameplay::Gameplay::synthetic(Default::default());
        assert!(
            next.scene.flashlight.state().is_none(),
            "direct loads get fresh player state"
        );
        carry_player_state(&mut next, &mut old);
        assert!(old.scene.flashlight.state().is_none());
        let state = next.scene.flashlight.state().unwrap();
        assert!(state.disabled && !state.on);
        assert_eq!(state.battery, power);
        let context = Context {
            now: 0.25,
            ..context
        };
        assert_eq!(
            next.scene
                .flashlight
                .step(1, true, Some(0.), context)
                .battery,
            power
        );
    }
}
