//! Host adapter for the objectives runner. `input()` (every frame, also in replays and without
//! a HUD) samples the world and advances the runner; `present()` caches the profiler status
//! (only reachable there) and draws the card. While no plan is loaded every hook returns at once.
mod card;
pub(crate) mod snapshot;
#[cfg(test)]
mod tests;

use crate::objectives::command::Command;
use crate::objectives::hud_text::{Words, completion_visible};
use crate::objectives::plan::{MAX_PLAN_BYTES, OnFinish, Plan};
use crate::objectives::world::{Profiling, Stamp, TraceFacts, WorldSnapshot};
use crate::objectives::{Outcome, Phase, Runner};
use hl2_bevy::extensions::Context;
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use hl2_bevy::ui_host::Console;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// The preloaded UI wave played when a task completes.
const COMPLETE_SOUND: &str = "ui/buttonclickrelease.wav";

type PendingPlan = Arc<OnceLock<Result<Plan, String>>>;

#[derive(Default)]
pub struct Objectives {
    runner: Runner,
    death_reload: bool,
    /// A plan file being read off the frame thread.
    pending: Option<(String, PendingPlan)>,
    /// A standalone plan waiting for its declared `map` to finish loading before arming.
    awaiting_map: Option<(String, Plan)>,
    /// A mid-plan map transition in flight for a sequential node's `"map"` field.
    transition_map: Option<String>,
    tracking: snapshot::Tracking,
    /// Entity ids of the plan's targetnames on the current map.
    names: BTreeMap<String, Option<usize>>,
    names_world_len: Option<usize>,
    profiling: Profiling,
    fps: Option<f64>,
    frame: u64,
    /// Monotonic virtual time fed to the runner, accumulated from scene seconds.
    virtual_now: Duration,
    last_scene_time: Option<f64>,
    /// Recently completed, failed and timed-out tasks.
    recent: Vec<(usize, Outcome, Instant)>,
    words: Option<Words>,
    card: card::Card,
    /// When the session finished: the card hides as a completed task row does
    /// (`completion_visible`).
    finished_at: Option<Instant>,
}

fn unix_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64())
}

/// Reads and validates a plan file on a background thread.
fn read_plan(path: &str) -> PendingPlan {
    let cell = PendingPlan::default();
    let (result, path) = (cell.clone(), path.to_owned());
    std::thread::spawn(move || {
        hl2_bevy::priority::set_current_thread(hl2_bevy::priority::Priority::Background);
        let read = || -> Result<Plan, String> {
            let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
            if size > MAX_PLAN_BYTES {
                return Err(format!("{size} bytes; plans are at most {MAX_PLAN_BYTES}"));
            }
            Plan::parse(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
        };
        let _ = result.set(read());
    });
    cell
}

fn installed_map<'a>(sim: &Simulation, game: Option<&'a Gameplay>) -> Option<&'a str> {
    game.filter(|_| !sim.loading && !sim.background_level)
        .map(|game| game.world.name.as_str())
}

fn navigation_key(phase: Phase, input: &hl2_bevy::extensions::Input<'_>) -> Option<Command> {
    use bevy::prelude::KeyCode;
    if phase != Phase::Running || !input.focused || !input.cursor_grabbed {
        return None;
    }
    if input.keys.just_pressed(KeyCode::Digit9) {
        Some(Command::Previous)
    } else if input.keys.just_pressed(KeyCode::Digit0) {
        Some(Command::Skip(None))
    } else {
        None
    }
}

impl Objectives {
    /// Advances the virtual clock by the scene time since the last stamp (a decrease is a
    /// new map's restarted clock, counted from zero, like `CounterFold`) and stamps now.
    fn stamp(&mut self, scene_time: Option<f64>) -> Stamp {
        if let Some(t) = scene_time.filter(|t| t.is_finite()) {
            let delta = match self.last_scene_time {
                Some(last) if t >= last => t - last,
                Some(_) => t,
                None => 0.,
            };
            self.virtual_now += Duration::from_secs_f64(delta.max(0.));
            self.last_scene_time = Some(t);
        }
        Stamp {
            now: self.virtual_now,
            unix_seconds: unix_seconds(),
            frame: self.frame,
        }
    }

