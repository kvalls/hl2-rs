//! The set in use and how it changes while the game runs: a folder of descriptor and map files
//! read again on the loading worker at the next map load, or one descriptor or map file pushed
//! as JSON. A set that fails to parse or check is reported and the previous one kept.

use crate::format::{Descriptor, MapExtension};
use crate::{Applied, DESCRIPTORS, Library, MAPS, MapExtensions};
use hl2_map_edit::baked::Lit;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard};

/// The folder `map_ext load` reads when given none: the plugin's own, from a checkout's root.
pub const DEFAULT_FOLDER: &str = "plugins/hl2-map-extensions";
/// Largest file a folder load reads.
const MAX_FILE_BYTES: u64 = 1 << 20;

pub struct State {
    pub(crate) library: Arc<Library>,
    /// The folder the set comes from, if any; `None` for the built-in set or pushed edits.
    pub(crate) folder: Option<PathBuf>,
    /// Read the folder again at the next map load.
    pub(crate) reread: bool,
    /// Lines for the console since it last asked.
    report: Vec<String>,
    /// The game and map the last load extended, which `brush` commands edit.
    pub(crate) last: Option<(String, String)>,
    /// The baked light of that map's lifted brushes, by placed brush id.
    pub(crate) light: BTreeMap<u32, Vec<Lit>>,
    /// An `edits` file to write (or, `None`, delete) on the loading worker before the folder
    /// is read; `brush` commands and `undo` set it.
    pub(crate) pending: Option<(PathBuf, Option<String>)>,
    /// The map files pushed as JSON, by name: the set has them, not the folder.
    pub(crate) pushed: BTreeSet<String>,
    /// Changes made to `edits` files, newest last, for `undo`.
    pub(crate) history: Vec<crate::edits::Step>,
}

impl State {
    pub fn new(library: Library) -> Self {
        Self {
            library: Arc::new(library),
            folder: None,
            reread: false,
            report: Vec::new(),
            last: None,
            light: BTreeMap::new(),
            pending: None,
            pushed: BTreeSet::new(),
            history: Vec::new(),
        }
    }
}

impl MapExtensions {
    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The set the next map load uses. Runs on the loading worker: writes a pending `edits`
    /// file, then reads the folder if a reload asked for it.
    pub(crate) fn current(&self) -> Arc<Library> {
        let (pending, folder) = {
            let mut state = self.state();
            let pending = state.pending.take();
            if !std::mem::take(&mut state.reread) {
                drop(state);
                self.write_pending(pending);
                return self.state().library.clone();
            }
            (pending, state.folder.clone())
        };
        self.write_pending(pending);
        let read = folder.as_deref().map(read_folder);
        let mut state = self.state();
        match (folder, read) {
            (Some(folder), Some(Ok(library))) => {
                let (descriptors, maps) = library.counts();
                state.report.push(format!(
                    "map_ext: {descriptors} descriptors and {maps} map files from {}",
                    folder.display()
                ));
                state.library = Arc::new(library);
                state.pushed.clear();
            }
            (_, Some(Err(error))) => state
                .report
                .push(format!("map_ext: {error}; keeping the previous set")),
            _ => {}
        }
        state.library.clone()
    }

    pub(crate) fn note_edits(&self, (game, map): (&str, &str), applied: Applied) {
        let Applied {
            edits,
            problems,
            light,
        } = applied;
        let mut state = self.state();
        state.light = light;
        state.last = Some((game.to_owned(), map.to_owned()));
        if edits > 0 {
            state
                .report
                .push(format!("map_ext: {edits} edits on {game}/{map}"));
        }
        state.report.extend(problems);
    }

    pub(crate) fn report(&self, line: String) {
        self.state().report.push(line);
    }

    /// Uses `folder` (or the last one, or [`DEFAULT_FOLDER`]) from the next map load on.
    /// A folder that is not there is an error at once (no map reload for nothing): one
    /// directory check per command; the files are read on the loading worker.
    pub fn load_folder(&self, folder: Option<&str>) -> Result<String, String> {
        let mut state = self.state();
        let folder = folder
            .map(PathBuf::from)
            .or_else(|| state.folder.clone())
            .unwrap_or_else(|| PathBuf::from(DEFAULT_FOLDER));
        if !folder.join("maps").is_dir() || !folder.join("entities").is_dir() {
            return Err(format!(
                "map_ext: {} has no entities/ and maps/ folders; run the game from a checkout or use map_ext load <folder>",
                folder.display()
            ));
        }
        let line = format!("map_ext: reading {} at the next map load", folder.display());
        state.folder = Some(folder);
        state.reread = true;
        Ok(line)
    }

