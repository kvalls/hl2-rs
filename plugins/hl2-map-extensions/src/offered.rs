//! The running map's extension files as text a helper may read and edit
//! ([`hl2_ui::extensions::TextFiles`]): the files of the folder in use that are for this map, by
//! their names without the extension, and the key reference. No path is ever taken.
use crate::format::MapExtension;
use crate::{Library, MapExtensions};
use hl2_ui::extensions::TextFiles;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The read-only texts, by name, and where they lie in a checkout: the key reference and how
/// to edit a map file.
const READ_ONLY: [(&str, &str); 2] = [
    ("reference", "docs/map_ext.md"),
    ("guide", ".agents/skills/hl2-map-ext/SKILL.md"),
];
const MAX_BYTES: usize = crate::live::MAX_FILE_BYTES as usize;

/// What may be edited now.
struct Offered {
    folder: PathBuf,
    game: String,
    map: String,
    /// The files by name; one that is not there yet is `None`.
    files: BTreeMap<String, Option<PathBuf>>,
}

impl MapExtensions {
    fn offered(&self) -> Result<Offered, String> {
        let (folder, only, last) = {
            let state = self.state();
            (state.folder.clone(), state.only.clone(), state.last.clone())
        };
        let folder = folder.ok_or("no map files in use; load a folder with `map_ext load`")?;
        let (game, map) = last.ok_or("no map is loaded")?;
        let mut files = BTreeMap::new();
        let entries = std::fs::read_dir(folder.join("maps")).map_err(|e| e.to_string())?;
        for path in entries.filter_map(|entry| entry.ok().map(|e| e.path())) {
            let Some(name) = crate::json::stem(&path) else {
                continue;
            };
            if only.as_ref().is_some_and(|only| !only.contains(&name)) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let parsed = crate::json::parse::<MapExtension>(&text);
            if parsed.is_ok_and(|file| file.is_for(&game, &map)) {
                files.insert(name, Some(path));
            }
        }
        let usual = format!("{map}_ext").to_ascii_lowercase();
        if only.is_none() && !folder.join("maps").join(format!("{usual}.jsonc")).exists() {
            files.entry(usual).or_insert(None);
        }
        Ok(Offered {
            folder,
            game,
            map,
            files,
        })
    }

    /// The whole set as the folder would be with `text` as the file `name`.
    fn check_edit(&self, offered: &Offered, name: &str, text: &str) -> Result<(), String> {
        let file: MapExtension = crate::json::parse(text).map_err(|e| e.to_string())?;
        if !file.is_for(&offered.game, &offered.map) || file.stem() != name {
            return Err(format!(
                "`game`, `map` and `name` must stay those of {name} on {}/{}",
                offered.game, offered.map
            ));
        }
        let mut state_library = self.state().library.sources.clone();
        state_library.maps.retain(|other| {
            !crate::json::parse::<MapExtension>(other).is_ok_and(|other| other.same_file(&file))
        });
        state_library.maps.push(text.to_owned());
        fn refs(texts: &[String]) -> Vec<&str> {
            texts.iter().map(String::as_str).collect()
        }
        let library = Library::parse(
            &refs(&state_library.descriptors),
            &refs(&state_library.maps),
        )?;
        let state = self.state();
        let library = library.using(&state.library.style)?;
        state.check(&library.maps)
    }
}

impl TextFiles for MapExtensions {
    fn list(&self) -> Result<Vec<String>, String> {
        let offered = self.offered()?;
        let mut names: Vec<String> = offered.files.into_keys().collect();
        let there = READ_ONLY
            .iter()
            .filter(|(_, path)| std::path::Path::new(path).is_file());
        names.extend(there.map(|(name, _)| (*name).to_owned()));
        Ok(names)
    }

    fn read(&self, name: &str) -> Result<String, String> {
        if let Some((_, path)) = READ_ONLY.iter().find(|(own, _)| *own == name) {
            return std::fs::read_to_string(path).map_err(|e| e.to_string());
        }
        let offered = self.offered()?;
        match offered.files.get(name) {
            Some(Some(path)) => std::fs::read_to_string(path).map_err(|e| e.to_string()),
            Some(None) => Ok(String::new()),
            None => Err(format!("{name} is not a file of this map")),
        }
    }

    fn replace(&self, name: &str, old: &str, new: &str) -> Result<(), String> {
        let offered = self.offered()?;
        let path = offered
            .files
            .get(name)
            .ok_or_else(|| format!("{name} is not a file of this map that can be edited"))?;
        let (path, text) = match path {
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                let found = text.matches(old).count();
                if old.is_empty() || found != 1 {
                    return Err(format!(
                        "`old` must stand once in {name}; it stands {found} times"
                    ));
                }
                (path.clone(), text.replacen(old, new, 1))
            }
            None if old.is_empty() => {
                let file = offered.folder.join("maps").join(format!("{name}.jsonc"));
                (file, new.to_owned())
            }
            None => return Err(format!("{name} is not there yet; give an empty `old`")),
        };
        if text.len() > MAX_BYTES {
            return Err(format!("{name} would be larger than {MAX_BYTES} bytes"));
        }
        self.check_edit(&offered, name, &text)
            .map_err(|e| format!("{e}; {name} is unchanged"))?;
        let part = path.with_extension("part");
        std::fs::write(&part, text).map_err(|e| e.to_string())?;
        std::fs::rename(&part, &path).map_err(|e| e.to_string())
    }
}

impl std::fmt::Debug for MapExtensions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapExtensions").finish_non_exhaustive()
    }
}
