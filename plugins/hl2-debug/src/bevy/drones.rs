//! `drone` in the game (`crate::drone`). The console's side answers at once; a system flies the
//! bodies, hands the renderer what pictures were asked for and prints them when they are
//! written. Without a drone neither runs.
use super::{geometry, map_dump, messages::Messages, prompt};
use crate::commands::{MapDumpQuery, NpcDumpQuery, Request};
use crate::drone::silhouette::{Contour, Silhouette};
use crate::drone::survey::{self, Kinds, Solid};
use crate::drone::{self, Command, Order, PREFIX, Pose, Roster};
use crate::geometry::Survey;
use bevy::prelude::{App, IntoScheduleConfigs, Real, Res, ResMut, Resource, Time, Update};
use glam::{Vec2, Vec3};
use hl2_bevy::canvas_renderer::Hud;
use hl2_bevy::extensions::{Context, Input, RuntimeExtension};
use hl2_bevy::loose_models::{LooseModel, LooseModels};
use hl2_bevy::point_view::PointViews;
use hl2_bevy::{gameplay::Gameplay, simulation::Simulation, ui_host::Console};
use hl2_simulation::view_control::View;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

mod fingerprint;
mod pictures;

const MODEL: &str = "models/combine_scanner.mdl";
/// Farther than this the body is a speck, and its outline shows also where nothing hides it.
const PLAIN_SIGHT: f32 = 1500.;
/// How far above the body its name stands, in units.
const TAG_HEIGHT: f32 = 20.;

#[derive(Default)]
struct State {
    roster: Roster,
    survey: Survey,
    pictures: pictures::Pictures,
    /// The last answer of each drone to a question, and whether it was said to be unchanged.
    answers: BTreeMap<(String, String), (u64, bool)>,
    /// The body's contour, once its model is read.
    silhouette: Option<Silhouette>,
    contours: BTreeMap<String, Contour>,
    /// Frames the drones have been out of sight for a picture of the player's view.
    veil: u8,
    /// Seconds the drones have been there, for what moves on the screen.
    clock: f64,
    /// The bodies on show.
    shown: BTreeSet<String>,
}

/// The drones of this game, shared by the console's side and the systems.
#[derive(Resource, Clone, Default)]
pub(super) struct Hangar(Arc<Mutex<State>>);