    pub(super) fn navigation(
        &mut self,
        context: &mut Context<'_>,
        input: &hl2_bevy::extensions::Input<'_>,
    ) {
        let Some(command) = navigation_key(self.runner.phase(), input) else {
            return;
        };
        let Some(ui) = context.console.as_deref_mut() else {
            return;
        };
        let Some(game) = context.gameplay.as_deref_mut() else {
            return;
        };
        if !snapshot::live(context.simulation, game, Some(ui)) {
            return;
        }
        context.simulation.input_claims.keyboard = true;
        self.command(context.simulation, Some(game), ui, command);
    }
    /// One frame: adopts a finished plan read, samples the world and advances the session.
    pub fn input(&mut self, context: &mut Context<'_>) {
        if self.runner.is_idle() && self.pending.is_none() {
            return;
        }
        self.frame += 1;
        let Some(ui) = context.console.as_deref_mut() else {
            return;
        };
        self.adopt_pending(
            ui,
            installed_map(context.simulation, context.gameplay.as_deref()),
        );
        if self.runner.is_idle() {
            return;
        }
        let sim = &mut *context.simulation;
        let game = context.gameplay.as_deref_mut();
        let scene_time = game.as_deref().map(|game| game.scene.time);
        let stamp = self.stamp(scene_time);
        match game {
            Some(game) if !sim.loading => {
                self.sample(game);
                let live = snapshot::live(sim, game, Some(&*ui));
                let poses = snapshot::Poses {
                    game,
                    physics: &sim.physics,
                    names: &self.names,
                };
                let (yaw, pitch) = (sim.yaw.to_degrees(), -sim.pitch.to_degrees());
                let world = WorldSnapshot {
                    map: &game.world.name,
                    live,
                    eye: sim.eye(),
                    yaw,
                    pitch,
                    flashlight: game.scene.flashlight.state().is_some_and(|f| f.on),
                    active_weapon: &game.inventory.active,
                    owned_weapons: game.inventory.owned.len(),
                    counters: self.tracking.fold.totals,
                    spawned: &self.tracking.spawned,
                    kills: &self.tracking.kills,
                    fps: self.fps,
                    entities: &poses,
                };
                self.runner.update(stamp, Some(&world), &self.profiling);
                self.drain(ui, sim, Some(game));
            }
            game => {
                self.runner.update(stamp, None, &self.profiling);
                self.drain(ui, sim, game);
            }
        }
    }
    fn sample(&mut self, game: &Gameplay) {
        let world_len = game.world.entities.len();
        if self.names_world_len != Some(world_len) {
            let session = self.runner.session().expect("session");
            self.names = snapshot::resolve_names(game, &session.targetnames());
            self.names_world_len = Some(world_len);
        }
        self.tracking.sample(game);
    }
    fn adopt_pending(&mut self, ui: &mut Console, current_map: Option<&str>) {
        let Some((path, cell)) = &self.pending else {
            return;
        };
        let Some(result) = cell.get() else {
            return;
        };
        let line = match result {
            Ok(plan) => self.adopt(plan.clone(), ui, current_map),
            Err(error) => format!("objectives: could not load {path}: {error}"),
        };
        ui.source.log(line);
        self.pending = None;
    }
    /// Requests any required map load before arming the plan.
    fn adopt(&mut self, plan: Plan, ui: &mut Console, current_map: Option<&str>) -> String {
        self.transition_map = None;
        if let Some(map) = plan.map_to_load(current_map).map(str::to_owned) {
            let line = format!("objectives: loading map {map} for \"{}\"", plan.title());
            self.awaiting_map = Some((map.clone(), plan));
            for effect in ui.source.execute(&format!("map {map}")) {
                ui.source.defer(effect);
            }
            return line;
        }
        self.awaiting_map = None;
        self.arm(plan, ui)
    }
    /// Arms `plan`, resetting tracking and the per-map name lookup.
    fn arm(&mut self, plan: Plan, ui: &Console) -> String {
        self.words = Some(Words::resolve(|token| {
            ui.source.resources().localization.text(token)
        }));
        self.tracking = snapshot::Tracking::default();
        self.names_world_len = None;
        self.recent.clear();
        self.finished_at = None;
        self.fps = None;
        self.runner.load(plan)
    }
    /// Arms a standalone plan (or resumes a mid-plan map transition) once its map loads.
    pub fn map_loaded(&mut self, ui: &mut Console, sim: &mut Simulation, map: &str, success: bool) {
        if self
            .transition_map
            .as_ref()
            .is_some_and(|expected| expected.eq_ignore_ascii_case(map))
        {
            self.transition_map = None;
            if success {
                self.names_world_len = None;
                self.runner.map_loaded(map);
            } else {
                let now = self.stamp(None);
                if self.runner.map_load_failed(map, now) {
                    self.drain(ui, sim, None);
                }
            }
            return;
        }
        let Some((expected, _)) = &self.awaiting_map else {
            return;
        };
        if !expected.eq_ignore_ascii_case(map) {
            return;
        }
        let (_, plan) = self.awaiting_map.take().expect("checked");
        let line = if success {
            self.arm(plan, ui)
        } else {
            format!(
                "objectives: {map} did not load; dropped \"{}\"",
                plan.title()
            )
        };
        ui.source.log(line);
    }
    pub(super) fn loading_started(&mut self, dead: bool) {
        self.death_reload = dead && self.transition_map.is_none() && self.awaiting_map.is_none();
    }
    /// A replaced gameplay map takes its plan along unless it is the incoming map requested
    /// by the active plan itself. A plan file still being read is kept so `load` survives.
    pub fn map_unloaded(&mut self, ui: &mut Console, incoming_gameplay_map: Option<&str>) {
        if self.runner.is_idle() {
            return;
        }
        if std::mem::take(&mut self.death_reload)
            && let Some(map) = incoming_gameplay_map
        {
            let stamp = self.stamp(None);
            if self.runner.respawn(map, stamp) {
                self.recent.clear();
                return;
            }
        }
        if incoming_gameplay_map.is_some_and(|map| {
            self.transition_map
                .as_deref()
                .is_some_and(|expected| expected.eq_ignore_ascii_case(map))
        }) {
            self.recent.clear();
            return;
        }
        self.transition_map = None;
        self.runner.clear();
        self.recent.clear();
        self.finished_at = None;
        ui.source
            .log("objectives: cleared (the map was unloaded)".to_owned());
    }
    /// Applies what the runner asked for: console lines (deferred, so every contributor's
    /// effects dispatch outside this hook), log lines, completion feedback and the finish action.
    fn drain(&mut self, ui: &mut Console, sim: &mut Simulation, game: Option<&mut Gameplay>) {
        let Some(outputs) = self.runner.outputs() else {
            return;
        };
        for line in outputs.log.drain(..) {
            bevy::log::info!(target: "hl2rs_capture", "{line}");
            ui.source.log(line);
        }
        for line in outputs.commands.drain(..) {
            for mut effect in ui.source.execute(&line) {
                if let hl2_ui::console::Effect::Extension(request) = &mut effect
                    && request.get("type").and_then(serde_json::Value::as_str) == Some("caption")
                    && let Some(objective) = request
                        .get_mut("value")
                        .and_then(|v| v.get_mut("objective"))
                {
                    *objective = true.into();
                }
                ui.source.defer(effect);
            }
        }
        if let Some(map) = outputs.load_map.take() {
            self.transition_map = Some(map.clone());
            for effect in ui.source.execute(&format!("map {map}")) {
                ui.source.defer(effect);
            }
        }
        let completed = !outputs.completed.is_empty();
        // Card fades are presentation time (wall clock), unlike the runner's virtual stamps.
        let now = Instant::now();
        self.recent.retain(|&(_, outcome, at)| {
            card::recent_visible(outcome, now.saturating_duration_since(at))
        });
        self.recent.extend(
            outputs
                .completed
                .drain(..)
                .map(|task| (task, Outcome::Completed, now))
                .chain(
                    outputs
                        .unsuccessful
                        .drain(..)
                        .map(|(task, outcome)| (task, outcome, now)),
                ),
        );
        if completed && let Some(game) = game {
            game.sound_requests
                .push(hl2_simulation::sounds::SoundRequest::ui(COMPLETE_SOUND));
        }
        match outputs.finish.take() {
            Some(OnFinish::FinishTrace) => sim.finish_trace = true,
            Some(OnFinish::AutoExit) => {
                sim.finish_trace = true;
                ui.quit_requested = true;
            }
            Some(OnFinish::KeepOpen) | None => {}
        }
    }
    /// `objectives`; lines logged here reach a remote console client too.
    pub fn command(
        &mut self,
        sim: &mut Simulation,
        game: Option<&mut Gameplay>,
        ui: &mut Console,
        command: Command,
    ) {
        let scene_time = game.as_deref().map(|game| game.scene.time);
        let stamp = self.stamp(scene_time);
        let result = match command {
            Command::Load(path) => {
                let line = format!("objectives: loading {path}");
                self.pending = Some((path.clone(), read_plan(&path)));
                Ok(Some(line))
            }
            Command::Push(json) => Plan::parse(&json)
                .map(|plan| Some(self.adopt(plan, ui, installed_map(sim, game.as_deref())))),
            Command::Start => self.runner.start().map(|()| None),
            Command::Pause => self.runner.set_paused(true).map(|()| None),
            Command::Resume => self.runner.set_paused(false).map(|()| None),
            Command::Previous => self.runner.previous(stamp).map(|()| {
                self.recent.clear();
                None
            }),
            Command::Skip(target) => self
                .runner
                .skip(target.as_deref(), stamp)
                .map(|n| Some(format!("objectives: skipped {n} task(s)"))),
            Command::Stop => {
                self.transition_map = None;
                self.runner.stop(stamp).map(|()| None)
            }
            Command::Clear => {
                self.runner.clear();
                self.pending = None;
                self.awaiting_map = None;
                self.transition_map = None;
                Ok(Some("objectives: cleared".to_owned()))
            }
            Command::Status => {
                for line in self.status(stamp.now) {
                    ui.source.log(line);
                }
                Ok(None)
            }
        };
        match result {
            Ok(Some(line)) | Err(line) => ui.source.log(line),
            Ok(None) => {}
        }
        self.drain(ui, sim, game);
    }
    /// `objectives status`: the session's lines, or what is loading.
    fn status(&self, now: Duration) -> Vec<String> {
        match (self.runner.session(), &self.pending, &self.awaiting_map) {
            (Some(session), _, _) => session
                .localized_status_lines(now, self.words.as_ref().expect("loaded plan's words")),
            (None, Some((path, _)), _) => vec![format!("objectives: loading {path}")],
            (None, None, Some((map, plan))) => {
                vec![format!(
                    "objectives: loading map {map} for \"{}\"",
                    plan.title()
                )]
            }
            (None, None, None) => vec!["objectives: no plan (objectives load <path>)".to_owned()],
        }
    }
    pub fn map_installed(&mut self) {
        if self.runner.is_idle() {
            return;
        }
        self.tracking.map_installed();
        self.names_world_len = None;
    }
    /// Caches this frame's profiler status and draws the card over gameplay and the pause
    /// menu (not on menu background levels or under the open console).
    pub fn present(
        &mut self,
        context: &mut Context<'_>,
        hud: &hl2_bevy::canvas_renderer::Hud,
        top: f32,
    ) {
        if self.runner.is_idle() {
            return;
        }
        self.profiling = profiling(hud.profiling());
        let fps = hud.frame_statistics().0;
        self.fps = (fps.is_finite() && fps > 0.).then_some(fps);
        let now = Instant::now();
        if self.runner.phase() == Phase::Finished {
            let at = *self.finished_at.get_or_insert(now);
            if !completion_visible(now.saturating_duration_since(at)) {
                return;
            }
        } else {
            self.finished_at = None;
        }
        let (Some(ui), Some(weapon), Some(words)) = (
            context.console.as_deref(),
            hud.source.weapon.as_ref(),
            self.words.as_ref(),
        ) else {
            return;
        };
        let sim = &*context.simulation;
        if sim.background_level || sim.loading || ui.source.console_open() {
            return;
        }
        self.recent.retain(|&(_, outcome, at)| {
            card::recent_visible(outcome, now.saturating_duration_since(at))
        });
        self.card.draw(&card::Frame {
            runner: &self.runner,
            profiling: &self.profiling,
            recent: &self.recent,
            now,
            virtual_now: self.virtual_now,
            hud: weapon,
            loc: &ui.source.resources().localization,
            keys: &ui.source.config.keys,
            words,
            top,
        });
    }
    /// `render.simulation.debug_objectives` while a plan is loaded.
    pub fn report(&self) -> Option<serde_json::Value> {
        self.runner
            .session()
            .map(|session| session.report(self.virtual_now))
    }
}

/// The runner's view of the host's profiler status.
fn profiling(snapshot: Option<hl2_bevy::performance::status::ProfilingSnapshot>) -> Profiling {
    use hl2_bevy::performance::status::RecorderState;
    let Some(snapshot) = snapshot else {
        return Profiling::default();
    };
    Profiling {
        stages_present: snapshot.stages.is_some(),
        stages_recording: snapshot
            .stages
            .is_some_and(|s| s.state == RecorderState::Recording),
        stage_elapsed: snapshot.stages.map(|s| s.elapsed).unwrap_or_default(),
        stage_sample: snapshot.stages.map(|s| s.frames),
        trace: snapshot.trace.map(|t| TraceFacts {
            recording: t.state == RecorderState::Recording,
            finished: t.state == RecorderState::Finished,
            elapsed: t.elapsed,
            bytes: t.bytes,
        }),
    }
}
