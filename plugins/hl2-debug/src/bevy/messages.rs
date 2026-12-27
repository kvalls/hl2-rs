//! `say_context` in the game (`crate::messages`). The command only queues the text. A system late
//! in the same frame, when the camera that will draw it stands where it will, copies the state
//! and asks for the picture; a thread writes the files, and then the console prints the line.
use super::{agent, geometry, map_dump, prompt};
use crate::commands::{NpcDumpQuery, Request};
use crate::messages::snapshot::{Player, Seen, Snapshot};
use bevy::ecs::system::SystemParam;
use bevy::prelude::{
    App, First, GlobalTransform, IntoScheduleConfigs, PostUpdate, Projection, Query, Res, ResMut,
    Resource, TransformSystems, With,
};
use hl2_bevy::extensions::{Context, RuntimeExtension, WorldView};
use hl2_bevy::{gameplay::Gameplay, simulation::Simulation, ui_host::Console};
use hl2_ui::console::{Mode, Window};
use source_ui::console::panel::Level;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

pub(super) mod picture;
mod worker;

/// How far NPCs are saved.
const NPC_RANGE: f32 = 2048.;
/// How far the crosshair looks for an NPC.
const AIM_RANGE: f32 = 8192.;

/// A text, with where the player was when it was sent: a later command of the same frame can
/// move them, while the camera follows on the next one.
struct Sent {
    text: String,
    player: Player,
    /// Taken for `prompt`: its folder goes to the agent and no line is printed.
    prompt: bool,
}

/// Messages sent and not yet looked at, oldest first.
type Queue = Arc<Mutex<VecDeque<Sent>>>;

/// Takes the messages from the console.
struct Inbox {
    queue: Queue,
    prompt: prompt::Control,
}

impl RuntimeExtension for Inbox {
    fn effect(&mut self, context: &mut Context<'_>, event: &serde_json::Value) -> bool {
        let (text, prompt) = match serde_json::from_value(event.clone()) {
            Ok(Request::AgentMessage(text)) => (text, false),
            Ok(Request::Prompt(text)) => {
                let Some(ui) = context.console.as_deref_mut() else {
                    return false;
                };
                if !self.prompt.begin(ui, &text) {
                    return true;
                }
                (text, true)
            }
            Ok(Request::PromptCancel) => {
                if let Some(ui) = context.console.as_deref_mut() {
                    self.prompt.cancel(context.simulation, ui);
                }
                return true;
            }
            _ => return false,
        };
        let player = player(context.simulation);
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.push_back(Sent {
            text,
            player,
            prompt,
        });
        true
    }

    fn shutdown(&mut self) {
        self.prompt.stop();
    }
}

#[derive(Resource)]
pub(super) struct Messages {
    queue: Queue,
    worker: worker::Worker,
}

impl Messages {
    /// Whether a frame is about to be pictured.
    pub(super) fn waiting(&self) -> bool {
        let queue = self.queue.lock();
        !queue.unwrap_or_else(PoisonError::into_inner).is_empty()
    }

    /// Has the coming frame pictured for `prompt`; its folder follows as the request's did.
    pub(super) fn picture_for_prompt(&self, sim: &Simulation) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.push_back(Sent {
            text: String::new(),
            player: player(sim),
            prompt: true,
        });
    }
}

pub(super) fn install(app: &mut App) {
    let queue = Queue::default();
    let Some(mut simulation) = app.world_mut().get_resource_mut::<Simulation>() else {
        return;
    };
    let control = prompt::Control::default();
    simulation.extensions.push(Box::new(Inbox {
        queue: queue.clone(),
        prompt: control.clone(),
    }));
    super::drones::install(app, control.clone());
    prompt::install(app, control);
    app.insert_resource(Messages {
        queue,
        worker: worker::Worker::default(),
    });
    picture::install(app);
    app.add_systems(
        First,
        print_finished.run_if(|m: Res<Messages>| m.worker.busy()),
    )
    .add_systems(
        PostUpdate,
        take_message
            .run_if(waiting)
            .run_if(super::drones::out_of_view)
            .after(TransformSystems::Propagate)
            .before(bevy::asset::AssetEventSystems),
    );
}

/// The player's own look, also while another camera is on the screen.
fn player(sim: &Simulation) -> Player {
    let (yaw, pitch) = (sim.yaw, sim.pitch);
    Player {
        feet: sim.feet(),
        eye: sim.eye(),
        pitch: -pitch.to_degrees(),
        yaw: yaw.to_degrees(),
    }
}

fn waiting(messages: Res<Messages>) -> bool {
    messages.waiting()
}

#[derive(SystemParam)]
struct Scene<'w, 's> {
    simulation: Res<'w, Simulation>,
    gameplay: Option<Res<'w, Gameplay>>,
    console: ResMut<'w, Console>,
    camera:
        Query<'w, 's, (&'static GlobalTransform, &'static Projection), With<hl2_bevy::FlyCamera>>,
}

