//! Movement script commands and parser for automated replay validation.

use anyhow::{Result, bail};
use modkit_core::movement::Input;
use serde::Deserialize;
use std::path::Path;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub(crate) tick: u64,
    #[serde(default)]
    pub(crate) actions: Vec<crate::gameplay::Action>,
    #[serde(default)]
    pub(crate) ui: Vec<crate::ui_host::Action>,
    #[serde(default)]
    pub(crate) primary: bool,
    #[serde(default)]
    pub(crate) secondary: bool,
    /// The Use key stays down after its press (the `use` action).
    #[serde(default)]
    pub(crate) use_held: bool,
    pub(crate) label: Option<String>,
    pub(crate) profile_window: Option<ProfileWindow>,
    pub(crate) eye: Option<[f32; 3]>,
    pub(crate) yaw: Option<f32>,
    pub(crate) pitch: Option<f32>,
    /// Horizontal 4:3 field of view in degrees, like the Source `fov` command.
    pub(crate) fov: Option<f32>,
    pub(crate) paused: Option<bool>,
    pub(crate) extension: Option<serde_json::Value>,
    pub(crate) fly: Option<bool>,
    #[serde(default)]
    pub(crate) forward: f32,
    #[serde(default)]
    pub(crate) side: f32,
    #[serde(default)]
    pub(crate) jump: bool,
    #[serde(default)]
    pub(crate) crouch: bool,
    #[serde(default)]
    pub(crate) up: bool,
    #[serde(default)]
    pub(crate) down: bool,
    #[serde(default)]
    pub(crate) sprint: bool,
    #[serde(default)]
    pub(crate) slow: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProfileWindow {
    Start,
    End,
}

pub fn read_script(path: &Path) -> Result<Vec<Command>> {
    let bytes = std::fs::read(path)?;
    if bytes.len() > 1024 * 1024 {
        bail!("movement script exceeds 1 MiB");
    }
    let commands: Vec<Command> = serde_json::from_slice(&bytes)?;
    if commands.is_empty() || commands.len() > 1024 {
        bail!("movement script must have 1..1024 commands");
    }
    let mut previous = 0;
    let mut profiling = false;
    for c in &commands {
        if c.ui.len() > 64
            || c.ui.iter().any(|a| !a.valid())
            || c.actions.len() > 64
            || c.actions.iter().any(|a| !a.valid())
            || c.tick <= previous
            || c.tick > 40000
            || !c.forward.is_finite()
            || !c.side.is_finite()
            || c.forward.abs() > 1.
            || c.side.abs() > 1.
            || c.eye.is_some_and(|p| p.iter().any(|n| !n.is_finite()))
            || c.yaw.is_some_and(|n| !n.is_finite())
            || c.pitch.is_some_and(|n| !(-89. ..=89.).contains(&n))
            || c.fov.is_some_and(|n| !(1. ..=170.).contains(&n))
            || c.label.as_ref().is_some_and(|s| s.len() > 128)
        {
            bail!("invalid movement command at tick {}", c.tick);
        }
        match c.profile_window {
            Some(ProfileWindow::Start) if !profiling && c.label.is_some() => profiling = true,
            Some(ProfileWindow::End) if profiling && c.label.is_some() => profiling = false,
            Some(_) => bail!("unpaired profiling marker at tick {}", c.tick),
            None => (),
        }
        previous = c.tick;
    }
    if profiling {
        bail!("movement script leaves a profile window open");
    }
    Ok(commands)
}

/// Scans movement-script `ui` console commands for `npc_create`, `npc_create_aimed`, and
/// `ent_create` NPC spawns, returning their pool labels for selective map-load preloading.
pub(crate) fn requested_npc_classes(commands: &[Command]) -> std::collections::BTreeSet<String> {
    let mut console = hl2_simulation::ai::spawn::Console::default();
    let mut classes = std::collections::BTreeSet::new();
    for cmd in commands {
        for action in &cmd.ui {
            let crate::ui_host::Action::Command { command } = action else {
                continue;
            };
            for segment in command.split(';') {
                if let Ok(Some(hl2_simulation::ai::spawn::Command::Spawn(req))) =
                    console.parse(segment)
                {
                    classes.insert(req.pool_label().to_owned());
                }
            }
        }
    }
    classes
}

