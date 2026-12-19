//! Bevy adapter: runs `map_ext` requests (brush commands against the world on screen, from the
//! player's eye: `brush`) and loads the current map again where the player stands, so an edit
//! shows up in seconds.

mod brush;
mod placed;

use crate::MapExtensions;
use crate::command::{Op, Request};
use brush::Done;
use hl2_bevy::extensions::{Context, MapLoad, RuntimeExtension, UiInput};
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use placed::PlacedBrushes;
use std::collections::VecDeque;
use std::sync::Arc;

/// The adapter for `extensions`, the same instance the application gave the map loader.
pub fn runtime(extensions: Arc<MapExtensions>) -> Box<dyn RuntimeExtension> {
    Box::new(Live {
        extensions,
        pending: None,
        grid: 1.,
        reload_after_load: false,
        queued: VecDeque::new(),
        vfs: None,
        placed: PlacedBrushes::default(),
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
    /// Snap for `@look` boxes (`brush grid`); whole units at first.
    grid: f32,
    /// The set changed while a map loaded: load it again once it is in.
    reload_after_load: bool,
    /// Brush commands and `undo`s that came while a map loaded, run one a frame once it is in.
    queued: VecDeque<Op>,
    /// The mounted content, for the material checks and list.
    vfs: Option<Arc<source_assets::vpk::Vfs>>,
    /// The placed brushes on the map and their records.
    placed: PlacedBrushes,
}

impl RuntimeExtension for Live {
    fn effect(&mut self, context: &mut Context<'_>, event: &serde_json::Value) -> bool {
        let Ok(request) = serde_json::from_value::<Request>(event.clone()) else {
            return false;
        };
        let done = match request.map_ext {
            Op::Load(path) => self.load(context, path.as_deref()),
            Op::Clear => self.extensions.clear().map(Done::Edited),
            Op::Push(json) => self.extensions.push(&json).map(Done::Edited),
            Op::Reload => self.extensions.reload().map(Done::Edited),
            Op::Builtin => self.extensions.use_builtin().map(Done::Edited),
            Op::Undo if context.simulation.loading => {
                self.queued.push_back(Op::Undo);
                Ok(Done::Report(vec![
                    "map_ext undo: queued until the map is in".into(),
                ]))
            }
            Op::Undo => self.undo(context),
            Op::Brush(words) => self.brush(context, words),
            Op::Status => Ok(Done::Report(vec![self.extensions.status()])),
            Op::Materials(pattern) => Ok(Done::Report(self.materials(&pattern))),
            Op::Props(radius) => match context.gameplay.as_deref() {
                Some(game) => {
                    let radius = radius.and_then(|r| r.parse().ok()).unwrap_or(256.);
                    let feet = context.simulation.player.feet;
                    Ok(Done::Report(crate::props::near(&game.world, feet, radius)))
                }
                None => Err("map_ext props: no map is loaded".to_owned()),
            },
        };
        self.finish(context, done);
        true
    }

    fn ui_before(&mut self, context: &mut Context<'_>, _input: &UiInput<'_>) {
        self.restore_placed(context);
        self.run_queued(context);
    }

    fn map_installed(&mut self, _game: &mut Gameplay, vfs: &Arc<source_assets::vpk::Vfs>) {
        self.vfs = Some(vfs.clone());
        self.placed.map_installed();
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

impl Live {
    /// Uses a map file or folder; a file for another map than the one being played waits for it.
    fn load(&self, context: &Context<'_>, path: Option<&str>) -> Result<Done, String> {
        let loaded = self.extensions.load(path)?;
        let game = context.gameplay.as_deref();
        let playing = game.filter(|_| !context.simulation.background_level);
        let other = loaded.map.filter(|map| {
            playing.is_none_or(|g| !g.world.name.eq_ignore_ascii_case(map))
                && !context.simulation.loading
        });
        Ok(match other {
            Some(map) => Done::Report(vec![
                loaded.line,
                format!("map_ext: it is for {map}; run map {map}"),
            ]),
            None => Done::Edited(loaded.line),
        })
    }

    /// Prints what a request came to; a stored change reloads the map in place.
    fn finish(&mut self, context: &mut Context<'_>, done: Result<Done, String>) {
        let Some(ui) = context.console.as_deref_mut() else {
            return;
        };
        match done {
            Ok(Done::Report(lines)) => lines.into_iter().for_each(|line| ui.source.log(line)),
            Ok(Done::Edited(line)) => {
                ui.source.log(line);
                // The map on its way in may have been extended already: load it again once it is.
                if context.simulation.loading {
                    self.reload_after_load = true;
                    return;
                }
                self.reload_in_place(context.simulation, context.gameplay.as_deref(), ui);
            }
            Err(error) => ui.source.log(error),
        }
    }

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
