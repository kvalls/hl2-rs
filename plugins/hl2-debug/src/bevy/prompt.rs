//! `prompt` in the game (`crate::prompt`): once the snapshot is written, the agent runs beside
//! the game. Its commands arrive on the server's threads and run here one at a time, as the
//! remote console's do, and it gets each answer once the console has been quiet.
use super::messages::Messages;
use crate::prompt::launch::{self, Run};
use crate::prompt::{self, Agent, Limits, mcp};
use bevy::prelude::{App, IntoScheduleConfigs, Res, ResMut, Resource, Update};
use hl2_bevy::{gameplay::Gameplay, simulation::Simulation, ui_host::Console};
use hl2_ui::extensions::TextFiles;
use source_ui::console::panel::Level;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

mod files;
mod process;

/// An answer is complete once nothing more was printed for this long.
const QUIET: Duration = Duration::from_millis(1200);
/// The longest one command is waited for, and the longest answer kept.
const LONGEST: Duration = Duration::from_secs(30);
const ANSWER_LIMIT: usize = 12 * 1024;

struct Call {
    command: String,
    reply: SyncSender<Result<String, String>>,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Command,
    /// A file was edited: `command` says which, and nothing is run.
    Edit,
    /// The game is pictured anew; the answer is the folder with the pictures.
    Look,
}

/// The server's side of the tools.
struct Bridge {
    calls: Mutex<Sender<Call>>,
    folder: PathBuf,
    files: Vec<Arc<dyn TextFiles>>,
}

impl Bridge {
    /// Hands a call to the game's thread and waits for its answer.
    fn ask(&self, command: String, kind: Kind) -> Result<String, String> {
        let (reply, answer) = sync_channel(1);
        let call = Call {
            command,
            reply,
            kind,
        };
        let calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        calls
            .send(call)
            .map_err(|_| "The request is over.".to_owned())?;
        drop(calls);
        let answer = answer.recv_timeout(LONGEST * 2);
        answer.unwrap_or_else(|_| Err("The request is over.".into()))
    }

    /// The contributor that offers `name`.
    fn offering(&self, name: &str) -> Result<&dyn TextFiles, String> {
        let offers = |files: &&Arc<dyn TextFiles>| {
            files
                .list()
                .is_ok_and(|names| names.iter().any(|n| n == name))
        };
        let found = self.files.iter().find(offers).map(AsRef::as_ref);
        found.ok_or_else(|| format!("{name} is not on offer; see `files`"))
    }
}

impl mcp::Tools for Bridge {
    fn console(&self, command: &str) -> Result<String, String> {
        self.ask(command.to_owned(), Kind::Command)
    }

    fn files(&self) -> Result<String, String> {
        let mut names = vec![files::CONSOLE_LOG.to_owned()];
        // A contributor with nothing to offer now does not hide the log.
        for files in &self.files {
            names.extend(files.list().unwrap_or_default());
        }
        Ok(names.join("\n"))
    }

    fn read_file(&self, name: &str) -> Result<String, String> {
        if name == files::CONSOLE_LOG {
            let log = std::fs::read_to_string(self.folder.join(name));
            return log.map_err(|e| e.to_string());
        }
        self.offering(name)?.read(name)
    }

    fn edit_file(&self, name: &str, old: &str, new: &str) -> Result<String, String> {
        // Asked first, so a request that is over or at its limit changes nothing.
        self.ask(format!("edit {name}"), Kind::Edit)?;
        self.offering(name)?.replace(name, old, new)?;
        Ok(format!(
            "{name} is written. Run `map_ext reload` to see it."
        ))
    }

    fn look(&self, drone: Option<(&str, &str)>) -> Result<Vec<Vec<u8>>, String> {
        if let Some((name, quality)) = drone {
            let line = format!("drone picture \"{name}\" \"{quality}\"");
            let printed = self.ask(line, Kind::Command)?;
            let png = std::fs::read(crate::drone::picture_file(&printed)?);
            return Ok(vec![png.map_err(|e| e.to_string())?]);
        }
        // Past the limit, or with the request over, the pictures of its start are left.
        let shot = self.ask("look".to_owned(), Kind::Look);
        let folder = shot.map(PathBuf::from);
        Ok(files::pictures(folder.as_deref().unwrap_or(&self.folder)))
    }
}

/// A command that ran, waiting for what it prints later.
struct Waiting {
    reply: SyncSender<Result<String, String>>,
    printed: String,
    mark: Vec<String>,
    later: usize,
    since: Instant,
    changed: Instant,
}

/// The agent's process and its door into the game; dropping it ends both.
struct Running {
    process: process::Process,
    calls: Mutex<Receiver<Call>>,
    _server: mcp::Server,
    waiting: Option<Waiting>,
    /// A `look` that waits for its pictures.
    looking: Option<SyncSender<Result<String, String>>>,
    shot_asked: bool,
    commands: u32,
}

struct Job {
    agent: Agent,
    limits: Limits,
    message: String,
    console_log: String,
    cheats: bool,
    started: Instant,
    running: Option<Running>,
}