/// Scans movement-script `Action::Loadout`, `impulse 101`, pickup spawns, and NPC equipment
/// commands so script replays keep deterministic weapon availability at map load.
pub(crate) fn requested_weapons(
    commands: &[Command],
) -> (
    std::collections::BTreeSet<String>,
    std::collections::BTreeSet<String>,
) {
    use hl2_simulation::{ai::spawn, gameplay::IMPLEMENTED};
    let mut console = spawn::Console::default();
    let (mut player, mut npc) = (
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    );
    let mut grant_all = false;
    let insert_player_if_implemented = |player: &mut std::collections::BTreeSet<String>,
                                        w: &str| {
        if IMPLEMENTED.contains(&w) {
            player.insert(w.to_owned());
        }
    };
    for cmd in commands {
        if cmd
            .actions
            .iter()
            .any(|action| matches!(action, crate::gameplay::Action::Loadout))
        {
            grant_all = true;
        }
        for action in &cmd.ui {
            let crate::ui_host::Action::Command { command } = action else {
                continue;
            };
            for segment in command.split(';') {
                let mut words = segment.split_whitespace();
                if words
                    .next()
                    .is_some_and(|w| w.eq_ignore_ascii_case("impulse"))
                    && words.next() == Some("101")
                    && words.next().is_none()
                {
                    grant_all = true;
                    continue;
                }
                match console.parse(segment) {
                    Ok(Some(spawn::Command::SpawnPickup(class, _))) => {
                        insert_player_if_implemented(&mut player, &class.to_ascii_lowercase());
                    }
                    Ok(Some(spawn::Command::SetEquipment(eq))) => {
                        let lower = eq.trim().to_ascii_lowercase();
                        if !lower.is_empty() {
                            insert_player_if_implemented(&mut player, &lower);
                            npc.insert(lower);
                        }
                    }
                    Ok(Some(spawn::Command::Spawn(req))) => {
                        let lower = req.equipment.trim().to_ascii_lowercase();
                        if !lower.is_empty() {
                            insert_player_if_implemented(&mut player, &lower);
                            npc.insert(lower);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if grant_all {
        player.extend(IMPLEMENTED.into_iter().map(str::to_owned));
    }
    (player, npc)
}

impl super::Simulation {
    /// Whether a movement script or a route plays instead of a person.
    pub fn scripted(&self) -> bool {
        !self.commands.is_empty() || self.route.is_some()
    }

    /// Whether the script and the route have nothing left to do.
    pub(super) fn script_done(&self) -> bool {
        self.scripted()
            && self.next == self.commands.len()
            && self.route.as_ref().is_none_or(super::route::Walker::done)
    }

    /// Applies the script command of this tick, then the route's next move; the label to report.
    pub(super) fn scripted_input(
        &mut self,
        mut game: Option<&mut crate::gameplay::Gameplay>,
        mut ui: Option<&mut crate::ui_host::Console>,
    ) -> Option<String> {
        let mut label = None;
        let due = self.commands.get(self.next);
        if let Some(command) = due.filter(|c| c.tick == self.host_tick).cloned() {
            label = self.apply_script_command(command, game.as_deref_mut(), ui.as_deref_mut());
            self.next += 1;
        }
        if let Some(command) = self.route_command(game.as_deref()) {
            label = self.apply_script_command(command, game, ui).or(label);
        }
        label
    }

    /// The route's move for this tick; it waits while the player has no control.
    fn route_command(&mut self, game: Option<&crate::gameplay::Gameplay>) -> Option<Command> {
        let game = game?;
        if self.frozen() || self.paused() || self.player.dead {
            return None;
        }
        let mut route = self.route.take()?;
        let hands = route.tick(&super::route::Seen {
            time: game.scene.time,
            feet: self.player.feet,
            eye: self.eye,
            velocity: self.player.velocity,
            yaw: self.yaw.to_degrees(),
            pitch: self.pitch.to_degrees(),
            place_of: &|name| self.place_of(game, name),
        });
        let command = hands.zip(route.step()).map(|(hands, (at, step))| {
            let starts = hands.starts == Some(at);
            let mut actions = if starts { step.actions.clone() } else { vec![] };
            if hands.press_use {
                actions.push(crate::gameplay::Action::Use);
            }
            Command {
                tick: self.host_tick,
                actions,
                ui: vec![],
                primary: step.attack,
                secondary: false,
                label: step.label.clone().filter(|_| starts),
                eye: step.set.filter(|_| starts).map(|[x, y, z]| [x, y, z + 64.]),
                yaw: Some(hands.yaw),
                pitch: Some(hands.pitch),
                fov: None,
                paused: None,
                extension: None,
                fly: None,
                forward: hands.forward,
                side: hands.side,
                jump: step.jump && starts
                    || step.rise
                    || step.hop && (game.scene.time * 3.).fract() < 0.5,
                crouch: step.crouch,
                sprint: step.sprint,
                slow: step.slow,
                up: false,
                down: false,
                use_held: false,
                profile_window: None,
            }
        });
        self.route = Some(route);
        // A finished route lets every key go.
        command.or_else(|| {
            self.input = Input {
                yaw: self.yaw,
                ..Input::default()
            };
            None
        })
    }

    /// The player's part of a play log line (`--play-log`), angles as Source counts them.
    pub(crate) fn play_line(&self) -> serde_json::Value {
        let round = |v: f32| crate::play_log::round(v, 2);
        let mut line = serde_json::json!({
            "k": self.host_tick,
            "p": self.player.feet.to_array().map(round),
            "v": [round(-self.pitch.to_degrees()), round(self.yaw.to_degrees())],
            "keys": [self.input.forward, self.input.side],
        });
        if let Some(view) = self.view_control {
            line["camera"] = serde_json::json!(view.origin.to_array().map(round));
        }
        if let Some(route) = &self.route {
            line["step"] = serde_json::json!(route.step().map(|(at, _)| at));
        }
        line
    }

    /// Where a person looks at an entity (by name or class): an NPC's face, else its origin.
    fn place_of(&self, game: &crate::gameplay::Gameplay, name: &str) -> Option<glam::Vec3> {
        let entities = game.world.entities.iter().zip(&game.scene.states);
        let (id, class) = entities.enumerate().find_map(|(id, (entity, state))| {
            let named = entity.get("targetname");
            let fits =
                named.is_some_and(|n| n.eq_ignore_ascii_case(name)) || entity.class() == name;
            (fits && !state.killed).then(|| (id, entity.class()))
        })?;
        let origin = self.physics.entity_pose(id).map(|pose| pose.0);
        let height = if class.starts_with("npc_") { 62. } else { 0. };
        Some(origin.unwrap_or(game.scene.states[id].origin) + glam::Vec3::Z * height)
    }

    pub(super) fn apply_script_command(
        &mut self,
        c: Command,
        mut game: Option<&mut crate::gameplay::Gameplay>,
        ui: Option<&mut crate::ui_host::Console>,
    ) -> Option<String> {
        if let Some(eye) = c.eye {
            self.eye = glam::Vec3::from_array(eye);
            self.player = modkit_core::movement::Player::new(self.eye);
            self.physics.remove_player_shadow();
        }
        if let Some(yaw) = c.yaw {
            self.yaw = yaw.to_radians();
        }
        if let Some(pitch) = c.pitch {
            self.pitch = pitch.to_radians();
        }
        if let Some(fov) = c.fov {
            self.fov = fov;
        }
        if let Some(fly) = c.fly {
            self.set_fly(fly);
        }
        if let Some(event) = &c.extension {
            self.script_extension(event);
        }
        if let Some(paused) = c.paused {
            self.paused = paused;
        }
        self.input = Input {
            forward: c.forward,
            side: c.side,
            yaw: self.yaw,
            jump: c.jump,
            crouch: c.crouch,
            sprint: c.sprint,
            slow: c.slow,
            up: f32::from(c.up) - f32::from(c.down),
            ..Input::default()
        };
        if self.background_level || self.frozen() {
            // Retail ignores player input on a menu background level and under a
            // point_viewcontrol that takes control (SDK `EnableControl(FALSE)`).
            self.input = Input {
                yaw: self.yaw,
                ..Input::default()
            };
            if let Some(game) = game.as_deref_mut() {
                if game.scene.commentary.enabled {
                    game.buttons(c.primary, c.secondary);
                    game.actions.extend(c.actions);
                } else {
                    game.actions
                        .extend(c.actions.into_iter().filter(|a| a.entity_setup()));
                }
            }
        } else if let Some(game) = game.as_deref_mut() {
            game.buttons(c.primary, c.secondary);
            game.use_held = c.use_held;
            game.actions.extend(c.actions);
        }
        if let (Some(ui), Some(game)) = (ui, game) {
            let before = ui.source.mode();
            for action in &c.ui {
                self.ui_action(ui, game, action);
            }
            if ui.source.mode() != before {
                self.paused = ui.source.paused();
                self.transition = true;
                self.jump_suppressed |= c.jump;
                game.consume_attacks();
            }
        }
        if !c.jump {
            self.jump_suppressed = false;
        }
        self.input.jump &= !self.jump_suppressed;
        c.label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command_at(tick: u64, lines: &[&str]) -> Command {
        let ui: Vec<serde_json::Value> = lines
            .iter()
            .map(|line| serde_json::json!({ "action": "command", "command": line }))
            .collect();
        serde_json::from_value(serde_json::json!({ "tick": tick, "ui": ui })).unwrap()
    }

    #[test]
    fn requested_weapons_collects_loadout_impulse_pickups_and_npc_equipment() {
        let mut loadout_cmd = command_at(1, &["sv_cheats 1"]);
        loadout_cmd.actions.push(crate::gameplay::Action::Loadout);
        let (player, npc) = requested_weapons(&[loadout_cmd]);
        assert_eq!(player.len(), hl2_simulation::gameplay::IMPLEMENTED.len());
        assert!(npc.is_empty());

        let (player, npc) = requested_weapons(&[
            command_at(1, &["sv_cheats 1; impulse   101"]),
            command_at(2, &["npc_create_equipment weapon_stunstick"]),
        ]);
        assert_eq!(player.len(), hl2_simulation::gameplay::IMPLEMENTED.len());
        assert_eq!(npc, ["weapon_stunstick".to_owned()].into());

        let (player, npc) = requested_weapons(&[
            command_at(1, &["ent_create weapon_pistol"]),
            command_at(
                2,
                &["ent_create npc_metropolice additionalequipment weapon_smg1"],
            ),
        ]);
        assert_eq!(
            player,
            ["weapon_pistol", "weapon_smg1"]
                .into_iter()
                .map(str::to_owned)
                .collect()
        );
        assert_eq!(npc, ["weapon_smg1".to_owned()].into());
    }

    #[test]
    fn requested_npc_classes_collects_spawn_labels_and_ignores_other_commands() {
        let commands = vec![
            command_at(1, &["sv_cheats 1"]),
            command_at(
                2,
                &["ent_create npc_metropolice additionalequipment weapon_smg1"],
            ),
            command_at(3, &["npc_create npc_citizen"]),
            command_at(
                4,
                &[
                    "npc_create_aimed npc_zombie; prop_physics_create props_c17/oildrum001.mdl; ent_create npc_combine_s targetname c1",
                ],
            ),
        ];
        assert_eq!(
            requested_npc_classes(&commands),
            [
                "npc_citizen",
                "npc_combine_s",
                "npc_metropolice",
                "npc_zombie",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect()
        );
    }
}
