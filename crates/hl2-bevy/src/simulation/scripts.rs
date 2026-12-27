//! Console script effects: an `exec` read and the effects of delayed remote commands.
use super::Simulation;
use crate::gameplay::Gameplay;
use crate::ui_host::Console;
use hl2_ui::console::Effect;
use modkit_core::movement::Player;

/// `give <classname>` (CBasePlayer::GiveNamedItem): an owned weapon is not given again; a
/// weapon still loading arrives when its assets are in; items follow their touch rules, so one
/// the player does not need is simply not taken.
pub(super) fn give(ui: &mut Console, game: &mut Gameplay, class: &str) {
    if game.weapons.contains_key(class) {
        if game.inventory.owned.contains_key(class) {
            return;
        }
        if game.precached_weapons.contains(class) {
            game.inventory.give(class, &game.weapons, game.scene.time);
        } else {
            game.weapon_requests
                .push(crate::runtime_weapons::PendingWeaponGrant {
                    weapon_id: class.to_owned(),
                    give: true,
                    equip: true,
                    refill_ammo: false,
                    priority: true,
                    attachments: Vec::new(),
                });
        }
        return;
    }
    let scale = game.scene.skill.ammo_quantity_scale();
    if (game.inventory)
        .take_item(class, &game.weapons, scale)
        .is_none()
    {
        ui.source.log(format!(
            "give: {class} is not a weapon or item the player can carry"
        ));
    }
}

/// `global_set <globalname> <state>` (`logicentities.cpp`): updates or adds a global state
/// (0=off, 1=on, 2=dead).
pub(super) fn global_set(ui: &mut Console, game: &mut Gameplay, name: &str, state: i32) {
    use hl2_simulation::globals::GlobalState;
    let state = match state {
        0 => GlobalState::Off,
        1 => GlobalState::On,
        2 => GlobalState::Dead,
        _ => {
            ui.source.log(format!(
                "global_set: invalid state {state} (expected 0, 1, or 2)"
            ));
            return;
        }
    };
    game.scene.globals.set_state(name, state);
}

/// Starts reading an `exec`'d file off the frame thread (`ui_system` delivers it).
pub(super) fn exec(ui: &mut Console, path: String) {
    ui.pending_exec = Some(crate::exec_script::start(
        path,
        ui.source.extensions.script_folders.clone(),
        ui.exec_vfs.clone(),
    ));
}

impl Simulation {
    pub fn console_effects(&mut self, ui: &mut Console, game: &mut Gameplay, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Extension(event) => {
                    let mut handled = false;
                    self.with_extensions(|extension, simulation| {
                        handled |= extension.effect(
                            &mut crate::extensions::Context {
                                simulation,
                                gameplay: Some(game),
                                console: Some(ui),
                            },
                            &event,
                        );
                    });
                    if !handled {
                        self.reject_extension_event("effect", &event);
                    }
                }
                Effect::God
                | Effect::Buddha
                | Effect::Kill
                | Effect::Noclip
                | Effect::Flashlight
                | Effect::Commander
                | Effect::ToggleZoom
                | Effect::Use(_)
                | Effect::PhysSwap => self.player_effect(ui, game, effect),
                // `impulse 101`: quiet like retail (CBasePlayer::CheatImpulseCommands prints nothing).
                Effect::Loadout => {
                    game.request_loadout();
                }
                Effect::Give(class) => give(ui, game, &class),
                Effect::GlobalSet { name, state } => global_set(ui, game, &name, state),
                effect @ (Effect::AiDisable | Effect::Notarget) => {
                    super::ai_effect(game, ui, effect);
                }
                Effect::Getpos | Effect::Setpos { .. } | Effect::Setang(_) => {
                    self.apply_pose_effect(ui, effect)
                }
                Effect::ChapterMap(target) => {
                    self.request_gameplay_map(ui, target.map, Some(target.game))
                }
                Effect::Map(map) => self.request_gameplay_map(ui, map, None),
                Effect::MainMenuMap(background) => {
                    if ui.map_request.is_some() && !ui.background_request {
                        ui.source
                            .log("Gameplay map load in progress; ignoring background map request");
                    } else {
                        let wide = ui.source.is_widescreen();
                        for extension in &mut self.extensions {
                            extension.level_target(&background.map, true, wide);
                        }
                        ui.map_request = Some(background.map);
                        ui.map_request_game = Some(background.game);
                        ui.background_request = true;
                        self.loading = true;
                    }
                }
                Effect::Fire {
                    target,
                    input,
                    parameter,
                    delay,
                } => {
                    // CBaseEntity::FireInput queues quietly (g_EventQueue.AddEvent).
                    game.scene.send_named(&target, &input, &parameter, delay);
                }
                Effect::NpcCommand(line) => self.apply_npc_command(ui, game, &line),
                Effect::Quit => ui.quit_requested = true,
                Effect::Screenshot => ui.screenshot_requested = true,
                Effect::ApplyConfig(cfg) => self.apply_config_effect(ui, game, &cfg),
                Effect::PlaySound(sound) => {
                    game.sound_requests
                        .push(hl2_simulation::sounds::SoundRequest::ui(sound));
                }
                Effect::PlayVideo {
                    filename,
                    exit_command,
                    width,
                    height,
                } => {
                    super::movie::play_video(self, ui, game, filename, exit_command, width, height);
                }
                Effect::Remote(effect) => self.remote_effect(ui, game, *effect),
                Effect::Exec { path, .. } => exec(ui, path),
            }
        }
    }

    fn player_effect(&mut self, ui: &mut Console, game: &mut Gameplay, effect: Effect) {
        match effect {
            Effect::Noclip => {
                self.fly = !self.fly;
                self.player = Player::new(self.eye);
                self.physics.remove_player_shadow();
                ui.source
                    .log(if self.fly { "noclip ON" } else { "noclip OFF" });
            }
            Effect::Flashlight => self.flashlight_toggles += 1,
            Effect::Commander => self.commander_toggles += 1,
            Effect::ToggleZoom => game.actions.push(crate::gameplay::Action::ToggleZoom),
            Effect::Use(down) => {
                if down && !self.console_use {
                    game.actions.push(crate::gameplay::Action::Use);
                }
                self.console_use = down;
            }
            Effect::God => {
                game.god_mode = !game.god_mode;
                ui.source.log(if game.god_mode {
                    "godmode ON"
                } else {
                    "godmode OFF"
                });
            }
            Effect::Buddha => {
                game.buddha_mode = !game.buddha_mode;
                ui.source.log(if game.buddha_mode {
                    "buddha Mode on..."
                } else {
                    "buddha Mode off..."
                });
            }
            Effect::Kill => game.kill_player(&mut self.player),
            Effect::PhysSwap => game.actions.push(crate::gameplay::Action::PhysSwap),
            _ => {}
        }
    }

    /// A delayed remote command's effect, handled with the remote origin in scope so handlers
    /// that refuse remote callers (`agent_rcon`) still do.
    pub(super) fn remote_effect(&mut self, ui: &mut Console, game: &mut Gameplay, effect: Effect) {
        let outer = std::mem::replace(&mut ui.source.remote.from_rcon, true);
        self.console_effects(ui, game, vec![effect]);
        ui.source.remote.from_rcon = outer;
        if !outer {
            ui.source.flush_remote_snapshot();
        }
    }
}