#[derive(Default)]
struct State {
    job: Option<Job>,
    folder: Option<Result<PathBuf, String>>,
    /// The agent's commands run now, not the player's.
    serving: bool,
}

/// The one request that runs, shared by the console's side and the system.
#[derive(Resource, Clone, Default)]
pub(super) struct Control(Arc<Mutex<State>>);

impl Control {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes a request if none runs; its snapshot is asked for by the caller.
    pub fn begin(&self, ui: &mut Console, text: &str) -> bool {
        let mut state = self.state();
        if state.job.is_some() {
            say(ui, "#HL2RS_Prompt_Busy");
            return false;
        }
        let agent = prompt::agent(&ui.source);
        state.folder = None;
        state.job = Some(Job {
            agent,
            limits: prompt::limits(&ui.source),
            message: text.to_owned(),
            console_log: files::console_log(ui),
            cheats: ui.source.cheats,
            started: Instant::now(),
            running: None,
        });
        say(ui, "#HL2RS_Prompt_Sent");
        true
    }

    /// Whether a request runs.
    pub fn active(&self) -> bool {
        self.state().job.is_some()
    }

    /// Whether the command being carried out comes from the request's agent.
    pub fn serving(&self) -> bool {
        self.state().serving
    }

    /// Where the snapshot of the waiting request is.
    pub fn folder(&self, folder: Result<PathBuf, String>) {
        self.state().folder = Some(folder);
    }

    pub fn cancel(&self, sim: &mut Simulation, ui: &mut Console) {
        let job = self.state().job.take();
        match job {
            Some(job) => {
                drop(job);
                ui.source.clear_snapshot();
                announce(sim, ui, localized(ui, "#HL2RS_Prompt_Cancelled"));
            }
            None => say(ui, "#HL2RS_Prompt_Idle"),
        }
    }

    /// The game closes.
    pub fn stop(&self) {
        self.state().job = None;
    }
}

pub(super) fn install(app: &mut App, control: Control) {
    let active = |control: Res<Control>| control.active();
    app.insert_resource(control)
        .add_systems(Update, drive.run_if(active));
}

fn localized(ui: &Console, token: &str) -> String {
    ui.source.resources().localization.text(token)
}

fn say(ui: &mut Console, token: &str) {
    let line = localized(ui, token);
    ui.source.log(line);
}

/// A line that reaches the player with the console open or closed.
fn announce(sim: &mut Simulation, ui: &mut Console, line: String) {
    if !ui.source.console_shown() {
        sim.with_extensions(|extension, _| extension.remote_console_chat(&line));
    }
    ui.source.print(Level::ChatRemote, line);
}

pub(super) fn drive(
    control: Res<Control>,
    mut ui: ResMut<Console>,
    mut sim: ResMut<Simulation>,
    mut game: Option<ResMut<Gameplay>>,
    messages: Option<Res<Messages>>,
) {
    let mut state = control.state();
    let folder = state.folder.take();
    let Some(mut job) = state.job.take() else {
        return;
    };
    state.serving = true;
    drop(state);
    let host = (messages.as_deref(), &*sim);
    let folder = job
        .running
        .as_mut()
        .map_or(folder.clone(), |running| running.pictured(folder, host));
    let outcome = job.step(folder, &mut ui, &mut sim, game.as_deref_mut());
    control.state().serving = false;
    let Some(outcome) = outcome else {
        control.state().job = Some(job);
        return;
    };
    ui.source.clear_snapshot();
    let speaker = job.agent.speaker();
    let mut line = match outcome {
        Ok(answer) => format!("{speaker}: {}", one_line(&answer)),
        Err(error) => error,
    };
    if ui.source.cheats && !job.cheats {
        line = format!("{line} {}", localized(&ui, "#HL2RS_Prompt_Cheats"));
    }
    announce(&mut sim, &mut ui, line);
}

fn one_line(text: &str) -> String {
    text.trim().replace(char::is_control, " ")
}

impl Job {
    /// Moves the request on; `Some` once it is over, with the answer or what to print.
    fn step(
        &mut self,
        folder: Option<Result<PathBuf, String>>,
        ui: &mut Console,
        sim: &mut Simulation,
        game: Option<&mut Gameplay>,
    ) -> Option<Result<String, String>> {
        if self.started.elapsed() >= Duration::from_secs(self.limits.seconds) {
            return Some(Err(localized(ui, "#HL2RS_Prompt_TimedOut")));
        }
        let failed = |ui: &Console, error: String| {
            let title = localized(ui, "#HL2RS_Prompt_Failed");
            Some(Err(format!("{title}: {}", one_line(&error))))
        };
        if self.running.is_none() {
            let folder = match folder? {
                Ok(folder) => folder,
                Err(error) => return failed(ui, error),
            };
            match self.start(&folder, ui) {
                Ok(running) => self.running = Some(running),
                Err(error) => return failed(ui, error),
            }
            let thinking = localized(ui, "#HL2RS_AgentThinking");
            let line = format!("{}: {thinking}", self.agent.speaker());
            if !ui.source.console_shown() {
                sim.with_extensions(|extension, _| extension.remote_console_chat(&line));
            }
            ui.source.log_snapshot_with_level(Level::ChatRemote, line);
            return None;
        }
        let limit = self.limits.commands;
        let running = self.running.as_mut().expect("started above");
        running.serve(limit, ui, sim, game);
        let output = running.process.finished()?;
        match launch::answer(self.agent, &output.printed) {
            Ok(answer) => Some(Ok(answer)),
            Err(error) if output.errors.trim().is_empty() => failed(ui, error),
            Err(error) => failed(ui, format!("{error}: {}", output.errors)),
        }
    }

