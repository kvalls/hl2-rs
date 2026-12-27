use super::State;
use crate::viewmodel::ViewmodelDebug;
impl State {
    pub(super) fn viewmodel_debug_mode(
        &mut self,
        sim: &mut hl2_bevy::simulation::Simulation,
        ui: &mut hl2_bevy::ui_host::Console,
        on: bool,
    ) {
        if !on {
            {
                self.viewmodel_debug = ViewmodelDebug::default();
            }
            ui.source.log("viewmodel_debug_mode 0");
        } else if sim.loading || sim.background_level {
            ui.source
                .log("viewmodel_debug_mode needs a loaded gameplay map; start or load one first.");
        } else {
            self.background_debug.enabled = false;
            ui.source.presentation.capture_menu_navigation = false;
            self.viewmodel_debug.enabled = true;
            ui.source.log("viewmodel_debug_mode 1");
        }
    }
    pub(super) fn viewmodel_tweak_reset(
        &mut self,
        _sim: &mut hl2_bevy::simulation::Simulation,
        ui: &mut hl2_bevy::ui_host::Console,
    ) {
        if self.viewmodel_debug.enabled {
            self.viewmodel_debug.reset_pending = true;
            ui.source.log("viewmodel_tweak_reset");
        } else {
            ui.source
                .log("viewmodel_tweak_reset needs viewmodel_debug_mode 1.");
        }
    }
    pub(super) fn apply_background_debug_effect(
        &mut self,
        sim: &mut hl2_bevy::simulation::Simulation,
        ui: &mut hl2_bevy::ui_host::Console,
        effect: crate::commands::Request,
    ) {
        use crate::commands::Request as Effect;
        let aspect = sim
            .frame_size
            .map_or(4. / 3., |s| s[0] as f32 / s[1].max(1) as f32);
        match effect {
            Effect::BackgroundDebugMode(on) => {
                if !on {
                    self.background_debug.enabled = false;
                    self.background_debug.fov = None;
                    ui.source.presentation.capture_menu_navigation = false;
                    ui.source.log("background_debug_mode 0");
                } else {
                    let can_enable =
                        sim.background_level || sim.loading || ui.source.has_background_context();
                    if !can_enable {
                        ui.source.log(
                            "background_debug_mode needs a background map or loading blur; start or return to the main menu.",
                        );
                    } else {
                        {
                            self.viewmodel_debug = ViewmodelDebug::default();
                        }
                        self.background_debug.enabled = true;
                        ui.source.presentation.capture_menu_navigation = true;
                        let is_wide = ui.source.is_widescreen();
                        if let Some((_, map)) = ui.source.current_background() {
                            self.background_debug.map_name = map.to_owned();
                            self.background_debug.blur_texture_name =
                                ui.source.blur_texture_name(map, is_wide);
                        } else if let Some(bg) = ui.source.background() {
                            self.background_debug.map_name = bg.map.clone();
                            self.background_debug.blur_texture_name =
                                ui.source.blur_texture_name(&bg.map, is_wide);
                        }
                        ui.source.log("background_debug_mode 1");
                    }
                }
            }
            Effect::BackgroundBlurOpacity(opacity) => {
                self.background_debug.blur_opacity = opacity;
                self.background_debug.base_blur_opacity = opacity;
                ui.source.presentation.background_opacity = Some(opacity);
            }
            Effect::BackgroundMapFov(Some(deg)) => {
                self.background_debug.fov = Some(deg);
                ui.source.log(format!("background_map_fov {deg:.2}"));
            }
            Effect::BackgroundMapFov(None) => {
                let fov = self.background_debug.fov(
                    hl2_bevy::camera::background_fov(aspect, sim.standard_background).to_degrees(),
                );
                self.background_debug.fov = None;
                ui.source
                    .log(format!("\"background_map_fov\" = \"{fov:.2}\""));
            }
            _ => {}
        }
    }
    pub(super) fn spawn_overlay_key(
        &mut self,
        sim: &mut hl2_bevy::simulation::Simulation,
        game: &mut hl2_bevy::gameplay::Gameplay,
        key: crate::spawn::OverlayKey,
    ) -> Option<String> {
        let command = self.overlay.key(key);
        self.spawn_overlay_command(sim, game, command)
    }
    pub(super) fn record_spawn_status(&mut self, before_len: usize, after_len: usize, msg: &str) {
        if after_len == before_len {
            self.loading_status = Some((before_len, msg.to_owned()));
        } else {
            self.loading_status = None;
        }
    }
    pub(super) fn spawn_overlay_command(
        &mut self,
        sim: &mut hl2_bevy::simulation::Simulation,
        game: &mut hl2_bevy::gameplay::Gameplay,
        command: Option<crate::spawn::OverlayCommand>,
    ) -> Option<String> {
        use crate::spawn::OverlayCommand;
        match command? {
            OverlayCommand::Spawn(request) => {
                let before_len = game.spawn_log.len();
                let msg = sim.spawn_npc(game, request);
                self.record_spawn_status(before_len, game.spawn_log.len(), &msg);
                Some(msg)
            }
            OverlayCommand::SpawnProp(model) => {
                let model = hl2_bevy::runtime_props::model_path(&model);
                let message = format!("prop_physics_create {model}");
                game.prop_requests.push((
                    model,
                    glam::Vec3::from_array(sim.eye().to_array()),
                    sim.forward(),
                ));
                Some(message)
            }
            OverlayCommand::ToggleNotarget => {
                game.ai.ignore_player = !game.ai.ignore_player;
                None
            }
            OverlayCommand::ToggleFriendlyFire => {
                let on = !game.scene.player_hurts_friendlies;
                game.scene.player_hurts_friendlies = on;
                self.overlay.friendly_fire = on;
                None
            }
            OverlayCommand::ToggleAi => {
                let on = !game.ai.enabled;
                game.ai.enabled = on;
                hl2_bevy::gameplay::AI_ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
                None
            }
        }
    }
    pub(super) fn init_background_target(&mut self, map: &str, background: bool, is_wide: bool) {
        if background {
            let base = hl2_ui::gameui::resources::blur(map);
            self.background_debug.map_name = map.to_owned();
            self.background_debug.blur_texture_name = if is_wide {
                format!("{base}_widescreen")
            } else {
                base.to_owned()
            };
        }
    }
}

