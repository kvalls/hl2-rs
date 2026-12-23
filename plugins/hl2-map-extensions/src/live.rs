//! The set in use and how it changes while the game runs: a folder of descriptor and map files
//! (or one map file of it) read again on the worker that next builds a map, or one descriptor or
//! map file pushed as JSON. Automatic loading is off by default.
//! A set that fails to parse or check is reported and the previous one kept.

use crate::bake::Cache;
use crate::format::MapExtension;
use crate::styles::{self, DEFAULT};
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
pub(crate) const MAX_FILE_BYTES: u64 = 1 << 20;

/// A map the extensions built, and the set it shows with its live edits.
#[derive(Clone)]
pub(crate) struct Shown {
    name: (String, String),
    pub(crate) library: Arc<Library>,
    light: BTreeMap<u32, Vec<Lit>>,
    bakes: Arc<Cache>,
    /// The brushes that the style in use added or changed.
    #[cfg(feature = "bevy")]
    styled: Arc<BTreeSet<usize>>,
}

/// Says what is wrong with a material, if anything is.
pub(crate) type Check = dyn Fn(&str) -> Result<(), String> + Send + Sync;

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
    /// The style to show from then on; `None` for the one in use.
    style: Option<String>,
    /// Tells a material that styles cannot show from one they can, once content is mounted: of
    /// the game last built.
    pub(crate) materials: Option<Arc<Check>>,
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
    /// How many of its pairs of doors let through only what is too little to see.
    faint: usize,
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
            style: None,
            materials: None,
            report: Vec::new(),
            shown: None,
            built: Vec::new(),
            last: None,
            light: BTreeMap::new(),
            faint: 0,
            pending: None,
            pushed: BTreeSet::new(),
            history: Vec::new(),
        }
    }
}

impl State {
    /// Refuses files for the game last built that name materials it does not have.
    pub(crate) fn check(&self, files: &[MapExtension]) -> Result<(), String> {
        match (&self.last, &self.materials) {
            (Some((game, map)), Some(check)) => styles::check_shown(files, (game, map), &**check),
            _ => Ok(()),
        }
    }
}

