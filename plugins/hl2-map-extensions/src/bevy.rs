//! Bevy adapter: runs `map_ext` requests and loads the current map again where the player
//! stands, so an edited building shows up in seconds.

use crate::MapExtensions;
use crate::command::{Op, Request};
use hl2_bevy::extensions::{Context, MapLoad, RuntimeExtension};
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use std::sync::Arc;

/// The adapter for `extensions`, the same instance the application gave the map loader.
pub fn runtime(extensions: Arc<MapExtensions>) -> Box<dyn RuntimeExtension> {
    Box::new(Live {
        extensions,
        pending: None,
    })
}

struct Live {
    extensions: Arc<MapExtensions>,
    /// The map being reloaded and the console line that puts the player back.
    pending: Option<(String, String)>,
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
            Op::Load(folder) => Ok(self.extensions.load_folder(folder.as_deref())),
            Op::Push(json) => self.extensions.push(&json),
            Op::Reload => Ok(self.extensions.reload()),
            Op::Builtin => self.extensions.use_builtin(),
            Op::Status => {
                ui.source.log(self.extensions.status());
                return true;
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
        let Some((map, place)) = self.pending.take() else {
            return;
        };
        if success && !event.background && map.eq_ignore_ascii_case(event.map) {
            for effect in ui.source.execute(&place) {
                ui.source.defer(effect);
            }
        }
    }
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
        let (yaw, pitch) = sim.view_angles();
        let place = hl2_ui::console::getpos_text(
            sim.player.feet.to_array(),
            -pitch.to_degrees(),
            yaw.to_degrees(),
        );
        self.pending = Some((map.clone(), place));
        for effect in ui.source.execute(&format!("map {map}")) {
            ui.source.defer(effect);
        }
    }
}