    fn start(&self, folder: &Path, ui: &Console) -> Result<Running, String> {
        let program = launch::program(
            self.agent,
            std::env::var_os("PATH"),
            std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")),
        )
        .ok_or_else(|| format!("{} is not installed", self.agent.name()))?;
        let token = crate::bevy::host::session::password().map_err(|e| e.to_string())?;
        let (calls, received) = channel();
        let bridge = Bridge {
            calls: Mutex::new(calls),
            folder: folder.to_owned(),
            files: ui.source.extensions.text_files.clone(),
        };
        let server =
            mcp::Server::start(token.clone(), Arc::new(bridge)).map_err(|e| e.to_string())?;
        std::fs::write(folder.join(files::CONSOLE_LOG), &self.console_log)
            .map_err(|e| e.to_string())?;
        let instruction = files::instruction(&ui.source);
        let message = files::message(&self.message, folder);
        let run = Run {
            url: &server.url,
            token: &token,
            instruction: &instruction,
            message: &message,
        };
        let launch = launch::launch(self.agent, &run, folder).ok_or("no agent chosen")?;
        let process =
            process::Process::start(&program, launch, folder).map_err(|e| e.to_string())?;
        Ok(Running {
            process,
            calls: Mutex::new(received),
            _server: server,
            waiting: None,
            looking: None,
            shot_asked: false,
            commands: 0,
        })
    }
}

impl Running {
    /// Asks for the pictures a `look` waits for and hands them over; a folder that no `look`
    /// waits for is returned.
    fn pictured(
        &mut self,
        folder: Option<Result<PathBuf, String>>,
        (messages, sim): (Option<&Messages>, &Simulation),
    ) -> Option<Result<PathBuf, String>> {
        let Some(reply) = &self.looking else {
            return folder;
        };
        match folder {
            Some(folder) => {
                let path = folder.map(|f| f.to_string_lossy().into_owned());
                let _ = reply.send(path);
                self.looking = None;
                self.shot_asked = false;
            }
            None if !self.shot_asked => {
                messages.into_iter().for_each(|m| m.picture_for_prompt(sim));
                self.shot_asked = true;
            }
            None => {}
        }
        None
    }

    /// Answers the command that waits, or runs the next one.
    fn serve(
        &mut self,
        limit: u32,
        ui: &mut Console,
        sim: &mut Simulation,
        game: Option<&mut Gameplay>,
    ) {
        if self.looking.is_some() {
            return;
        }
        if let Some(mut waiting) = self.waiting.take() {
            let later = files::since(ui, &waiting.mark);
            if later.len() != waiting.later {
                waiting.later = later.len();
                waiting.changed = Instant::now();
            }
            let quiet = !sim.loading && waiting.changed.elapsed() >= QUIET;
            if quiet || waiting.since.elapsed() >= LONGEST {
                let mut answer = waiting.printed;
                for line in later {
                    answer.push_str(&line);
                    answer.push('\n');
                }
                let _ = waiting
                    .reply
                    .send(Ok(files::shortened(answer, ANSWER_LIMIT)));
            } else {
                self.waiting = Some(waiting);
            }
            return;
        }
        let calls = self.calls.get_mut().unwrap_or_else(PoisonError::into_inner);
        let call = match calls.try_recv() {
            Ok(call) => call,
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => return,
        };
        if let Kind::Look = call.kind {
            if self.commands < limit {
                self.commands += 1;
                ui.source.log("prompt: look".to_owned());
                self.looking = Some(call.reply);
            } else {
                let _ = call.reply.send(Err("The command limit is reached.".into()));
            }
            return;
        }
        if let Kind::Edit = call.kind {
            let done = if self.commands < limit {
                self.commands += 1;
                ui.source
                    .log(format!("prompt: {}", one_line(&call.command)));
                Ok(String::new())
            } else {
                Err("The command limit is reached.".into())
            };
            let _ = call.reply.send(done);
            return;
        }
        let commands = match prompt::admit(&call.command, limit - self.commands, |name| {
            ui.source.has_alias(name)
        }) {
            Ok(commands) => commands,
            Err(error) => {
                ui.source.log(format!("prompt: {error}"));
                let _ = call.reply.send(Err(error));
                return;
            }
        };
        self.commands += commands.len() as u32;
        ui.source
            .log(format!("prompt: ] {}", one_line(&call.command)));
        let mark = files::mark(ui);
        let printed = hl2_bevy::rcon::run_captured(ui, sim, game, Ok(commands));
        self.waiting = Some(Waiting {
            reply: call.reply,
            printed,
            mark,
            later: 0,
            since: Instant::now(),
            changed: Instant::now(),
        });
    }
}
