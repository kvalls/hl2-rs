//! `map_ext`: loads and changes map extensions while the game runs, from the local console, `+`
//! startup commands or the remote console. `load`, `push`, `builtin`, `clear`, `reload`, brush
//! edits and `undo` then load the current map again where the player stands (the Bevy adapter
//! does that).

use source_ui::console::command::{Arg, Outcome, Spec};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", content = "value", rename_all = "snake_case")]
pub enum Op {
    /// Use one map file, or a folder's `entities/` and `maps/` (read off the frame, at the map
    /// load).
    Load(Option<String>),
    /// No map files: maps as they are installed.
    Clear,
    /// One descriptor or map file as inline JSON; the console tokenizer strips `"`, so it is
    /// written with `'`.
    Push(String),
    /// Read the folder in use again (the plugin's own if none) and reload the map.
    Reload,
    /// Use the built-in files.
    Builtin,
    Status,
    /// A `brush` command (`hl2_map_edit::command`): a query, or an edit stored in the map's
    /// `edits` file and shown by reloading in place.
    Brush(Vec<String>),
    /// Takes back the last brush edit, live for placed brushes, else by reloading in place.
    Undo,
    /// Installed materials whose name contains a word.
    Materials(String),
    /// The map's static props around the player, within a radius.
    Props(Option<String>),
}

/// The console effect: an object only this plugin's adapter reads.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Request {
    pub map_ext: Op,
}

const OPS: &[(&str, &str)] = &[
    (
        "load",
        "load [file|folder]: use one map file (<folder>/maps/<map>_ext.json), or all of a folder's entities/ and maps/ (default: the last one or the plugin's own), and reload the map in place; nothing is loaded at the start",
    ),
    (
        "clear",
        "unload every map file and reload in place: the map as installed",
    ),
    (
        "push",
        "push <json>: add or replace one descriptor or map file, written with ' for \", and reload in place",
    ),
    (
        "reload",
        "read the files in use again (or the plugin's own folder) and reload the map in place",
    ),
    (
        "builtin",
        "use the files built into the plugin and reload in place",
    ),
    ("status", "print the set in use and where it comes from"),
    (
        "brush",
        "brush <find|info|look|grid|add|remove|reshape|move|cut|paint> ...: read or edit brushes (boxes as 6 numbers or @look sx sy sz); edits go to maps/<map>_edits.json and reload in place (remove and paint show at once); spawn, lift (a map brush), list, kill, move, rotate, size and paint with an entity id act on placed brushes, at once",
    ),
    (
        "undo",
        "take back the last brush edit: at once for a placed brush, else by reloading in place",
    ),
    (
        "materials",
        "materials <part of a name>: list installed materials, for brush add, cut and paint",
    ),
    (
        "props",
        "props [radius]: list the map's static props around you (256 units), as a map file's remove_static_props names them",
    ),
];

pub fn spec() -> Spec<hl2_ui::console::Console> {
    Spec {
        name: "map_ext",
        help: "map_ext <load|clear|push|reload|builtin|status|brush|undo|materials|props> [file|folder|json|brush command|name|radius]: load map extensions and edit them live",
        args: &[Arg::Choices(OPS), Arg::Free],
        run,
        value: None,
        setting: None,
    }
}

fn run(
    _console: &mut hl2_ui::console::Console,
    spec: &Spec<hl2_ui::console::Console>,
    args: &[String],
) -> Outcome<hl2_ui::console::Effect> {
    let op = parse(args).ok_or_else(|| spec.usage())?;
    if let Op::Brush(words) = &op {
        hl2_map_edit::command::parse(words)?;
    }
    let request = serde_json::to_value(Request { map_ext: op }).map_err(|e| e.to_string())?;
    Ok(Some(hl2_ui::console::Effect::Extension(request)))
}

pub fn parse(args: &[String]) -> Option<Op> {
    let (op, rest) = args.split_first()?;
    Some(match (op.to_ascii_lowercase().as_str(), rest) {
        ("load", []) => Op::Load(None),
        ("load", [path]) => Op::Load(Some(path.clone())),
        ("clear", []) => Op::Clear,
        ("push", words) if !words.is_empty() => Op::Push(words.join(" ").replace('\'', "\"")),
        ("reload", []) => Op::Reload,
        ("builtin", []) => Op::Builtin,
        ("status", []) => Op::Status,
        ("brush", words) => Op::Brush(words.to_vec()),
        ("undo", []) => Op::Undo,
        ("materials", [pattern]) => Op::Materials(pattern.clone()),
        ("props", []) => Op::Props(None),
        ("props", [radius]) if radius.parse::<f32>().is_ok() => Op::Props(Some(radius.clone())),
        _ => return None,
    })
}
