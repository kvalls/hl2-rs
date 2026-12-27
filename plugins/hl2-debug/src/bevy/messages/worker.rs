//! The thread that writes messages, one after the other so that their numbers keep their order.
//! It starts with the first message and ends with the game.
use super::picture::Pictures;
use crate::bevy::host::session;
use crate::messages::snapshot::Snapshot;
use crate::messages::store::{self, Folder, ensure_private_directory};
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

pub(super) struct Job {
    pub snapshot: Snapshot,
    pub pictures: Pictures,
    /// For `prompt`: the folder comes back instead of a console line.
    pub prompt: bool,
}

pub(super) enum Finished {
    Line(String),
    Folder(Result<PathBuf, String>),
}

#[derive(Default)]
pub(super) struct Worker {
    /// The thread's two ends, once it runs.
    thread: Option<(Sender<Job>, Mutex<Receiver<Finished>>)>,
    /// Messages whose line has not been printed yet.
    pending: usize,
}

impl Worker {
    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    pub fn send(&mut self, job: Job) -> io::Result<()> {
        if self.thread.is_none() {
            let (jobs, work) = channel::<Job>();
            let (done, lines) = channel();
            std::thread::Builder::new()
                .name("hl2-agent-message".into())
                .spawn(move || {
                    use hl2_bevy::priority::{Priority, set_current_thread};
                    set_current_thread(Priority::Background);
                    while let Ok(job) = work.recv() {
                        if done.send(save(job)).is_err() {
                            break;
                        }
                    }
                })?;
            self.thread = Some((jobs, Mutex::new(lines)));
        }
        let (jobs, _) = self.thread.as_ref().expect("started above");
        (jobs.send(job)).map_err(|_| io::Error::other("the message thread stopped"))?;
        self.pending += 1;
        Ok(())
    }

    /// The line of a message that is written.
    pub fn finished(&mut self) -> Option<Finished> {
        let (_, lines) = self.thread.as_mut()?;
        match lines.get_mut().ok()?.try_recv() {
            Ok(line) => {
                self.pending -= 1;
                Some(line)
            }
            Err(TryRecvError::Empty) => None,
            // It broke off; the next message starts a new one.
            Err(TryRecvError::Disconnected) => {
                *self = Self::default();
                None
            }
        }
    }
}

/// Where messages go: beside the sessions and not in one, so that they outlive the game they
/// were sent in; without that folder, beside the settings file.
fn root() -> io::Result<PathBuf> {
    let sessions = std::env::temp_dir().join(session::PARENT);
    let messages = sessions.join("messages");
    let shared = ensure_private_directory(&sessions);
    if shared
        .and_then(|()| ensure_private_directory(&messages))
        .is_ok()
    {
        return Ok(messages);
    }
    let own = hl2_ui::config::Config::config_path().with_file_name("agent-messages");
    if let Some(parent) = own.parent() {
        std::fs::create_dir_all(parent)?;
    }
    ensure_private_directory(&own)?;
    Ok(own)
}

/// Writes a message and returns its line.
fn save(
    Job {
        mut snapshot,
        pictures,
        prompt,
    }: Job,
) -> Finished {
    let found = snapshot.survey();
    let label = found.aim.as_ref().map(|aim| aim.item.label());
    let saved = root().and_then(|root| {
        let folder = Folder::claim(&root)?;
        let mut files = Vec::new();
        let mut write = |name: &'static str, bytes: &[u8]| {
            files.push(name);
            folder.write(name, bytes)
        };
        for (name, value) in [(store::NPCS, &snapshot.npcs), (store::UI, &snapshot.ui)] {
            if !value.is_null() {
                write(name, &serde_json::to_vec_pretty(value)?)?;
            }
        }
        for (name, text) in [
            (store::GEOMETRY, &found.geometry),
            (store::ENTITIES, &found.entities),
        ] {
            if let Some(text) = text {
                write(name, text.as_bytes())?;
            }
        }
        // An agent's service takes pictures of a few megabytes at most.
        let widest = if prompt { 1600 } else { u32::MAX };
        for (name, png) in pictures.receive(widest) {
            write(name, &png)?;
        }
        // Last: it says that the others are there.
        let summary = snapshot.summary(folder.number, found.aim.as_ref(), &files);
        folder.write(store::SUMMARY, summary.as_bytes())?;
        if let Err(error) = store::clean_up(&root) {
            bevy::log::warn!("say_context: old messages were not removed: {error}");
        }
        Ok(folder)
    });
    let error = saved.as_ref().err().map(io::Error::to_string);
    if prompt {
        return Finished::Folder(match saved {
            Ok(folder) => Ok(folder.path),
            Err(_) => Err(error.unwrap_or_default()),
        });
    }
    Finished::Line(crate::messages::line(
        &snapshot.text,
        snapshot.map_name(),
        label.as_deref(),
        match &saved {
            Ok(folder) => Ok((folder.number, &folder.path)),
            Err(_) => Err(error.as_deref().unwrap_or_default()),
        },
    ))
}