pub(super) fn spawn_at(
    sim: &mut hl2_bevy::simulation::Simulation,
    game: &mut hl2_bevy::gameplay::Gameplay,
    request: crate::commands::SpawnAt,
) -> String {
    if !request.valid() {
        return "Invalid spawn_at position".to_owned();
    }
    if !request.class.starts_with("npc_")
        && (request.equipment.is_some()
            || (request.model.is_some() && request.class != "prop_physics"))
    {
        return "spawn_at: use model for prop_physics and additionalequipment for NPCs".to_owned();
    }
    // One spawn per position, in order; every one shares the options (a shared targetname
    // lets one `ent_fire <name>` reach the whole batch).
    request
        .origins
        .iter()
        .zip(super::spawn_clearance::positions(
            &mut sim.physics,
            &request,
        ))
        .map(|(requested, origin)| match origin {
            Some(origin) => spawn_one(sim, game, &request, origin),
            None => format!(
                "spawn_at: no clear position for {} near {requested:?}",
                request.class
            ),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn spawn_one(
    sim: &mut hl2_bevy::simulation::Simulation,
    game: &mut hl2_bevy::gameplay::Gameplay,
    request: &crate::commands::SpawnAt,
    origin: glam::Vec3,
) -> String {
    use hl2_simulation::ai::spawn::{Placement, SpawnRequest, spawn_class};
    if request.class.starts_with("npc_") && request.model.is_none() {
        let (class, _) = spawn_class(&request.class);
        let npc = SpawnRequest {
            classname: class.to_owned(),
            variant: if class != request.class {
                request.class.clone()
            } else {
                String::new()
            },
            name: request.name.clone(),
            equipment: request.equipment.clone().unwrap_or_default(),
            ..Default::default()
        };
        return game.request_spawn_at(npc, &mut sim.physics, Placement { origin, yaw: 0. });
    }
    let mut entity = modkit_core::Entity {
        properties: vec![("classname".into(), request.class.clone())],
    };
    if let Some(name) = &request.name {
        entity.properties.push(("targetname".into(), name.clone()));
    }
    if let Some(model) = &request.model {
        entity.properties.push(("model".into(), model.clone()));
    }
    game.queue_model_at(entity, origin)
        .map_or_else(|error| error, |()| "Queued model spawn".to_owned())
}

/// `on_map_loaded`: a line replaces the pending one (`""` clears it); no line prints it.
pub(super) fn on_map_loaded(
    pending: &mut Option<String>,
    ui: &mut hl2_bevy::ui_host::Console,
    line: Option<String>,
) {
    match line {
        None => ui.source.log(match pending {
            Some(line) => format!("on_map_loaded: \"{line}\""),
            None => "on_map_loaded: nothing pending".to_owned(),
        }),
        Some(line) if line.trim().is_empty() => *pending = None,
        Some(line) => *pending = Some(line),
    }
}

/// Runs the pending `on_map_loaded` line once a gameplay map has finished loading; a failed
/// load drops it. Its effects reach the host on the next console tick, with the map in place.
pub(super) fn run_on_map_loaded(
    pending: &mut Option<String>,
    ui: &mut hl2_bevy::ui_host::Console,
    map: &str,
    success: bool,
) {
    let Some(line) = pending.take() else {
        return;
    };
    if !success {
        ui.source.log(format!(
            "on_map_loaded: {map} did not load; dropped \"{line}\""
        ));
        return;
    }
    for effect in ui.source.execute(&line) {
        ui.source.defer(effect);
    }
}

#[cfg(test)]
mod on_map_loaded_tests {
    use super::{on_map_loaded, run_on_map_loaded};

    #[test]
    fn a_line_waits_for_the_next_loaded_map_and_a_failed_load_drops_it() {
        let mut ui = hl2_bevy::ui_host::Console::new(Default::default());
        let mut pending = None;
        on_map_loaded(&mut pending, &mut ui, Some("echo first".into()));
        on_map_loaded(&mut pending, &mut ui, Some("echo loaded".into()));
        assert_eq!(
            pending.as_deref(),
            Some("echo loaded"),
            "a second line replaces the first"
        );
        run_on_map_loaded(&mut pending, &mut ui, "missing_map", false);
        assert!(pending.is_none());
        on_map_loaded(&mut pending, &mut ui, Some("echo loaded".into()));
        run_on_map_loaded(&mut pending, &mut ui, "d1_trainstation_02", true);
        assert!(pending.is_none(), "it runs once");
        let output: Vec<_> = ui
            .source
            .shell
            .panel
            .output
            .iter()
            .map(|l| l.text.clone())
            .collect();
        assert!(
            output
                .iter()
                .any(|l| l.contains("missing_map did not load")),
            "{output:?}"
        );
        assert!(output.iter().any(|l| l == "loaded"), "{output:?}");
        on_map_loaded(&mut pending, &mut ui, Some("echo x".into()));
        on_map_loaded(&mut pending, &mut ui, Some(String::new()));
        assert!(pending.is_none(), "\"\" clears it");
    }
}