impl Hangar {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Drones {
    hangar: Hangar,
    prompt: prompt::Control,
    /// The view last put before the player.
    view: Option<View>,
}

pub(super) fn install(app: &mut App, prompt: prompt::Control) {
    let hangar = Hangar::default();
    let Some(mut simulation) = app.world_mut().get_resource_mut::<Simulation>() else {
        return;
    };
    simulation.extensions.push(Box::new(Drones {
        hangar: hangar.clone(),
        prompt,
        view: None,
    }));
    let busy = |hangar: Res<Hangar>| {
        let state = hangar.state();
        !state.roster.drones.is_empty() || !state.shown.is_empty() || state.pictures.busy()
    };
    app.insert_resource(hangar)
        .add_systems(Update, fly.run_if(busy).after(prompt::drive));
}

/// The player's own eye and look, whatever camera is on the screen.
fn player(sim: &Simulation) -> Pose {
    let angles = [-sim.pitch.to_degrees(), sim.yaw.to_degrees()];
    Pose::new(sim.eye().to_array().into(), angles)
}

/// A drone's place beside the player: in the room with them, not behind a wall.
fn beside(sim: &Simulation, index: usize) -> Pose {
    const CLEARANCE: f32 = 20.;
    let player = player(sim);
    player.beside(index, &|along, length| {
        let wall = (sim.physics).impact_ray(player.origin, along, length + CLEARANCE);
        wall.map_or(length, |hit| {
            hit.position.distance(player.origin) - CLEARANCE
        })
    })
}

fn fly(
    hangar: Res<Hangar>,
    (prompt, messages): (Res<prompt::Control>, Option<Res<Messages>>),
    time: Res<Time<Real>>,
    sim: Res<Simulation>,
    mut models: ResMut<LooseModels>,
    mut views: ResMut<PointViews>,
    mut console: ResMut<Console>,
) {
    let mut state = hangar.state();
    let state = &mut *state;
    if !prompt.active() {
        state.remove(|d| d.temporary);
    }
    state.clock += time.delta_secs_f64();
    state.veil = match messages.is_some_and(|m| m.waiting()) {
        true => (state.veil + 1).min(VEILED),
        false => 0,
    };
    let place = |index: usize| beside(&sim, index);
    if !sim.loading {
        state.roster.arrive(&place);
    }
    state.roster.fly(&place, time.delta_secs());
    let watched = state.roster.watched().map(|d| d.name.clone());
    let there = |name: &String| state.roster.drones.iter().any(|d| d.name == *name);
    state.shown.retain(|name| {
        let there = there(name);
        if !there {
            models.remove(&model_name(name));
        }
        there
    });
    for drone in &state.roster.drones {
        let body = &drone.body;
        let model = LooseModel {
            model: MODEL.to_owned(),
            origin: body.pose.origin + body.bob(),
            rotation: body.pose.rotation(),
            tint: drone.theme.tint(),
            // From inside it would cover the view.
            visible: state.veil == 0
                && watched.as_ref() != Some(&drone.name)
                && !sim.background_level,
        };
        models.show(&model_name(&drone.name), model);
        if state.silhouette.is_none() {
            let triangles = models.triangles(&model_name(&drone.name));
            state.silhouette = triangles.map(|t| Silhouette::new(t));
        }
        state.shown.insert(drone.name.clone());
    }
    for line in state.pictures.step(&mut views) {
        console.source.log(line);
    }
}

/// A picture of the player's view is taken once no drone is in it: neither the bodies, which
/// `fly` hides, nor what was drawn on the canvas, which may be a frame older.
const VEILED: u8 = 2;

/// Whether the player's view shows no drone.
pub(super) fn out_of_view(hangar: Option<Res<Hangar>>) -> bool {
    hangar.is_none_or(|hangar| {
        let state = hangar.state();
        state.roster.drones.is_empty() || state.veil >= VEILED
    })
}

fn model_name(drone: &str) -> String {
    format!("{PREFIX} {drone}")
}

impl State {
    fn remove(&mut self, which: impl Fn(&drone::Drone) -> bool) -> Vec<String> {
        let gone = self.roster.remove(which);
        for name in &gone {
            self.pictures.forget(name);
            self.contours.remove(name);
            self.answers.retain(|(drone, _), _| drone != name);
        }
        gone
    }

    /// Carries a command out and returns the line that answers it.
    fn command(
        &mut self,
        command: Command,
        (sim, game): (&Simulation, &Gameplay),
        temporary: bool,
    ) -> Result<String, String> {
        let (name, order) = match command {
            Command::List => {
                let drones: Vec<Value> = self.roster.drones.iter().map(drone::place).collect();
                let watched = self.roster.watched().map(|d| &d.name);
                let told = json!({"drones": drones, "watched": watched});
                return Ok(drone::told("list", told));
            }
            Command::Spawn { name, theme, at } => {
                let at = at.map(Vec3::from_array);
                (self.roster).spawn((&name, theme), at, &|i| beside(sim, i), temporary)?;
                return Ok(self.told("spawn", &name));
            }
            Command::Remove(name) => {
                self.roster.get(&name)?;
                return Ok(removed(&self.remove(|d| d.name == name)));
            }
            Command::RemoveAll => return Ok(removed(&self.remove(|_| true))),
            Command::WatchOff => {
                self.roster.watch(None);
                return Ok(format!("{PREFIX} watch off"));
            }
            Command::Order(name, Order::Picture { quality, force }) if name == drone::PLAYER => {
                return self.picture((&name, quality), (sim, game), player(sim), force);
            }
            Command::Order(name, order) => (name, order),
        };
        let drone = self.roster.get_mut(&name)?;
        if drone.follow {
            // The last frame's place would be behind the player.
            let index = self.roster.drones.iter().position(|d| d.name == name);
            let pose = beside(sim, index.unwrap_or_default());
            self.roster.get_mut(&name)?.pose = pose;
        }
        let drone = self.roster.get_mut(&name)?;
        let pose = drone.pose;
        match order {
            Order::Go { to, angles } => {
                let angles = angles.unwrap_or([pose.pitch, pose.yaw]);
                (drone.pose, drone.follow) = (Pose::new(to.into(), angles), false);
            }
            Order::Look(point) => {
                (drone.pose, drone.follow) = (pose.facing(point.into()), false);
            }
            Order::Turn(angles) => {
                (drone.pose, drone.follow) = (Pose::new(pose.origin, angles), false);
            }
            Order::Follow => drone.follow = true,
            Order::Stay => drone.follow = false,
            Order::Pos => {}
            Order::Watch => {
                self.roster.watch(Some(&name));
                return Ok(format!("{PREFIX} watch {name}; drone watch off returns"));
            }
            Order::Map(radius) => {
                let point = pose.origin.to_array();
                let near = MapDumpQuery::Near { point, radius };
                return Ok(self.answer(&name, "map", radius, map_dump::value(sim, game, near)));
            }
            Order::Npc(radius) => {
                let near = NpcDumpQuery::Nearby(radius);
                let found = super::agent::npc_value_from(pose.origin, game, near);
                return Ok(self.answer(&name, "npc", radius, found));
            }
            Order::Geometry(radius, kinds) => {
                let found = self.geometry((sim, game), (pose, radius, kinds));
                return Ok(self.answer(&name, "geometry", (radius, kinds), found));
            }
            Order::Picture { quality, force } => {
                return self.picture((&name, quality), (sim, game), pose, force);
            }
            Order::Status(status) => drone.status = status,
        }
        Ok(self.told("pos", &name))
    }

