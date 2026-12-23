//! Bevy adapter: runs `map_ext` requests (brush commands against the world on screen, from the
//! player's eye: `brush`) and makes the running map what the changed set makes of it (`swap`).

mod brush;
mod placed;
mod swap;

use crate::MapExtensions;
use crate::circuits::{self, States};
use crate::command::{Op, Request};
use crate::door_light::{DoorLight, Leaf};
use brush::Done;
use hl2_bevy::extensions::{Context, MapLoad, RuntimeExtension, UiInput};
use hl2_bevy::gameplay::Gameplay;
use placed::PlacedBrushes;
use std::collections::VecDeque;
use std::sync::Arc;

const AUTO_LOAD: &str = "map_ext_enabled";

fn auto_load(config: &hl2_ui::config::Config) -> bool {
    config.extensions.bool(AUTO_LOAD).unwrap_or(false)
}

/// The adapter for `extensions`, the same instance the application gave the map loader.
pub fn runtime(extensions: Arc<MapExtensions>) -> Box<dyn RuntimeExtension> {
    Box::new(Live {
        extensions,
        pending: None,
        grid: 1.,
        changed_while_loading: false,
        swapping: false,
        restore: false,
        queued: VecDeque::new(),
        vfs: None,
        placed: PlacedBrushes::default(),
        circuits: States::new(),
        door_light: DoorLight::default(),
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
    /// The set changed while a map loaded, which may have the old one: compare once it is in.
    changed_while_loading: bool,
    /// The running map is being changed to match the set.
    swapping: bool,
    /// The next change also brings back what was broken or killed in play (`reload`).
    restore: bool,
    /// Commands that came while a map loaded or changed, run one a frame after it.
    queued: VecDeque<Op>,
    /// The mounted content, for the material checks and list.
    vfs: Option<Arc<source_assets::vpk::Vfs>>,
    /// The placed brushes on the map and their records.
    placed: PlacedBrushes,
    /// The state of each lamp circuit while the running map is being changed.
    circuits: States,
    /// The layers of light through doors.
    door_light: DoorLight,
}

impl RuntimeExtension for Live {
    fn startup(&mut self, config: &hl2_ui::config::Config) {
        if auto_load(config)
            && let Err(error) = self.extensions.enable_defaults()
        {
            self.extensions.report(format!("map_ext: {error}"));
        }
    }

    fn effect(&mut self, context: &mut Context<'_>, event: &serde_json::Value) -> bool {
        let Ok(request) = serde_json::from_value::<Request>(event.clone()) else {
            return false;
        };
        let done = self.run(context, request.map_ext);
        self.finish(context, done);
        true
    }

    fn ui_before(&mut self, context: &mut Context<'_>, _input: &UiInput<'_>) {
        self.restore_placed(context);
        self.finish_swap(context);
        self.run_queued(context);
        if let Some(game) = context.gameplay.as_deref_mut() {
            self.open_light(game);
        }
    }

    fn map_installed(&mut self, game: &mut Gameplay, vfs: &Arc<source_assets::vpk::Vfs>) {
        self.vfs = Some(vfs.clone());
        let content = vfs.clone();
        let check = move |material: &str| brush::check_swatch(&content, material);
        self.extensions.check_materials_with(Arc::new(check));
        self.placed.map_installed();
        self.swapping = false;
        self.restore = false;
        self.extensions.on_screen(&game.world.name);
        self.extensions.check_styles();
        settle_circuits(game, &States::new());
        self.door_light = DoorLight::of(&game.world, None, leaf(game));
        self.open_light(game);
    }

    fn loading(&mut self, context: &mut Context<'_>, event: &MapLoad<'_>) {
        let (Some(success), Some(ui)) = (event.result, context.console.as_deref_mut()) else {
            return;
        };
        let mut lines = self.extensions.take_report();
        if let Some((game, vfs)) = context.gameplay.as_deref().zip(self.vfs.as_deref()) {
            lines.extend(brush::refused_looks(&game.world, vfs));
        }
        lines.into_iter().for_each(|line| ui.source.log(line));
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

/// Whether an entity is enabled, if it is still there.
fn enabled(game: &Gameplay) -> impl Fn(usize) -> Option<bool> {
    |id| {
        let state = game.scene.states.get(id).filter(|s| !s.killed)?;
        Some(state.enabled)
    }
}

/// How far an entity is open that is the leaf of a door.
fn leaf(game: &Gameplay) -> impl Fn(usize) -> Leaf {
    |id| match game.scene.states.get(id).filter(|s| !s.dead()) {
        Some(state) => Leaf::Open(state.opened()),
        None => Leaf::Gone,
    }
}

/// Has every part of every lamp circuit take the state the circuit had `before`, or the one its
/// file starts it in: what a map or a change to it brings starts as the file says. At once, as the
/// console that changed the map may still be open and hold up all other inputs.
fn settle_circuits(game: &mut Gameplay, before: &States) {
    for (id, input, parameter) in circuits::settle(&game.world, before, enabled(game)) {
        game.scene.deliver_now(&game.world, id, input, &parameter);
    }
}

impl Live {
    /// Lets through each door the light that it does as it stands now.
    fn open_light(&mut self, game: &mut Gameplay) {
        if let Some(shares) = self.door_light.shares(leaf(game)) {
            game.scene.lightstyles.follow(shares);
        }
    }

    /// Runs a command, or queues it when it has to wait for the map.
    fn run(&mut self, context: &mut Context<'_>, op: Op) -> Result<Done, String> {
        let reads = matches!(
            op,
            Op::Enabled(None)
                | Op::Status
                | Op::Nav(_)
                | Op::Materials(_)
                | Op::Props(_)
                | Op::Wall
                | Op::Style
        );
        // A map on its way in takes a changed set afterwards; brushes need it there.
        let edits = matches!(op, Op::Brush(_) | Op::Undo);
        if !reads && (self.swapping || edits && context.simulation.loading) {
            let name = match &op {
                Op::Brush(words) => format!("brush_{}", words.join(" ")),
                Op::Undo => "brush_undo".into(),
                _ => "map_ext".into(),
            };
            self.queued.push_back(op);
            return Ok(Done::Report(vec![format!(
                "{name}: queued until the map is in"
            )]));
        }
        match op {
            Op::Enabled(value) => self.set_enabled(context, value),
            Op::Load(path, style) => self.load(context, (path.as_deref(), style.as_deref())),
            Op::Clear => self.extensions.clear().map(Done::Edited),
            Op::Push(json) => self.extensions.push(&json).map(Done::Edited),
            Op::Reload(style) => {
                let reloaded = self.extensions.reload(style.as_deref());
                self.restore = reloaded.is_ok();
                reloaded.map(Done::Edited)
            }
            Op::Builtin => self.extensions.use_builtin().map(Done::Edited),
            Op::Undo => self.undo(context),
            Op::Brush(words) => self.brush(context, &words),
            Op::Status => {
                let game = context.gameplay.as_deref();
                let layers = game.and_then(|game| circuits::status(&game.world));
                let added = game.and_then(|game| Some((game, game.npcs.nav_added()?)));
                let walks =
                    added.map(|(game, added)| crate::nav_status::summary(&game.world, &added));
                let lines = [self.extensions.status()].into_iter().chain(layers);
                let lines = lines.chain(walks);
                Ok(Done::Report(lines.collect()))
            }
            Op::Nav(radius) => {
                let radius = radius.and_then(|r| r.parse().ok()).unwrap_or(256.);
                let added = context
                    .gameplay
                    .as_deref()
                    .and_then(|game| game.npcs.nav_added());
                let near = (context.simulation.eye(), radius);
                Ok(Done::Report(crate::nav_status::listing(
                    added.as_ref(),
                    near,
                )))
            }
            Op::Materials(pattern) => Ok(Done::Report(self.materials(&pattern))),
            Op::Wall => match context.gameplay.as_deref() {
                Some(game) => {
                    let ray = (context.simulation.eye(), context.simulation.forward());
                    crate::measure::report(&game.world, ray).map(Done::Report)
                }
                None => Err("map_ext wall: no map is loaded".to_owned()),
            },
            Op::Style => match context.gameplay.as_deref() {
                Some(game) => Ok(Done::Report(self.extensions.outdoors_report(&game.world))),
                None => Err("map_ext style: no map is loaded".to_owned()),
            },
            Op::Props(radius) => match context.gameplay.as_deref() {
                Some(game) => {
                    let radius = radius.and_then(|r| r.parse().ok()).unwrap_or(256.);
                    let feet = context.simulation.player.feet;
                    Ok(Done::Report(crate::props::near(&game.world, feet, radius)))
                }
                None => Err("map_ext props: no map is loaded".to_owned()),
            },
        }
    }

    fn set_enabled(&self, context: &mut Context<'_>, value: Option<bool>) -> Result<Done, String> {
        let ui = context
            .console
            .as_deref_mut()
            .ok_or("map_ext: no console")?;
        let console = &mut ui.source;
        let on = value.unwrap_or_else(|| auto_load(&console.config));
        let line = format!("map_ext enabled {}", u8::from(on));
        if value.is_none() {
            return Ok(Done::Report(vec![line]));
        }
        let mut saved = console.config.clone();
        saved.extensions.set_bool(AUTO_LOAD, on);
        saved
            .save()
            .map_err(|e| format!("map_ext: cannot save setting: {e}"))?;
        console.config = saved;
        console
            .options
            .sync_extension(|c| &mut c.extensions, AUTO_LOAD, on);
        if on {
            if !self.extensions.enable_defaults()? {
                return Ok(Done::Report(vec![line]));
            }
        } else {
            self.extensions.clear()?;
        }
        Ok(Done::Edited(line))
    }

    /// Uses a map file or folder; a file for another map than the one being played waits for it.
    fn load(
        &self,
        context: &Context<'_>,
        (path, style): (Option<&str>, Option<&str>),
    ) -> Result<Done, String> {
        let loaded = self.extensions.load(path, style)?;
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

    /// Prints what a request came to; the running map follows a changed set.
    fn finish(&mut self, context: &mut Context<'_>, done: Result<Done, String>) {
        let Some(ui) = context.console.as_deref_mut() else {
            return;
        };
        match done {
            Ok(Done::Report(lines)) => lines.into_iter().for_each(|line| ui.source.log(line)),
            Ok(Done::Edited(line)) => {
                ui.source.log(line);
                self.show(context);
            }
            Err(error) => ui.source.log(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AUTO_LOAD, auto_load, runtime};
    use crate::MapExtensions;
    use std::sync::Arc;

    #[test]
    fn startup_honors_persisted_auto_load_setting() {
        let mut config = hl2_ui::config::Config::default();
        assert!(!auto_load(&config));

        let off = Arc::new(MapExtensions::unloaded().unwrap());
        runtime(off.clone()).startup(&config);
        assert!(off.status().contains("no map files"));

        config.extensions.set_bool(AUTO_LOAD, true);
        let text = serde_json::to_string(&config).expect("serialize");
        let loaded: hl2_ui::config::Config = serde_json::from_str(&text).expect("deserialize");
        assert!(auto_load(&loaded));

        let on = Arc::new(MapExtensions::unloaded().unwrap());
        runtime(on.clone()).startup(&loaded);
        assert!(!on.status().contains("no map files"));
    }
}