    /// Reads the folder in use again at the next map load, or [`DEFAULT_FOLDER`] if there is
    /// none yet (the built-in set only changes with a rebuild).
    pub fn reload(&self) -> Result<String, String> {
        self.load_folder(None)
    }

    /// Back to the descriptors and map files built into the plugin.
    pub fn use_builtin(&self) -> Result<String, String> {
        let library = Library::parse(DESCRIPTORS, MAPS)?;
        let mut state = self.state();
        (state.folder, state.reread) = (None, false);
        state.pushed.clear();
        state.library = Arc::new(library);
        Ok("map_ext: built-in set".to_owned())
    }

    /// Adds or replaces one descriptor (it has a `kind`; same `id` replaces) or one map file (it
    /// has a `map`; same game, map and name replaces), then checks the whole set again. A folder in use
    /// stays the source of the other files but is not read again until `load` or `reload`.
    pub fn push(&self, json: &str) -> Result<String, String> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| format!("map_ext push: {e}"))?;
        let mut state = self.state();
        let mut sources = state.library.sources.clone();
        let mut file = None;
        let what = if value.get("kind").is_some() {
            let id = value["id"]
                .as_str()
                .ok_or("map_ext push: descriptor without id")?;
            let same = |text: &String| {
                serde_json::from_str::<Descriptor>(text).is_ok_and(|d| d.id() == id)
            };
            replace(&mut sources.descriptors, json, same);
            format!("descriptor {id}")
        } else if value.get("map").is_some() {
            let pushed: MapExtension =
                serde_json::from_value(value).map_err(|e| format!("map_ext push: {e}"))?;
            let same = |text: &String| {
                serde_json::from_str::<MapExtension>(text).is_ok_and(|m| m.same_file(&pushed))
            };
            replace(&mut sources.maps, json, same);
            file = Some(pushed.file_name());
            format!("map file {}", pushed.file_name())
        } else {
            return Err(
                "map_ext push: neither a descriptor (`kind`) nor a map file (`map`)".into(),
            );
        };
        let library = Library::parse(&refs(&sources.descriptors), &refs(&sources.maps))
            .map_err(|e| format!("map_ext push: {e}; keeping the previous set"))?;
        state.library = Arc::new(library);
        state.reread = false;
        state.pushed.extend(file);
        Ok(format!("map_ext: pushed {what}"))
    }

    /// The console lines gathered since the last call.
    pub fn take_report(&self) -> Vec<String> {
        std::mem::take(&mut self.state().report)
    }

    pub fn status(&self) -> String {
        let state = self.state();
        let (descriptors, maps) = state.library.counts();
        let source = state
            .folder
            .as_ref()
            .map_or("built in or pushed".to_owned(), |f| f.display().to_string());
        format!("map_ext: {descriptors} descriptors, {maps} map files; source: {source}")
    }
}

fn replace(texts: &mut Vec<String>, json: &str, same: impl Fn(&String) -> bool) {
    match texts.iter().position(same) {
        Some(i) => texts[i] = json.to_owned(),
        None => texts.push(json.to_owned()),
    }
}

fn refs(texts: &[String]) -> Vec<&str> {
    texts.iter().map(String::as_str).collect()
}

/// Every `entities/*.json` and `maps/*.json` of `folder`, each checked to parse on its own (so
/// an error names its file), then the whole set.
pub fn read_folder(folder: &Path) -> Result<Library, String> {
    let descriptors = read_json(&folder.join("entities"))?;
    let maps = read_json(&folder.join("maps"))?;
    for (path, text) in &descriptors {
        serde_json::from_str::<Descriptor>(text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    for (path, text) in &maps {
        serde_json::from_str::<MapExtension>(text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let texts = |files: &[(PathBuf, String)]| files.iter().map(|(_, t)| t.clone()).collect();
    let (descriptors, maps): (Vec<String>, Vec<String>) = (texts(&descriptors), texts(&maps));
    Library::parse(&refs(&descriptors), &refs(&maps))
}

fn read_json(dir: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            if size > MAX_FILE_BYTES {
                return Err(format!(
                    "{}: {size} bytes; files are at most {MAX_FILE_BYTES}",
                    path.display()
                ));
            }
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((path, text))
        })
        .collect()
}
