//! Brush edits made from the console: each `brush` command that changes the map's own brushes
//! appends one edit to the map's `edits` file (`maps/<map>_edits` in the folder in use,
//! the plugin's own by default), each one on a placed brush changes that brush's record there,
//! and `undo` puts the file back as it was. An edit the map is
//! built again for is written on the worker just before the folder is read again, so one swap
//! saves and shows it; one the live map already took is written at once. No other file is ever written, and comments in this one go with the next edit.

use crate::format::{EDITS, MapExtension};
use crate::live::{DEFAULT_FOLDER, State};
use crate::placing::Brushes;
use crate::{Library, MapExtensions};
use hl2_map_edit::baked::Lit;
use hl2_map_edit::edit::Edit;
use hl2_map_edit::entity::Placed;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Most `undo` steps kept.
const HISTORY: usize = 64;

/// One change to an `edits` file: its text before and after (`None`: no file).
pub(crate) struct Step {
    path: PathBuf,
    old: Option<String>,
    new: Option<String>,
}

/// What `undo` did to the file, and what is left to do for the map to show it.
pub struct Undone {
    pub line: String,
    /// The placed brushes the step changed, by id, as they are now (`None`: gone); `None` when
    /// the step changed the map's own brushes, for which the map is built again.
    pub placed: Option<Vec<(u32, Option<Placed>)>>,
}

impl MapExtensions {
    /// Appends `edit` to the `edits` file of `map`, the gameplay map the last load extended.
    pub fn brush_edit(&self, map: &str, edit: &Edit) -> Result<String, String> {
        self.record(map, edit, false)
    }

    /// `brush_edit` for an edit of the 3D skybox, given as seen from the map.
    pub fn brush_edit_sky(&self, map: &str, edit: &Edit) -> Result<String, String> {
        hl2_map_edit::edit::check(edit).map_err(|e| format!("brush: {e}"))?;
        let add = |doc: &mut Doc| doc.brushes.sky.push(edit.clone());
        let (name, ()) = self.change(map, false, add)?;
        let edit = serde_json::to_string(edit).unwrap_or_default();
        Ok(format!("brush: {name} edit of the 3D skybox {edit}"))
    }

    /// `brush_edit` for an edit already made to the live map: the file is written now, as no
    /// reload follows.
    pub fn brush_edit_live(&self, map: &str, edit: &Edit) -> Result<String, String> {
        self.record(map, edit, true)
    }

    fn record(&self, map: &str, edit: &Edit, now: bool) -> Result<String, String> {
        hl2_map_edit::edit::check(edit).map_err(|e| format!("brush: {e}"))?;
        let (name, ()) = self.change(map, now, |doc| doc.brushes.push(edit.clone()))?;
        let edit = serde_json::to_string(edit).unwrap_or_default();
        Ok(format!("brush: {name} edit {edit}"))
    }

    /// Writes a placed brush's record: the one with its id, or a new one for id 0. Returns the
    /// id and the file's name.
    pub fn store_placed(&self, map: &str, placed: &Placed) -> Result<(u32, String), String> {
        placed.check().map_err(|e| format!("brush: {e}"))?;
        let (name, id) = self.change(map, true, |doc| doc.put(placed.clone()))?;
        Ok((id, name))
    }

    /// Stores a lifted brush for the next build of the map: the map brush's removal and its
    /// record, one change to `undo`.
    /// Returns the record's id and the file's name.
    pub fn store_lifted(&self, map: &str, placed: &Placed) -> Result<(u32, String), String> {
        let brush = placed.lifted.ok_or("brush_lift: no map brush")?;
        let (name, id) = self.change(map, false, |doc| {
            doc.brushes.push(Edit::Remove { brush });
            doc.put(placed.clone())
        })?;
        Ok((id, name))
    }

    /// Takes a placed brush's record out of the file; returns the file's name.
    pub fn drop_placed(&self, map: &str, id: u32) -> Result<String, String> {
        let (name, ()) = self.change(map, true, |doc| doc.placed.retain(|p| p.id != id))?;
        Ok(name)
    }

    /// The baked light of the brushes the last load lifted, by placed brush id.
    pub fn lifted_light(&self) -> BTreeMap<u32, Vec<Lit>> {
        self.state().light.clone()
    }

    /// The placed brushes the last load of `map` read, for the game to spawn.
    pub fn placed(&self, map: &str) -> Vec<Placed> {
        let state = self.state();
        match &state.last {
            Some((game, last)) if last.eq_ignore_ascii_case(map) => state.library.placed(game, map),
            _ => Vec::new(),
        }
    }

