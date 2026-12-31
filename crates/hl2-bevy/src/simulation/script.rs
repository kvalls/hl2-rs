//! Movement script commands and parser for automated replay validation.

use super::route::Foe;
use anyhow::{Result, bail};
use hl2_simulation::ai::{host::PhysicsSight, senses::SightWorld};
use hl2_simulation::ai_hull;
use modkit_core::movement::{Input, STANDING_VIEW};
use serde::Deserialize;
use std::path::Path;

/// Whom a player leaves alone where he meets them: scanners, and what his guns cannot hurt.
const LEFT_ALONE: [&str; 9] = [
    "scanner",
    "camera",
    "turret",
    "copter",
    "gunship",
    "dropship",
    "strider",
    "bullseye",
    "rollermine",
];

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
    /// A picture of this tick (see [`shots`](super::shots)).
    pub(crate) shot: Option<super::shots::Shot>,
    /// Changes to the loaded shaders from this tick on.
    #[serde(default)]
    pub(crate) shader: Vec<super::shots::ShaderEdit>,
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
            || c.shot.as_ref().is_some_and(|s| !s.valid())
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

    /// Whom he can shoot at, by the chest, or by the head where only that shows. Behind what stops
    /// bullets a foe is safe, and so is the player.
    fn targets(&self, near: &[[Foe; 2]], sight: &PhysicsSight) -> Vec<Foe> {
        let open = |foe: &&Foe| {
            let way = foe.at - self.eye;
            let (dir, away) = (way.normalize_or_zero(), way.length());
            let hit = self.physics.bullet_ray(self.eye, dir, away, &[]);
            sight.visible(self.eye, foe.at, &[foe.id]) && hit.is_none_or(|hit| hit.entity == foe.id)
        };
        near.iter()
            .filter_map(|places| places.iter().find(open).copied())
            .collect()
    }

    /// The route's move for this tick; it waits while the player has no control.
    fn route_command(&mut self, game: Option<&crate::gameplay::Gameplay>) -> Option<Command> {
        let game = game?;
        if let Some(route) = self.route.as_mut().filter(|_| self.player.dead) {
            route.end("he died");
        }
        if self.held() || self.paused() || self.player.dead {
            return None;
        }
        let mut route = self.route.take()?;
        let at_gun = game.scene.tanks.player_gun().is_some();
        let near = self.foes(game, route.range(at_gun));
        let sight = PhysicsSight {
            physics: &self.physics,
            world: &game.world,
        };
        let clear = |eye: glam::Vec3, foe: &Foe| sight.visible(eye, foe.at, &[foe.id]);
        let foes = self.targets(&near, &sight);
        let hidden = |feet: glam::Vec3| {
            let eye = feet + glam::Vec3::Z * STANDING_VIEW;
            !near.iter().any(|[_, head]| clear(eye, head))
        };
        let floor = |feet: glam::Vec3| {
            let above = feet + glam::Vec3::Z * 24.;
            (self.physics.ground_ray(above, glam::Vec3::NEG_Z, 72.)).is_some()
        };
        let hands = route.tick(&super::route::Seen {
            map: &game.world.name,
            time: game.scene.time,
            feet: self.player.feet,
            eye: self.eye,
            velocity: self.player.velocity,
            yaw: self.yaw.to_degrees(),
            pitch: self.pitch.to_degrees(),
            place_of: &|name| self.place_of(game, name, false),
            look_at: &|name| self.place_of(game, name, true),
            foes: &foes,
            hidden: &hidden,
            floor: &floor,
            arms: self.arms(game),
            at_gun,
        });
        let command = hands.zip(route.step()).map(|(hands, (at, step))| {
            let starts = hands.starts == Some(at);
            let mut actions = if starts { step.begins_with() } else { vec![] };
            if hands.press_use {
                actions.push(crate::gameplay::Action::Use);
            }
            if hands.reload {
                actions.push(crate::gameplay::Action::Reload);
            }
            if let Some(name) = hands.takes {
                actions.push(crate::gameplay::Action::Weapon { name });
            }
            Command {
                tick: self.host_tick,
                actions,
                ui: vec![],
                primary: hands.attack,
                secondary: hands.attack2,
                use_held: hands.hold_use,
                label: step.label.clone().filter(|_| starts),
                shot: None,
                shader: vec![],
                eye: step
                    .set
                    .filter(|_| starts)
                    .map(|[x, y, z]| [x, y, z + STANDING_VIEW]),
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
                    || hands.jump
                    || step.hop && (game.scene.time * 3.).fract() < 0.5,
                crouch: step.crouch || hands.crouch,
                sprint: step.sprint,
                slow: step.slow,
                up: false,
                down: false,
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

    /// Everybody within `range` who would shoot the player or strike him, nearest first: his
    /// chest and his head.
    fn foes(&self, game: &crate::gameplay::Gameplay, range: f32) -> Vec<[Foe; 2]> {
        let left_alone = |class: &str| LEFT_ALONE.iter().any(|part| class.contains(part));
        let entities = game.world.entities.iter().zip(&game.scene.states);
        let mut foes: Vec<[Foe; 2]> = entities
            .enumerate()
            .filter(|(_, (entity, state))| !left_alone(entity.class()) && !state.dead())
            .filter(|(id, _)| game.ai.hates_the_player(&game.world, &game.scene, *id))
            .map(|(id, (entity, state))| {
                let feet = self.physics.entity_pose(id);
                let feet = feet.map_or(state.origin, |pose| pose.0);
                [0.6, 0.95].map(|share| Foe {
                    id,
                    at: feet + glam::Vec3::Z * ai_hull::aim_height(entity.class(), share),
                })
            })
            .filter(|[chest, _]| chest.at.distance(self.eye) < range)
            .collect();
        let away = |foe: &[Foe; 2]| foe[0].at.distance_squared(self.eye);
        foes.sort_by(|a, b| away(a).total_cmp(&away(b)));
        foes
    }

    fn arms(&self, game: &crate::gameplay::Gameplay) -> super::route::Arms {
        let inventory = &game.inventory;
        let magazine = (game.weapons.get(&inventory.active)).map_or(0, |gun| gun.magazine);
        let clip = inventory.owned.get(&inventory.active).copied();
        // The one in his hand, else the heaviest that still has rounds.
        let loaded = |(class, clip): &(&String, &i32)| {
            let spare = inventory.reserve_for(class, &game.weapons);
            let gun = game.weapons.get(*class);
            gun.is_some_and(|gun| gun.magazine > 0) && (**clip > 0 || spare > 0)
        };
        let best = |(class, _): &(&String, &i32)| {
            let weight = game.weapons.get(*class).map(|gun| gun.weight);
            (**class == inventory.active, weight)
        };
        let gun = inventory.owned.iter().filter(loaded).max_by_key(best);
        super::route::Arms {
            weapon: inventory.active.clone(),
            rounds: (magazine > 0).then(|| clip.unwrap_or(0)),
            gun: gun.map(|(class, _)| class.clone()),
            health: inventory.health,
        }
    }

    /// Only explicit gaze uses the same eye position as the script sight tests.
    fn place_of(
        &self,
        game: &crate::gameplay::Gameplay,
        name: &str,
        gaze: bool,
    ) -> Option<glam::Vec3> {
        let entities = game.world.entities.iter().zip(&game.scene.states);
        let (id, class) = entities.enumerate().find_map(|(id, (entity, state))| {
            let named = entity.get("targetname");
            let fits =
                named.is_some_and(|n| n.eq_ignore_ascii_case(name)) || entity.class() == name;
            (fits && !state.dead()).then(|| (id, entity.class()))
        })?;
        if gaze && class.starts_with("npc_") {
            return Some(game.scene.states[id].origin + glam::Vec3::Z * ai_hull::eye_height(class));
        }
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
        self.shots.ask(&c.shader, c.shot.as_ref());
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
        if self.held() {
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
            game.use_held = c.use_held;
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
    fn named_route_gaze_uses_live_eyes_without_moving_the_interaction_point() {
        use crate::{gameplay::Gameplay, simulation::Simulation};
        use glam::Vec3;
        use modkit_core::{Entity, World};

        let entity = |class: &str, name: &str| Entity {
            properties: vec![
                ("classname".into(), class.into()),
                ("targetname".into(), name.into()),
            ],
        };
        let actor = "npc_citizen";
        let mut game = Gameplay::synthetic(World {
            entities: vec![entity(actor, "observer"), entity("prop_dynamic", "marker")],
            ..Default::default()
        });
        let sim = Simulation::new(&game.world, Vec3::ZERO, 0., 0., false, vec![]);
        let feet = Vec3::new(120., 8., 10.);
        let marker = Vec3::new(24., 36., 12.);
        game.scene.states[0].origin = feet;
        game.scene.states[1].origin = marker;
        let eyes = feet + Vec3::Z * ai_hull::eye_height(actor);
        assert_eq!(sim.place_of(&game, "OBSERVER", true), Some(eyes));
        assert_eq!(
            sim.place_of(&game, "observer", false),
            Some(feet + Vec3::Z * 62.)
        );
        for gaze in [false, true] {
            assert_eq!(sim.place_of(&game, "marker", gaze), Some(marker));
        }
        game.scene.states[0].corpse = true;
        game.scene.states[1].killed = true;
        for gaze in [false, true] {
            assert_eq!(sim.place_of(&game, "observer", gaze), None);
            assert_eq!(sim.place_of(&game, "marker", gaze), None);
        }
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