/// Copies this frame for the oldest message. Two in one frame get a frame each.
fn take_message(mut messages: ResMut<Messages>, mut scene: Scene, mut camera: picture::HudView) {
    let sent = {
        let mut queue = messages
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        queue.pop_front()
    };
    let Some(sent) = sent else {
        return;
    };
    let start = std::time::Instant::now();
    let prompt = sent.prompt;
    let view = (scene.camera.single().ok())
        .and_then(|(at, projection)| WorldView::of(at, projection))
        .filter(|_| scene.gameplay.is_some());
    let menu = menu_open(&scene.console.source);
    let world_only = menu || scene.console.source.console_shown();
    let pictures = camera.take(picture::Wanted {
        world: view.is_some() && world_only,
        screen: menu || !world_only,
    });
    // Without a picture the crosshair still needs the shape of one.
    let size = Some(pictures.size).filter(|s| s[0] > 0 && s[1] > 0);
    let size = size.unwrap_or([1280, 720]);
    let snapshot = Snapshot {
        camera: view.map(|view| geometry::camera(view, size)),
        ..scene.snapshot(sent, view)
    };
    let (text, map) = (snapshot.text.clone(), snapshot.map_name().to_owned());
    let job = worker::Job {
        snapshot,
        pictures,
        prompt,
    };
    if let Err(error) = messages.worker.send(job) {
        let line = crate::messages::line(&text, &map, None, Err(&error.to_string()));
        scene.console.source.print(Level::ChatLocal, line);
    }
    bevy::log::debug!("say_context: copied the frame in {:?}", start.elapsed());
}

/// A menu or a dialog is on the screen; the console by itself is none.
fn menu_open(console: &hl2_ui::console::Console) -> bool {
    !matches!(console.mode(), Mode::Gameplay | Mode::Console)
        || console.open_windows().iter().any(|w| *w != Window::Console)
        || console.background_level()
}

impl Scene<'_, '_> {
    fn snapshot(&mut self, Sent { text, player, .. }: Sent, view: Option<WorldView>) -> Snapshot {
        let sim = &*self.simulation;
        let game = self.gameplay.as_deref();
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let mut ui = agent::ui_value(sim, &mut self.console);
        ui["restart"] = agent::resume_line(sim, game, &self.console).into();
        ui["inventory"] = game.map_or(serde_json::Value::Null, |g| serde_json::json!(g.inventory));
        let loaded = self.console.source.loaded_map.as_ref();
        Snapshot {
            text,
            unix: since.map_or(0., |d| d.as_secs_f64()),
            game: loaded.map(|m| m.game.to_string()),
            map: loaded.map(|m| m.map.clone()),
            background: sim.background_level,
            paused: sim.paused,
            map_time: game.map_or(0., |g| g.scene.time),
            player,
            camera: None,
            world: game.map(|g| g.world.clone()),
            entities: game.map_or_else(Vec::new, |g| seen(sim, g)),
            npc: (game.zip(view)).and_then(|(g, view)| npc_aimed_at(sim, g, view)),
            npcs: game.map_or(serde_json::Value::Null, |g| {
                agent::npc_value(sim, g, NpcDumpQuery::Nearby(NPC_RANGE))
            }),
            ui,
        }
    }
}

fn seen(sim: &Simulation, game: &Gameplay) -> Vec<Seen> {
    let ids = 0..game.world.entities.len();
    ids.map(|id| {
        let Some(state) = game.scene.states.get(id) else {
            return Seen::default();
        };
        Seen {
            origin: map_dump::origin(sim, game, id),
            pose: geometry::pose(game, id),
            visible: state.visible,
            killed: state.killed,
            animation: state.animation.clone(),
            value: state.value,
        }
    })
    .collect()
}

fn npc_aimed_at(
    sim: &Simulation,
    game: &Gameplay,
    view: WorldView,
) -> Option<(usize, glam::Vec3, f32)> {
    let hit = (sim.physics).impact_ray(view.origin, view.forward, AIM_RANGE)?;
    let entity = game.world.entities.get(hit.entity)?;
    let distance = hit.position.distance(view.origin);
    (entity.class().starts_with("npc_")).then_some((hit.entity, hit.position, distance))
}

/// The line comes once the files are there, so whoever reads it can open them.
fn print_finished(
    mut messages: ResMut<Messages>,
    mut console: ResMut<Console>,
    prompt: Res<prompt::Control>,
) {
    while let Some(finished) = messages.worker.finished() {
        match finished {
            worker::Finished::Line(line) => console.source.print(Level::ChatLocal, line),
            worker::Finished::Folder(folder) => prompt.folder(folder),
        }
    }
}