    /// Changes the `edits` file of `map`, at once (`now`) or on the next load; returns the
    /// file's name and what `change` gave.
    fn change<T>(
        &self,
        map: &str,
        now: bool,
        change: impl FnOnce(&mut Doc) -> T,
    ) -> Result<(String, T), String> {
        let mut state = self.state();
        let (folder, file) = state.edits_file(map)?;
        if !folder.join("maps").is_dir() {
            return Err(format!(
                "brush: {} has no maps/ folder; use map_ext load <folder>",
                folder.display()
            ));
        }
        let path = crate::json::file(&folder.join("maps"), &file.stem());
        let old = state.text(&path, &file)?;
        if old.is_some() && !state.has(&path, &file) {
            return Err(format!(
                "brush: {} has edits that are not loaded; map_ext load {0} first",
                path.display()
            ));
        }
        let mut doc = Doc::parse(old.as_deref(), &file)?;
        let given = change(&mut doc);
        let new = doc.text()?;
        crate::json::parse::<MapExtension>(&new)
            .map_err(|e| format!("{}: {e}", file.stem()))
            .and_then(|changed| changed.check_edits())
            .map_err(|e| format!("brush: {e}; the file is left as it is"))?;
        let new = Some(new);
        match now {
            true => state.write(&path, &file, &new)?,
            false => state.pending = Some((path.clone(), new.clone())),
        }
        state.history.push(Step { path, old, new });
        if state.history.len() > HISTORY {
            state.history.remove(0);
        }
        // The set has a live change already; a first one also turns from the built-in files in
        // use to the folder's.
        state.reread |= !now || state.folder.is_none();
        if state.folder.is_none() {
            let built_in = state.library.files();
            let files = built_in.filter(|name| !state.pushed.contains(name));
            state.only = Some(files.collect());
        }
        if let Some(only) = &mut state.only {
            only.insert(file.stem());
        }
        state.folder = Some(folder);
        Ok((file.stem(), given))
    }

    /// Puts the last changed `edits` file back as it was before its last change. A change to
    /// placed brushes of `map`, the map on screen, is written at once and given back to be
    /// made live; any other is written by the reload the caller starts.
    pub fn undo(&self, map: Option<&str>) -> Result<Undone, String> {
        let mut state = self.state();
        let step = state.history.pop().ok_or("brush_undo: nothing to undo")?;
        let line = format!("brush_undo: {}", step.path.display());
        let file = map.and_then(|map| state.edits_file(map).ok());
        let file = file
            .map(|(folder, file)| (crate::json::file(&folder.join("maps"), &file.stem()), file));
        let shown = file.filter(|(path, _)| *path == step.path);
        let now = match &shown {
            Some((path, file)) => state.text(path, file)?,
            None => state.written(&step.path)?,
        };
        if now != step.new {
            state.history.clear();
            return Err(format!(
                "brush_undo: {} was changed since by hand; nothing undone, earlier steps dropped",
                step.path.display()
            ));
        }
        let placed = match &shown {
            Some((_, file)) => {
                let [new, old] = [&step.new, &step.old].map(|t| Doc::parse(t.as_deref(), file));
                old?.placed_since(&new?)
            }
            None => None,
        };
        match &shown {
            Some((path, file)) if placed.is_some() => state.write(path, file, &step.old)?,
            _ => {
                state.pending = Some((step.path, step.old));
                state.reread = state.folder.is_some();
            }
        }
        Ok(Undone { line, placed })
    }

    /// Writes (or deletes) a pending `edits` file. Runs on the loading worker.
    pub(crate) fn write_pending(&self, pending: Option<(PathBuf, Option<String>)>) {
        let Some((path, text)) = pending else {
            return;
        };
        let line = match write(&path, text.as_deref()) {
            Ok(()) if text.is_none() => format!("map_ext: removed {}", path.display()),
            Ok(()) => format!("map_ext: wrote {}", path.display()),
            Err(e) => format!("map_ext: {e}"),
        };
        self.report(line);
    }
}

impl State {
    /// The folder and (empty) `edits` file of `map`, which the last load must have extended.
    fn edits_file(&self, map: &str) -> Result<(PathBuf, MapExtension), String> {
        let last = self.last.as_ref();
        let last = last.filter(|(_, last)| last.eq_ignore_ascii_case(map));
        let (game, _) =
            last.ok_or_else(|| format!("brush: {map} was not loaded with extensions"))?;
        let folder = self.folder.clone();
        let folder = folder.unwrap_or_else(|| PathBuf::from(DEFAULT_FOLDER));
        Ok((folder, MapExtension::edits_for(game, map)))
    }

    /// The text of an `edits` file as the next change finds it: its pushed one, or `written`.
    fn text(&self, path: &Path, file: &MapExtension) -> Result<Option<String>, String> {
        let waiting = self.pending.as_ref().is_some_and(|(p, _)| p == path);
        if self.pushed.contains(&file.stem()) && self.folder.is_some() && !waiting {
            return Ok(self.library.source_of(file));
        }
        self.written(path)
    }

    /// Whether the set has the file, or will have what waits to be written to it.
    fn has(&self, path: &Path, file: &MapExtension) -> bool {
        self.library.source_of(file).is_some()
            || self.pending.as_ref().is_some_and(|(p, _)| p == path)
    }