    fn picture(
        &mut self,
        (name, quality): (&str, drone::Quality),
        now: (&Simulation, &Gameplay),
        pose: Pose,
        force: bool,
    ) -> Result<String, String> {
        let print = fingerprint::picture(now, pose, quality);
        self.pictures.ask((name, quality), pose, print, force)
    }

    fn told(&self, what: &str, name: &str) -> String {
        let place = self.roster.get(name).map(drone::place);
        drone::told(what, place.unwrap_or_default())
    }

    /// The line of an answer, or that it is still the last one. Asked again it is told in full,
    /// as who asks may not have seen it.
    fn answer(
        &mut self,
        name: &str,
        what: &str,
        question: impl std::fmt::Debug,
        found: Value,
    ) -> String {
        let mut still = found.clone();
        if let Some(fields) = still.as_object_mut() {
            fields.remove("time");
        }
        let print = fingerprint::text(&still);
        let key = (name.to_owned(), format!("{what} {question:?}"));
        let last = self.answers.get(&key);
        let unchanged = last == Some(&(print, false));
        self.answers.insert(key, (print, unchanged));
        match unchanged {
            true => {
                let told = json!({"unchanged": true, "repeat": "ask once more for all of it"});
                drone::told(what, told)
            }
            false => drone::told(what, found),
        }
    }

    fn geometry(
        &mut self,
        (sim, game): (&Simulation, &Gameplay),
        asked: (Pose, f32, Kinds),
    ) -> Value {
        let entity_pose = |id: usize| geometry::pose(game, id);
        let solids = match asked.2.colliders {
            true => colliders(sim, game),
            false => Vec::new(),
        };
        let marks = game.impacts.marks.iter().filter_map(|mark| {
            let points = mark.vertices.iter().map(|v| v.position);
            Some(Solid {
                what: json!({"material": mark.material, "from": "impact", "on": mark.entity}),
                bounds: survey::bounds(points)?,
            })
        });
        let marks = marks.collect();
        survey::around(
            &mut self.survey,
            &game.world,
            asked,
            &entity_pose,
            (solids, marks),
        )
    }
}

fn removed(names: &[String]) -> String {
    format!("{PREFIX} remove {}", json!(names))
}

/// The box around the colliders of every entity that has some.
fn colliders(sim: &Simulation, game: &Gameplay) -> Vec<Solid> {
    let entities = game.world.entities.iter().enumerate();
    entities
        .filter_map(|(id, entity)| {
            let bounds = sim.physics.entity_world_bounds(id)?;
            let what = json!({"id": id, "class": entity.class(), "name": entity.get("targetname")});
            Some(Solid { what, bounds })
        })
        .collect()
}

impl RuntimeExtension for Drones {
    fn effect(&mut self, context: &mut Context<'_>, event: &Value) -> bool {
        let Ok(Request::Drone(command)) = serde_json::from_value(event.clone()) else {
            return false;
        };
        let Some(ui) = context.console.as_deref_mut() else {
            return false;
        };
        let sim = &*context.simulation;
        let game = context.gameplay.as_deref();
        let answer = match game.filter(|_| !sim.background_level && !sim.loading) {
            Some(game) => {
                let temporary = self.prompt.serving();
                (self.hangar.state()).command(command, (sim, game), temporary)
            }
            None => Err("a drone needs a loaded map".to_owned()),
        };
        ui.source
            .log(answer.unwrap_or_else(|error| format!("{PREFIX}: {error}")));
        true
    }

