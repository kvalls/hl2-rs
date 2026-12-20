//! The set in use and how it changes while the game runs: a folder of descriptor and map files
//! (or one map file of it) read again on the worker that next builds a map, or one descriptor or
//! map file pushed as JSON. It starts without map files, so maps stay as they are until one is
//! loaded. A set that fails to parse or check is reported and the previous one kept.

use crate::bake::Cache;
use crate::format::{Descriptor, MapExtension};
use crate::{Applied, DESCRIPTORS, ID, Library, MAPS, MapExtensions};
use hl2_map_edit::baked::Lit;
use modkit_core::{
    World,
    world_extension::{ModelShapes, WorldExtension},
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard};

/// The folder `map_ext load` reads when given none: the plugin's own, from a checkout's root.
pub const DEFAULT_FOLDER: &str = "plugins/hl2-map-extensions";
/// Largest file a folder load reads.
const MAX_FILE_BYTES: u64 = 1 << 20;

/// A map the extensions built, and the set it shows with its live edits.
#[derive(Clone)]
pub(crate) struct Shown {
    name: (String, String),
    pub(crate) library: Arc<Library>,
    light: BTreeMap<u32, Vec<Lit>>,
    bakes: Arc<Cache>,
}

/// Makes of a map what the running one shows, whatever the set in use is by now.
impl WorldExtension for Shown {
    fn id(&self) -> &str {
        ID
    }
    fn extend(&self, game: &str, map: &str, world: &mut World, models: &dyn ModelShapes) -> usize {
        self.library
            .apply((game, map), world, (&self.bakes, models))
            .edits
    }
}

pub struct State {
    pub(crate) library: Arc<Library>,
    /// The folder the set comes from, if any; `None` for the built-in set or pushed edits.
    pub(crate) folder: Option<PathBuf>,
    /// The map files of the folder in use, by name (`MapExtension::stem`); `None` for all of them.
    pub(crate) only: Option<BTreeSet<String>>,
    /// Read the folder again when a map is next built.
    pub(crate) reread: bool,
    /// Lines for the console since it last asked.
    report: Vec<String>,
    /// The map on screen; changes to the set show once it is made from the new one.
    pub(crate) shown: Option<Shown>,
    /// Maps built on a worker that are not on screen yet, the newest last.
    built: Vec<Shown>,
    /// The game and map last built, which `brush` commands edit.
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
            only: None,
            reread: false,
            report: Vec::new(),
            shown: None,
            built: Vec::new(),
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