    /// The text waiting to be written to `path`, or the one there.
    fn written(&self, path: &Path) -> Result<Option<String>, String> {
        match &self.pending {
            Some((pending, text)) if pending == path => Ok(text.clone()),
            _ => read_small(path),
        }
    }

    /// Writes a file's new text now, and to the set as well: a push loads the map from the set
    /// without reading the folder.
    fn write(
        &mut self,
        path: &Path,
        file: &MapExtension,
        text: &Option<String>,
    ) -> Result<(), String> {
        let bad = |e| format!("brush: {e}");
        write(path, text.as_deref()).map_err(bad)?;
        self.pending.take_if(|(pending, _)| pending == path);
        self.pushed.remove(&file.stem());
        let shown = self.shown.as_mut().map(|shown| &mut shown.library);
        let shared = shown
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &self.library));
        let set = |library: &mut Arc<Library>| {
            Arc::make_mut(library)
                .set_source(file, text.as_deref())
                .map_err(bad)
        };
        set(&mut self.library)?;
        // The running map has the change too.
        match shown {
            Some(shown) if shared => *shown = self.library.clone(),
            Some(shown) => set(shown)?,
            None => {}
        }
        Ok(())
    }
}

/// An `edits` file taken apart: its placed brushes, its edits and its other fields.
struct Doc {
    rest: serde_json::Map<String, serde_json::Value>,
    brushes: Brushes,
    placed: Vec<Placed>,
}

impl Doc {
    fn parse(text: Option<&str>, file: &MapExtension) -> Result<Self, String> {
        let bad = |e: serde_json::Error| format!("brush: {}: {e}", file.stem());
        let mut rest: serde_json::Map<String, serde_json::Value> = match text {
            Some(text) => crate::json::parse(text).map_err(bad)?,
            None => serde_json::Map::new(),
        };
        let mut take = |key| rest.remove(key).unwrap_or_else(|| Vec::<()>::new().into());
        let (brushes, placed) = (take("brushes"), take("placed"));
        for (key, value) in [
            ("game", &file.game),
            ("map", &file.map),
            ("name", &EDITS.to_owned()),
        ] {
            rest.entry(key).or_insert_with(|| value.clone().into());
        }
        Ok(Self {
            rest,
            brushes: serde_json::from_value(brushes).map_err(bad)?,
            placed: serde_json::from_value(placed).map_err(bad)?,
        })
    }

    /// Replaces the record with `placed`'s id or adds one, with the next free id for 0.
    fn put(&mut self, mut placed: Placed) -> u32 {
        if placed.id == 0 {
            placed.id = 1 + self.placed.iter().map(|p| p.id).max().unwrap_or(0);
        }
        let id = placed.id;
        match self.placed.iter_mut().find(|p| p.id == id) {
            Some(record) => *record = placed,
            None => self.placed.push(placed),
        }
        id
    }

    /// The placed brushes that differ from `before`'s, by id, as they are here; `None` if the
    /// edits differ too.
    fn placed_since(&self, before: &Self) -> Option<Vec<(u32, Option<Placed>)>> {
        if self.brushes != before.brushes {
            return None;
        }
        let find = |doc: &Self, id| doc.placed.iter().find(|p| p.id == id).cloned();
        let ids: BTreeSet<u32> = (self.placed.iter().chain(&before.placed))
            .map(|p| p.id)
            .collect();
        let changed = ids.into_iter().map(|id| (id, find(self, id)));
        Some(
            changed
                .filter(|(id, here)| *here != find(before, *id))
                .collect(),
        )
    }

    /// The file's text, one edit or placed brush per line, fields in their own order, so it
    /// reads like a log.
    fn text(&self) -> Result<String, String> {
        let show = |e: serde_json::Error| e.to_string();
        let mut fields = Vec::new();
        for (key, value) in &self.rest {
            let value = serde_json::to_string(value).map_err(show)?;
            fields.push(format!("  {}: {value}", serde_json::Value::from(&**key)));
        }
        let edits = self.brushes.lines().map_err(show)?;
        let placed = self.placed.iter().map(serde_json::to_string);
        let placed = placed.collect::<Result<Vec<_>, _>>().map_err(show)?;
        for (key, lines) in [("brushes", edits), ("placed", placed)] {
            if !lines.is_empty() {
                fields.push(format!(
                    "  \"{key}\": [\n    {}\n  ]",
                    lines.join(",\n    ")
                ));
            }
        }
        Ok(format!("{{\n{}\n}}\n", fields.join(",\n")))
    }
}

/// Writes a small file, or deletes it when there is no text.
fn write(path: &Path, text: Option<&str>) -> Result<(), String> {
    let done = match text {
        Some(text) => std::fs::write(path, text),
        None => std::fs::remove_file(path).or_else(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(e),
        }),
    };
    done.map_err(|e| format!("could not write {}: {e}", path.display()))
}

/// A file that may not be there yet, read once per command.
fn read_small(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("brush: {}: {e}", path.display())),
    }
}