    /// Each frame, so that the view also changes and moves while the game is paused.
    fn input(&mut self, context: &mut Context<'_>, _input: &Input<'_>) {
        let view = self.view();
        if view.is_none() && self.view.is_none() {
            return;
        }
        let shown = &mut context.simulation.view_control;
        if shown.is_none() || *shown == self.view {
            *shown = view;
        }
        self.view = view;
    }

    fn view(&self) -> Option<View> {
        let state = self.hangar.state();
        let pose = state.roster.watched()?.body.pose;
        Some(View {
            origin: pose.origin,
            pitch: pose.pitch,
            yaw: pose.yaw,
            roll: 0.,
            freeze_player: true,
        })
    }

    fn present_under_ui(&mut self, context: &mut Context<'_>, hud: &mut Hud) {
        let mut state = self.hangar.state();
        let state = &mut *state;
        if state.roster.drones.is_empty() || state.veil > 0 || context.simulation.background_level {
            return;
        }
        let (Some(ui), Some(view)) = (context.console.as_deref(), hud.world_view()) else {
            return;
        };
        let size = [hud.source.canvas.width(), hud.source.canvas.height()];
        let camera = geometry::camera(view, size.map(|v| v as u32));
        let painter = crate::painter(&ui.source);
        // A camera of the map goes before a drone's.
        let shown = self.view.is_some() && context.simulation.view_control == self.view;
        let watched = (state.roster.watched().filter(|_| shown)).map(|d| d.name.as_str());
        for drone in &state.roster.drones {
            let colour = drone.theme.label();
            let status = state.roster.status(drone, ui.source.snapshot());
            let tag = |name: &str, at: Vec2| {
                painter.draw_tag(name, at, colour);
                if let Some(status) = &status {
                    painter.draw_status(status, at, colour, state.clock);
                }
            };
            if watched == Some(drone.name.as_str()) {
                // Whose eyes these are.
                let at = Vec2::new(size[0] / 2., size[1] - 40. * painter.scale);
                tag(&drone.name, at);
                continue;
            }
            let body = &drone.body;
            let origin = body.pose.origin + body.bob();
            let way = origin - camera.origin;
            let (along, away) = (way.normalize_or_zero(), way.length());
            let wall = || (context.simulation.physics).impact_ray(camera.origin, along, away);
            let lost = away > PLAIN_SIGHT || wall().is_some();
            if let (true, Some(silhouette)) = (lost, &mut state.silhouette) {
                let known = state.contours.entry(drone.name.clone()).or_default();
                let place = (origin, body.pose.rotation());
                let contour = silhouette.seen(&camera, place, known);
                painter.draw_contour(&contour, colour);
            }
            if let Some(at) = camera.project(origin + Vec3::Z * TAG_HEIGHT) {
                let name = match lost {
                    true => format!("{}  {away:.0}", drone.name),
                    false => drone.name.clone(),
                };
                tag(&name, at - Vec2::Y * 22. * painter.scale);
            }
        }
    }

    fn map_changed(&mut self, _simulation: &mut Simulation) {
        let mut state = self.hangar.state();
        state.roster.leave();
        state.answers.clear();
        state.pictures.forget_all();
        state.survey = Survey::default();
    }

    fn shutdown(&mut self) {
        // The folder of the pictures goes with them.
        self.hangar.state().pictures = pictures::Pictures::default();
    }
}
