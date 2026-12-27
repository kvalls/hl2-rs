//! A drone's pictures: asked of the renderer for one frame, written on a thread, told in a line.
//! They go to a folder of this game that only its user can open and that ends with the game.
use crate::bevy::host::session;
use crate::bevy::messages::picture::rgb;
use crate::drone::{PREFIX, Pose, Quality, VERTICAL_FOV};
use crate::messages::store::ensure_private_directory;
use hl2_bevy::point_view::{Picture, PointView, PointViews, Quality as Drawn};
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Instant;

/// Pictures kept; older ones are removed.
const KEPT: usize = 50;
const LOW: [u32; 2] = [480, 270];
const FULL: [u32; 2] = [1280, 720];

/// A drone's picture of one quality.
type Key = (String, Quality);

struct Order {
    key: Key,
    print: u64,
    path: PathBuf,
    since: Instant,
}

struct Written {
    order: Order,
    /// Frames drawn for it and whether nothing was missing.
    result: Result<(u32, bool), String>,
}

pub struct Pictures {
    folder: Option<PathBuf>,
    files: VecDeque<PathBuf>,
    number: u32,
    /// The last whole picture of each drone and what it showed.
    last: BTreeMap<Key, (u64, PathBuf)>,
    asked: Vec<(PointView, Order)>,
    drawing: Vec<(Mutex<Receiver<Picture>>, Order)>,
    writing: usize,
    written: (Sender<Written>, Mutex<Receiver<Written>>),
}

impl Default for Pictures {
    fn default() -> Self {
        let (done, written) = channel();
        Self {
            folder: None,
            files: VecDeque::new(),
            number: 0,
            last: BTreeMap::new(),
            asked: Vec::new(),
            drawing: Vec::new(),
            writing: 0,
            written: (done, Mutex::new(written)),
        }
    }
}

impl Pictures {
    pub fn busy(&self) -> bool {
        !self.asked.is_empty() || !self.drawing.is_empty() || self.writing > 0
    }

    /// Asks for a picture, unless the last one still shows what is there. The answer says where
    /// the file is or will be.
    pub fn ask(
        &mut self,
        (name, quality): (&str, Quality),
        pose: Pose,
        print: u64,
        force: bool,
    ) -> Result<String, String> {
        let key = (name.to_owned(), quality);
        let same = (self.last.get(&key)).filter(|(last, path)| *last == print && path.is_file());
        if let Some((_, path)) = same.filter(|_| !force) {
            return Ok(line(&key, json!({"unchanged": true, "path": path})));
        }
        let folder = self
            .folder()
            .map_err(|e| format!("no folder for pictures: {e}"))?;
        self.number += 1;
        let path = folder.join(format!("{name}-{:04}-{}.png", self.number, quality.name()));
        let (size, drawn) = match quality {
            Quality::Low => (LOW, Drawn::Plain),
            Quality::Full => (FULL, Drawn::Full),
        };
        let view = PointView {
            origin: pose.origin,
            yaw: pose.yaw.to_radians(),
            pitch: -pose.pitch.to_radians(),
            fov: VERTICAL_FOV,
            size,
            quality: drawn,
        };
        let told = line(&key, json!({"drawing": true, "path": path}));
        let since = Instant::now();
        self.asked.push((
            view,
            Order {
                key,
                print,
                path,
                since,
            },
        ));
        Ok(told)
    }

    /// Moves the pictures on and returns the lines of those that are done.
    pub fn step(&mut self, views: &mut PointViews) -> Vec<String> {
        for (view, order) in self.asked.drain(..) {
            let (reply, picture) = channel();
            views.ask(view, reply);
            self.drawing.push((Mutex::new(picture), order));
        }
        for (mut picture, order) in std::mem::take(&mut self.drawing) {
            match picture.get_mut().map(|p| p.try_recv()) {
                Ok(Ok(picture)) => self.write(order, picture),
                Ok(Err(TryRecvError::Empty)) => self.drawing.push((picture, order)),
                _ => {
                    self.writing += 1;
                    let result = Err("it could not be drawn".to_owned());
                    let _ = self.written.0.send(Written { order, result });
                }
            }
        }
        let mut lines = Vec::new();
        while let Some(written) = self
            .written
            .1
            .get_mut()
            .ok()
            .and_then(|w| w.try_recv().ok())
        {
            self.writing -= 1;
            lines.push(self.finish(written));
        }
        lines
    }

    fn write(&mut self, order: Order, picture: Picture) {
        self.writing += 1;
        let done = self.written.0.clone();
        let spawned = hl2_bevy::priority::spawn_background("hl2-drone-picture", move || {
            let result = save(&order.path, &picture).map(|()| (picture.frames, picture.complete));
            let _ = done.send(Written { order, result });
        });
        if let Err(error) = spawned {
            self.writing -= 1;
            bevy::log::warn!("drone picture thread: {error}");
        }
    }

    fn finish(&mut self, Written { order, result }: Written) -> String {
        let (frames, complete) = match result {
            Ok(done) => done,
            Err(error) => return line(&order.key, json!({"error": error})),
        };
        self.files.push_back(order.path.clone());
        if self.files.len() > KEPT
            && let Some(old) = self.files.pop_front()
        {
            let _ = std::fs::remove_file(old);
        }
        let ms = order.since.elapsed().as_millis() as u64;
        let mut told = json!({"done": true, "path": order.path, "ms": ms, "frames": frames});
        if complete {
            self.last
                .insert(order.key.clone(), (order.print, order.path));
        } else {
            told["incomplete"] = json!("shaders were not ready; ask again");
        }
        line(&order.key, told)
    }

    /// The pictures of a drone that is gone are no answer for a new one of its name.
    pub fn forget(&mut self, name: &str) {
        self.last.retain(|(drone, _), _| drone != name);
    }

    pub fn forget_all(&mut self) {
        self.last.clear();
    }

    fn folder(&mut self) -> io::Result<PathBuf> {
        if let Some(folder) = &self.folder {
            return Ok(folder.clone());
        }
        let parent = std::env::temp_dir().join(session::PARENT);
        ensure_private_directory(&parent)?;
        let folder = parent.join(format!("drones-{}", std::process::id()));
        ensure_private_directory(&folder)?;
        Ok(self.folder.insert(folder).clone())
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        for file in &self.files {
            let _ = std::fs::remove_file(file);
        }
        if let Some(folder) = &self.folder {
            // Only when nothing else is in it.
            let _ = std::fs::remove_dir(folder);
        }
    }
}

fn line((name, quality): &Key, mut told: serde_json::Value) -> String {
    (told["name"], told["quality"]) = (json!(name), json!(quality));
    format!("{PREFIX} picture {told}")
}

/// Writes a picture; it is whole as soon as it has its name.
fn save(path: &Path, picture: &Picture) -> Result<(), String> {
    let [width, height] = picture.size;
    let rgb = rgb(&picture.data, picture.size).ok_or("unexpected size")?;
    let png = source_assets::png::encode_rgb(width, height, &rgb)?;
    let part = path.with_extension("part");
    let write = || {
        let mut file = std::fs::File::create(&part)?;
        file.write_all(&png)?;
        drop(file);
        std::fs::rename(&part, path)
    };
    write().map_err(|e: io::Error| e.to_string())
}
