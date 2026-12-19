//! Brush edits made from the console: each `brush` command that changes the map appends one
//! edit to the map's `edits` file (`maps/<map>_edits.json` in the folder in use, the plugin's
//! own by default), and `undo` puts the file back as it was. The file is written on the
//! loading worker just before the folder is read again, so an edit is saved and shown by the
//! same reload, and a later `reload` cannot lose it; an edit the live map took without a
//! reload is written at once as well. No other file is ever written.

use crate::MapExtensions;
use crate::format::{EDITS, MapExtension};
use crate::live::DEFAULT_FOLDER;
use hl2_map_edit::edit::Edit;
use std::path::{Path, PathBuf};

/// Most `undo` steps kept.
const HISTORY: usize = 64;

impl MapExtensions {
    /// Appends `edit` to the `edits` file of `map`, the gameplay map the last load extended.
    pub fn brush_edit(&self, map: &str, edit: &Edit) -> Result<String, String> {
        self.record(map, edit, false)
    }

    /// `brush_edit` for an edit already made to the live map: the file is written now, as no
    /// reload follows, and again unchanged by the next load (so later edits extend it).
    pub fn brush_edit_live(&self, map: &str, edit: &Edit) -> Result<String, String> {
        self.record(map, edit, true)
    }

    fn record(&self, map: &str, edit: &Edit, now: bool) -> Result<String, String> {
        hl2_map_edit::edit::check(edit).map_err(|e| format!("map_ext brush: {e}"))?;
        let mut state = self.state();
        let game = match &state.last {
            Some((game, last)) if last.eq_ignore_ascii_case(map) => game.clone(),
            _ => {
                return Err(format!(
                    "map_ext brush: {map} was not loaded with extensions"
                ));
            }
        };
        let folder = state
            .folder
            .clone()
            .unwrap_or_else(|| PathBuf::from(DEFAULT_FOLDER));
        if !folder.join("maps").is_dir() {
            return Err(format!(
                "map_ext brush: {} has no maps/ folder; use map_ext load <folder>",
                folder.display()
            ));
        }
        let file = MapExtension::edits_for(&game, map);
        let path = folder.join("maps").join(file.file_name());
        let old = match &state.pending {
            Some((pending, text)) if *pending == path => text.clone(),
            _ if state.folder.is_some() => state.library.source_of(&file),
            // Switching from the built-in set: the folder's own file is the one to extend.
            _ => read_small(&path)?,
        };
        let text = append(old.as_deref(), &file, edit)?;
        if now {
            std::fs::write(&path, &text)
                .map_err(|e| format!("map_ext brush: could not write {}: {e}", path.display()))?;
        }
        state.history.push((path.clone(), old));
        if state.history.len() > HISTORY {
            state.history.remove(0);
        }
        state.pending = Some((path, Some(text)));
        (state.folder, state.reread) = (Some(folder), true);
        Ok(format!(
            "map_ext brush: {} edit {}",
            file.file_name(),
            serde_json::to_string(edit).unwrap_or_default()
        ))
    }

    /// Puts the last changed `edits` file back as it was before its last edit.
    pub fn undo(&self) -> Result<String, String> {
        let mut state = self.state();
        let (path, text) = state.history.pop().ok_or("map_ext undo: nothing to undo")?;
        let line = format!("map_ext undo: {}", path.display());
        state.pending = Some((path, text));
        state.reread = state.folder.is_some();
        Ok(line)
    }

    /// Writes (or deletes) a pending `edits` file. Runs on the loading worker.
    pub(crate) fn write_pending(&self, pending: Option<(PathBuf, Option<String>)>) {
        let Some((path, text)) = pending else {
            return;
        };
        let done = match &text {
            Some(text) => std::fs::write(&path, text),
            None => std::fs::remove_file(&path).or_else(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(e),
            }),
        };
        let line = match done {
            Ok(()) if text.is_none() => format!("map_ext: removed {}", path.display()),
            Ok(()) => format!("map_ext: wrote {}", path.display()),
            Err(e) => format!("map_ext: could not write {}: {e}", path.display()),
        };
        self.report(line);
    }
}

/// `old` (an `edits` file's text, or none yet) with `edit` appended to its `brushes`. Written
/// one edit per line, fields in their own order, so the file reads like a log; other fields of
/// the file are kept.
fn append(old: Option<&str>, file: &MapExtension, edit: &Edit) -> Result<String, String> {
    let bad = |e: serde_json::Error| format!("map_ext brush: {}: {e}", file.file_name());
    let (mut doc, mut brushes) = match old {
        Some(text) => {
            let mut doc: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(text).map_err(bad)?;
            let brushes = doc.remove("brushes").unwrap_or_default();
            let brushes: Vec<Edit> = serde_json::from_value(brushes).map_err(bad)?;
            (doc, brushes)
        }
        None => (serde_json::Map::new(), Vec::new()),
    };
    for (key, value) in [
        ("game", &file.game),
        ("map", &file.map),
        ("name", &EDITS.to_owned()),
    ] {
        doc.entry(key).or_insert_with(|| value.clone().into());
    }
    brushes.push(edit.clone());
    let mut text = String::from("{\n");
    for (key, value) in &doc {
        let value = serde_json::to_string(value).map_err(|e| e.to_string())?;
        text += &format!("  {}: {value},\n", serde_json::Value::from(key.as_str()));
    }
    text += "  \"brushes\": [\n";
    for (i, edit) in brushes.iter().enumerate() {
        let line = serde_json::to_string(edit).map_err(|e| e.to_string())?;
        let comma = if i + 1 < brushes.len() { "," } else { "" };
        text += &format!("    {line}{comma}\n");
    }
    text += "  ]\n}\n";
    Ok(text)
}

/// A file that may not be there yet, read once when edits first go to a folder.
fn read_small(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("map_ext brush: {}: {e}", path.display())),
    }
}
