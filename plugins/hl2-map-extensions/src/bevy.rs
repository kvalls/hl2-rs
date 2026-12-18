//! Bevy adapter: runs `map_ext` requests (brush commands against the world on screen, from the
//! player's eye) and loads the current map again where the player stands, so an edit shows up
//! in seconds.

use crate::MapExtensions;
use crate::command::{Op, Request};
use hl2_bevy::extensions::{Context, MapLoad, RuntimeExtension};
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use hl2_map_edit::command::{Outcome, Ray};
use std::sync::Arc;

/// The adapter for `extensions`, the same instance the application gave the map loader.
pub fn runtime(extensions: Arc<MapExtensions>) -> Box<dyn RuntimeExtension> {
    Box::new(Live {
        extensions,
        pending: None,
    })
}

/// Where the player stood and looked before a reload.
struct Pose {
    feet: glam::Vec3,
    yaw: f32,
    pitch: f32,
}

struct Live {
    extensions: Arc<MapExtensions>,
    /// The map being reloaded and where the player stood and looked.
    pending: Option<(String, Pose)>,
}

impl RuntimeExtension for Live {
    fn effect(&mut self, context: &mut Context<'_>, event: &serde_json::Value) -> bool {
        let Ok(request) = serde_json::from_value::<Request>(event.clone()) else {
            return false;
        };
        let Some(ui) = context.console.as_deref_mut() else {
            return true;
        };
        let applied = match request.map_ext {
            Op::Load(folder) => self.extensions.load_folder(folder.as_deref()),
            Op::Push(json) => self.extensions.push(&json),
            Op::Reload => self.extensions.reload(),
            Op::Builtin => self.extensions.use_builtin(),
            Op::Status => {
                ui.source.log(self.extensions.status());
                return true;
            }
            Op::Undo => self.extensions.undo(),
            Op::Brush(words) => {
                let game = match editable(context.simulation, context.gameplay.as_deref()) {
                    Ok(game) => game,
                    Err(why) => {
                        ui.source.log(format!("map_ext brush: {why}"));
                        return true;
                    }
                };
                match brush(&words, game, context.simulation) {
                    Ok(Outcome::Report(lines)) => {
                        for line in lines {
                            ui.source.log(line);
                        }
                        return true;
                    }
                    Ok(Outcome::Edit(edit)) => self.extensions.brush_edit(&game.world.name, &edit),
                    Err(error) => Err(format!("map_ext brush: {error}")),
                }
            }
        };
        match applied {
            Ok(line) => {
                ui.source.log(line);
                self.reload_in_place(context.simulation, context.gameplay.as_deref(), ui);
            }
            Err(error) => ui.source.log(error),
        }
        true
    }

    fn loading(&mut self, context: &mut Context<'_>, event: &MapLoad<'_>) {
        let (Some(success), Some(ui)) = (event.result, context.console.as_deref_mut()) else {
            return;
        };
        for line in self.extensions.take_report() {
            ui.source.log(line);
        }
        let Some((map, pose)) = self.pending.take() else {
            return;
        };
        if success && !event.background && map.eq_ignore_ascii_case(event.map) {
            // The pose effects themselves, not `setpos`/`setang`: those commands need cheats.
            use hl2_ui::console::Effect;
            let [x, y, z] = pose.feet.to_array();
            ui.source.defer(Effect::Setpos { x, y, z: Some(z) });
            ui.source.defer(Effect::Setang(glam::Vec3::new(
                -pose.pitch.to_degrees(),
                pose.yaw.to_degrees(),
                0.,
            )));
        }
    }
}

/// The gameplay map brush commands read and edit, or why there is none now.
fn editable<'a>(
    sim: &Simulation,
    game: Option<&'a Gameplay>,
) -> Result<&'a Gameplay, &'static str> {
    match game {
        _ if sim.loading => Err("a map is loading; try again once it is in"),
        _ if sim.background_level => Err("the menu background map is not editable"),
        None => Err("no gameplay map"),
        Some(game) => Ok(game),
    }
}

/// A `brush` command against the world on screen, looking from the player's eye.
fn brush(words: &[String], game: &Gameplay, sim: &Simulation) -> Result<Outcome, String> {
    let command = hl2_map_edit::command::parse(words)?;
    let ray = Ray {
        origin: sim.eye(),
        direction: sim.forward(),
    };
    hl2_map_edit::command::resolve(&command, &game.world, ray)
}

impl Live {
    /// Loads the gameplay map again and remembers where the player stands and looks.
    fn reload_in_place(
        &mut self,
        sim: &Simulation,
        game: Option<&Gameplay>,
        ui: &mut hl2_bevy::ui_host::Console,
    ) {
        let map = game
            .filter(|_| !sim.loading && !sim.background_level)
            .map(|game| game.world.name.clone());
        let Some(map) = map else {
            ui.source
                .log("map_ext: no gameplay map; the set applies at the next map load");
            return;
        };
        let pose = Pose {
            feet: sim.player.feet,
            yaw: sim.yaw,
            pitch: sim.pitch,
        };
        self.pending = Some((map.clone(), pose));
        for effect in ui.source.execute(&format!("map {map}")) {
            ui.source.defer(effect);
        }
    }
}