impl MapExtensions {
    /// Keep an explicit selection, including a startup path waiting for the worker.
    #[cfg(any(test, feature = "bevy"))]
    pub(crate) fn enable_defaults(&self) -> Result<bool, String> {
        let mut state = self.state();
        if state.folder.is_some() || !state.library.maps.is_empty() || !state.pushed.is_empty() {
            return Ok(false);
        }
        let folder = PathBuf::from(DEFAULT_FOLDER);
        if folder.join("maps").is_dir() && folder.join("entities").is_dir() {
            state.folder = Some(folder);
            state.reread = true;
        } else {
            drop(state);
            self.use_builtin()?;
        }
        Ok(true)
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The set a map is built from. Runs on a worker: writes a pending `edits` file, then reads
    /// the folder if it is to be read again.
    pub(crate) fn current(&self) -> Arc<Library> {
        let (pending, folder, only, style) = {
            let mut state = self.state();
            let pending = state.pending.take();
            let style = state.style.take();
            if !std::mem::take(&mut state.reread) {
                drop(state);
                self.write_pending(pending);
                return self.state().library.clone();
            }
            let style = style.unwrap_or_else(|| state.library.style.clone());
            (pending, state.folder.clone(), state.only.clone(), style)
        };
        self.write_pending(pending);
        let read = folder.as_deref().map(|folder| {
            let library = read_folder(folder, only.as_ref(), &style)?;
            self.state().check(&library.maps)?;
            Ok::<_, String>(library)
        });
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
            faint,
            #[cfg(feature = "bevy")]
            styled,
            ..
        } = applied;
        let mut state = self.state();
        let name = (game.to_owned(), map.to_owned());
        state.light = light.clone();
        state.faint = faint;
        state.last = Some(name.clone());
        state.built.retain(|built| built.name != name);
        state.built.push(Shown {
            name,
            library,
            light,
            bakes: self.bakes.clone(),
            #[cfg(feature = "bevy")]
            styled: Arc::new(styled),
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

    /// Has styles checked for materials that are not there or cannot be shown by name.
    #[cfg(feature = "bevy")]
    pub(crate) fn check_materials_with(&self, check: Arc<Check>) {
        self.state().materials = Some(check);
    }

    /// What the style in use shows in place of materials on the running map.
    #[cfg(feature = "bevy")]
    pub(crate) fn shown_materials(&self) -> crate::styles::Materials {
        let shown = self.state().shown.clone();
        let of = |s: Shown| s.library.materials(&s.name.0, &s.name.1);
        shown.map(of).unwrap_or_default()
    }

    /// The lines of `map_ext style` for the running map.
    #[cfg(feature = "bevy")]
    pub(crate) fn outdoors_report(&self, world: &World) -> Vec<String> {
        let shown = self.state().shown.clone();
        let own = shown.map(|s| s.library.outdoors(&s.name.0, &s.name.1));
        crate::outdoors::report(world, own.and_then(|own| own.position()))
    }

    /// Whether the style in use added or changed brush `index` of the running map.
    #[cfg(feature = "bevy")]
    pub(crate) fn is_of_style(&self, index: usize) -> bool {
        let state = self.state();
        let shown = state.shown.as_ref();
        shown.is_some_and(|shown| shown.styled.contains(&index))
    }

    /// Says what is wrong with the materials the files name for the running map's game, whose content is there now.
    #[cfg(feature = "bevy")]
    pub(crate) fn check_styles(&self) {
        let mut state = self.state();
        if let Err(error) = state.check(&state.library.maps) {
            state.report.push(format!("map_ext: {error}"));
        }
    }

    pub(crate) fn report(&self, line: String) {
        self.state().report.push(line);
    }

    /// Uses a map file alone, or every file of a folder (the last one, or [`DEFAULT_FOLDER`],
    /// when given none), for the maps built from now on. A path that is not there and a map file
    /// that does not parse are errors at once; the set is read and checked on the worker. The maps
    /// show `style`, or the one named `default`.
    pub fn load(&self, path: Option<&str>, style: Option<&str>) -> Result<Loaded, String> {
        let file = path
            .map(Path::new)
            .filter(|p| crate::json::stem(p).is_some());
        let Some(file) = file else {
            let folder = path.map(PathBuf::from);
            let folder = folder.or_else(|| self.state().folder.clone());
            return Ok(Loaded {
                line: self.read_next(folder, None, style)?,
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
            line: self.read_next(Some(folder.to_owned()), Some(only), style)?,
            map: Some(parsed.map),
        })
    }

    /// Drops every map file: maps load as they are installed again. Descriptors go back to the
    /// built-in ones and there is nothing left to `undo`.
    pub fn clear(&self) -> Result<String, String> {
        let library = Library::parse(DESCRIPTORS, &[])?;
        let mut state = self.state();
        (state.folder, state.only, state.reread) = (None, None, false);
        state.style = None;
        state.pushed.clear();
        state.history.clear();
        state.library = Arc::new(library);
        Ok("map_ext: no map files loaded".to_owned())
    }

    fn read_next(
        &self,
        folder: Option<PathBuf>,
        only: Option<BTreeSet<String>>,
        style: Option<&str>,
    ) -> Result<String, String> {
        let mut state = self.state();
        let folder = folder.unwrap_or_else(|| PathBuf::from(DEFAULT_FOLDER));
        if !folder.join("maps").is_dir() || !folder.join("entities").is_dir() {
            return Err(format!(
                "map_ext: {} has no entities/ and maps/ folders; run the game from a checkout or use map_ext load <folder>",
                folder.display()
            ));
        }
        // A style that is not there is known at once: the running map takes no part in it, not even
        // to have broken things mended.
        let look = style.unwrap_or(DEFAULT);
        let known = read_maps(&folder, only.as_ref()).and_then(|(_, files)| {
            styles::check_used(&files, look)?;
            state.check(&files)
        });
        known.map_err(|e| format!("map_ext: {e}; keeping the previous set"))?;
        let what = match &only {
            Some(files) => files.iter().cloned().collect::<Vec<_>>().join(", ") + " of ",
            None => String::new(),
        };
        let named = style.map(|style| format!(", style {style}"));
        let named = named.unwrap_or_default();
        let line = format!("map_ext: reading {what}{}{named}", folder.display());
        state.style = Some(look.to_owned());
        (state.folder, state.only) = (Some(folder), only);
        state.reread = true;
        Ok(line)
    }

    /// Reads the files in use again, or all of [`DEFAULT_FOLDER`] if there is no folder yet
    /// (the built-in set only changes with a rebuild), and shows `style` as `load` does.
    pub fn reload(&self, style: Option<&str>) -> Result<String, String> {
        let (folder, only) = {
            let state = self.state();
            (state.folder.clone(), state.only.clone())
        };
        self.read_next(folder, only, style)
    }

    /// Loads the descriptors and map files built into the plugin.
    pub fn use_builtin(&self) -> Result<String, String> {
        let library = Library::parse(DESCRIPTORS, MAPS)?;
        let mut state = self.state();
        (state.folder, state.only, state.reread) = (None, None, false);
        state.style = None;
        state.pushed.clear();
        state.library = Arc::new(library);
        Ok("map_ext: built-in set".to_owned())
    }

    /// Adds or replaces one descriptor (`kind` or `use`; same `id` replaces) or one map file (it
    /// has a `map`; same game, map and name replaces), then checks the whole set again. A folder in use
    /// stays the source of the other files but is not read again until `load` or `reload`.
    pub fn push(&self, json: &str) -> Result<String, String> {
        let value: serde_json::Value =
            crate::json::parse(json).map_err(|e| format!("map_ext push: {e}"))?;
        let mut state = self.state();
        let mut sources = state.library.sources.clone();
        let mut file = None;
        let what = if value.get("kind").is_some() || value.get("use").is_some() {
            let id = value["id"]
                .as_str()
                .ok_or("map_ext push: descriptor without id")?;
            crate::variants::replace(&mut sources.descriptors, id, &value)?;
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
            .and_then(|library| library.using(&state.library.style))
            .and_then(|library| state.check(&library.maps).map(|()| library))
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
        let style = state.library.style_status(state.last.as_ref());
        let style = style.map(|line| format!("\n{line}")).unwrap_or_default();
        if maps == 0 {
            return format!("map_ext: {descriptors} descriptors, no map files loaded{style}");
        }
        let faint = match state.faint {
            0 => String::new(),
            n => format!("\n{n} pairs of doors in a row let too little light through to see"),
        };
        let source = state
            .folder
            .as_ref()
            .map_or("built in or pushed".to_owned(), |f| f.display().to_string());
        let files = state.library.files().collect::<Vec<_>>().join(", ");
        format!(
            "map_ext: {descriptors} descriptors, {maps} map files ({files}); source: {source}{style}{faint}"
        )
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

/// Every data file in `entities/` and `maps/` of `folder`, each checked to parse on its own (so an error names its file), then the whole set; `only` these map
/// files (one that is gone is left out). It shows `style`.
pub fn read_folder(
    folder: &Path,
    only: Option<&BTreeSet<String>>,
    style: &str,
) -> Result<Library, String> {
    let descriptors = read_json(&folder.join("entities"), None)?;
    let (maps, _) = read_maps(folder, only)?;
    for (path, text) in &descriptors {
        crate::variants::bundle(text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let descriptors: Vec<String> = descriptors.into_iter().map(|(_, text)| text).collect();
    Library::parse(&refs(&descriptors), &refs(&maps))?.using(style)
}

/// The texts of the map files of `folder` (`only` these), and the files themselves as far as they
/// say which styles there are.
fn read_maps(
    folder: &Path,
    only: Option<&BTreeSet<String>>,
) -> Result<(Vec<String>, Vec<MapExtension>), String> {
    let files = read_json(&folder.join("maps"), only)?.into_iter();
    let files = files.map(|(path, text)| {
        let file = crate::json::parse::<MapExtension>(&text).map_err(|e| e.to_string());
        let file = file.and_then(|mut file| file.read_styles().map(|()| file));
        Ok((text, file.map_err(|e| format!("{}: {e}", path.display()))?))
    });
    Ok(files
        .collect::<Result<Vec<_>, String>>()?
        .into_iter()
        .unzip())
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