    /// The set a map is built from. Runs on a worker: writes a pending `edits` file, then reads
    /// the folder if it is to be read again.
    pub(crate) fn current(&self) -> Arc<Library> {
        let (pending, folder, only) = {
            let mut state = self.state();
            let pending = state.pending.take();
            if !std::mem::take(&mut state.reread) {
                drop(state);
                self.write_pending(pending);
                return self.state().library.clone();
            }
            (pending, state.folder.clone(), state.only.clone())
        };
        self.write_pending(pending);
        let read = folder.as_deref().map(|f| read_folder(f, only.as_ref()));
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

    pub(crate) fn note_edits(
        &self,
        (game, map): (&str, &str),
        library: Arc<Library>,
        applied: Applied,
    ) {
        let Applied {
            edits,
            problems,
            light,
        } = applied;
        let mut state = self.state();
        let name = (game.to_owned(), map.to_owned());
        state.light = light.clone();
        state.last = Some(name.clone());
        state.built.retain(|built| built.name != name);
        state.built.push(Shown {
            name,
            library,
            light,
            bakes: self.bakes.clone(),
        });
        if edits > 0 {
            state
                .report
                .push(format!("map_ext: {edits} edits on {game}/{map}"));
        }
        state.report.extend(problems);
    }

    /// The map last built under this name is on screen now.
    pub fn on_screen(&self, map: &str) {
        let mut state = self.state();
        let built = std::mem::take(&mut state.built).into_iter().rev();
        let mut built = built.filter(|b| b.name.1.eq_ignore_ascii_case(map));
        state.shown = built.next();
        if let Some(shown) = state.shown.clone() {
            (state.last, state.light) = (Some(shown.name), shown.light);
        }
    }

    /// What the running map shows, to tell what a changed set changes on it.
    pub fn shown(&self) -> Option<Arc<dyn WorldExtension>> {
        let shown = self.state().shown.clone()?;
        Some(Arc::new(shown))
    }

    pub(crate) fn report(&self, line: String) {
        self.state().report.push(line);
    }

    /// Uses a map file alone, or every file of a folder (the last one, or [`DEFAULT_FOLDER`],
    /// when given none), for the maps built from now on. A path that is not there and a map file
    /// that does not parse are errors at once; the set is read and checked on the worker.
    pub fn load(&self, path: Option<&str>) -> Result<Loaded, String> {
        let file = path
            .map(Path::new)
            .filter(|p| crate::json::stem(p).is_some());
        let Some(file) = file else {
            let folder = path.map(PathBuf::from);
            let folder = folder.or_else(|| self.state().folder.clone());
            return Ok(Loaded {
                line: self.read_next(folder, None)?,
                map: None,
            });
        };
        let bad = |e: String| format!("map_ext load: {}: {e}", file.display());
        let folder = file.parent().filter(|maps| maps.ends_with("maps"));
        let (Some(folder), Some(name)) = (folder.and_then(Path::parent), crate::json::stem(file))
        else {
            return Err(bad("a map file is in a folder's maps/".into()));
        };
        let text = std::fs::read_to_string(file).map_err(|e| bad(e.to_string()))?;
        let parsed: MapExtension = crate::json::parse(&text).map_err(|e| bad(e.to_string()))?;
        let folder = match folder.as_os_str().is_empty() {
            true => Path::new("."),
            false => folder,
        };
        let only = BTreeSet::from([name]);
        Ok(Loaded {
            line: self.read_next(Some(folder.to_owned()), Some(only))?,
            map: Some(parsed.map),
        })
    }

    /// Drops every map file: maps load as they are installed again. Descriptors go back to the
    /// built-in ones and there is nothing left to `undo`.
    pub fn clear(&self) -> Result<String, String> {
        let library = Library::parse(DESCRIPTORS, &[])?;
        let mut state = self.state();
        (state.folder, state.only, state.reread) = (None, None, false);
        state.pushed.clear();
        state.history.clear();
        state.library = Arc::new(library);
        Ok("map_ext: no map files loaded".to_owned())
    }

    fn read_next(
        &self,
        folder: Option<PathBuf>,
        only: Option<BTreeSet<String>>,
    ) -> Result<String, String> {
        let mut state = self.state();
        let folder = folder.unwrap_or_else(|| PathBuf::from(DEFAULT_FOLDER));
        if !folder.join("maps").is_dir() || !folder.join("entities").is_dir() {
            return Err(format!(
                "map_ext: {} has no entities/ and maps/ folders; run the game from a checkout or use map_ext load <folder>",
                folder.display()
            ));
        }
        let what = match &only {
            Some(files) => files.iter().cloned().collect::<Vec<_>>().join(", ") + " of ",
            None => String::new(),
        };
        let line = format!("map_ext: reading {what}{}", folder.display());
        (state.folder, state.only) = (Some(folder), only);
        state.reread = true;
        Ok(line)
    }

    /// Reads the files in use again, or all of [`DEFAULT_FOLDER`] if there is no folder yet
    /// (the built-in set only changes with a rebuild).
    pub fn reload(&self) -> Result<String, String> {
        let (folder, only) = {
            let state = self.state();
            (state.folder.clone(), state.only.clone())
        };
        self.read_next(folder, only)
    }

    /// Loads the descriptors and map files built into the plugin.
    pub fn use_builtin(&self) -> Result<String, String> {
        let library = Library::parse(DESCRIPTORS, MAPS)?;
        let mut state = self.state();
        (state.folder, state.only, state.reread) = (None, None, false);
        state.pushed.clear();
        state.library = Arc::new(library);
        Ok("map_ext: built-in set".to_owned())
    }

    /// Adds or replaces one descriptor (it has a `kind`; same `id` replaces) or one map file (it
    /// has a `map`; same game, map and name replaces), then checks the whole set again. A folder in use
    /// stays the source of the other files but is not read again until `load` or `reload`.
    pub fn push(&self, json: &str) -> Result<String, String> {
        let value: serde_json::Value =
            crate::json::parse(json).map_err(|e| format!("map_ext push: {e}"))?;
        let mut state = self.state();
        let mut sources = state.library.sources.clone();
        let mut file = None;
        let what = if value.get("kind").is_some() {
            let id = value["id"]
                .as_str()
                .ok_or("map_ext push: descriptor without id")?;
            let same =
                |text: &String| crate::json::parse::<Descriptor>(text).is_ok_and(|d| d.id() == id);
            replace(&mut sources.descriptors, json, same);
            format!("descriptor {id}")
        } else if value.get("map").is_some() {
            let pushed: MapExtension =
                serde_json::from_value(value).map_err(|e| format!("map_ext push: {e}"))?;
            let same = |text: &String| {
                crate::json::parse::<MapExtension>(text).is_ok_and(|m| m.same_file(&pushed))
            };
            replace(&mut sources.maps, json, same);
            file = Some(pushed.stem());
            format!("map file {}", pushed.stem())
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
        if state.reread {
            return "map_ext: files are read at the next map load".to_owned();
        }
        if maps == 0 {
            return format!("map_ext: {descriptors} descriptors, no map files loaded");
        }
        let source = state
            .folder
            .as_ref()
            .map_or("built in or pushed".to_owned(), |f| f.display().to_string());
        let files = state.library.files().collect::<Vec<_>>().join(", ");
        format!("map_ext: {descriptors} descriptors, {maps} map files ({files}); source: {source}")
    }
}

/// What `load` took in.
#[derive(Debug)]
pub struct Loaded {
    pub line: String,
    /// The map a single file is for.
    pub map: Option<String>,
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

/// Every data file in `entities/` and `maps/` of `folder`, each checked to parse on its own (so
/// an error names its file), then the whole set; `only` these map files (one that is gone is
/// left out).
pub fn read_folder(folder: &Path, only: Option<&BTreeSet<String>>) -> Result<Library, String> {
    let descriptors = read_json(&folder.join("entities"), None)?;
    let maps = read_json(&folder.join("maps"), only)?;
    for (path, text) in &descriptors {
        crate::json::parse::<Descriptor>(text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    for (path, text) in &maps {
        crate::json::parse::<MapExtension>(text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let texts = |files: &[(PathBuf, String)]| files.iter().map(|(_, t)| t.clone()).collect();
    let (descriptors, maps): (Vec<String>, Vec<String>) = (texts(&descriptors), texts(&maps));
    Library::parse(&refs(&descriptors), &refs(&maps))
}

fn read_json(
    dir: &Path,
    only: Option<&BTreeSet<String>>,
) -> Result<Vec<(PathBuf, String)>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut files = BTreeMap::new();
    for path in entries.filter_map(|entry| entry.ok().map(|e| e.path())) {
        let wanted = |name: &String| only.is_none_or(|only| only.contains(name));
        let Some(name) = crate::json::stem(&path).filter(wanted) else {
            continue;
        };
        if let Some(other) = files.insert(name, path.clone()) {
            let (a, b) = (path.display(), other.display());
            return Err(format!("{a} and {b} are the same file twice; keep one"));
        }
    }
    files
        .into_values()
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
