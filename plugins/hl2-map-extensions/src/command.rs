//! `map_ext`: loads and changes map extensions while the game runs, from the local console, `+`
//! startup commands or the remote console. `load`, `push`, `builtin`, `clear` and
//! `reload` then change the running map to match (the Bevy adapter does that).
//! The `brush_*` commands (`brush_commands`) send their requests through here too.

use source_ui::console::command::{Arg, Outcome, Spec};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", content = "value", rename_all = "snake_case")]
pub enum Op {
    Enabled(Option<bool>),
    /// Use one map file, or a folder's `entities/` and `maps/` (read off the
    /// frame), and show a style of theirs.
    Load(Option<String>, Option<String>),
    /// No map files: maps as they are installed.
    Clear,
    /// One descriptor or map file as inline JSON; the console tokenizer strips `"`, so it is
    /// written with `'`.
    Push(String),
    /// Read the folder in use again (the plugin's own if none) and show a style.
    Reload(Option<String>),
    /// Use the built-in files.
    Builtin,
    Status,
    /// The walk nodes added around the player, within this many units.
    Nav(Option<String>),
    /// The words of a `brush_*` command (`hl2_map_edit::command`): a query, or an edit stored in the map's
    /// `edits` file and shown on the running map.
    Brush(Vec<String>),
    /// Takes back the last brush edit.
    Undo,
    /// Installed materials whose name contains a word.
    Materials(String),
    /// The map's static props around the player, within a radius.
    Props(Option<String>),
    /// The wall under the crosshair, the space behind it and a building to start from.
    Wall,
    /// Print the running map's sky, sun and fog as keys of a map file.
    Style,
}

/// The console effect: an object only this plugin's adapter reads.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Request {
    pub map_ext: Op,
}

const OPS: &[(&str, &str)] = &[
    (
        "enabled",
        "enabled [0|1]: show or save automatic map extension loading and update the current map",
    ),
    (
        "load",
        "load [file|folder] [style]: use one map file (<folder>/maps/<map>_ext.jsonc or .json), or all of a folder's entities/ and maps/ (default: the last one or the plugin's own), and change the running map to match; in one of the styles the map files list, or in none",
    ),
    (
        "clear",
        "unload every map file: the running map is as installed again",
    ),
    (
        "push",
        "push <json>: add or replace one descriptor or map file, written with ' for \", and change the running map to match",
    ),
    (
        "reload",
        "reload [style]: read the files in use again (or the plugin's own folder) and change the running map where they differ; it shows that style of theirs, or none",
    ),
    (
        "builtin",
        "use the files built into the plugin on the running map",
    ),
    ("status", "print the set in use and where it comes from"),
    (
        "nav",
        "nav [radius]: list the walk nodes added around you (256 units) and what each is linked to",
    ),
    (
        "props",
        "props [radius]: list the map's static props around you (256 units), as a map file's remove_static_props names them",
    ),
    (
        "style",
        "print the sky, sun and fog of the running map as the keys of a map file or of a style, to start from",
    ),
    (
        "wall",
        "measure the wall under the crosshair and the free space behind it, and print a building for a map file",
    ),
];

pub fn spec() -> Spec<hl2_ui::console::Console> {
    Spec {
        name: "map_ext",
        help: "map_ext <enabled|load|clear|push|reload|builtin|status|nav|props|wall|style> [0|1|file|folder|json|style|radius]: load map extensions and edit them live",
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
    request(op)
}

/// The effect that hands a request to the adapter.
pub(crate) fn request(op: Op) -> Outcome<hl2_ui::console::Effect> {
    let request = serde_json::to_value(Request { map_ext: op }).map_err(|e| e.to_string())?;
    Ok(Some(hl2_ui::console::Effect::Extension(request)))
}

pub fn parse(args: &[String]) -> Option<Op> {
    let (op, rest) = args.split_first()?;
    Some(match (op.to_ascii_lowercase().as_str(), rest) {
        ("enabled", []) => Op::Enabled(None),
        ("enabled", [value]) => Op::Enabled(Some(match value.as_str() {
            "0" => false,
            "1" => true,
            _ => return None,
        })),
        ("load", []) => Op::Load(None, None),
        ("load", [path]) => Op::Load(Some(path.clone()), None),
        ("load", [path, style]) => Op::Load(Some(path.clone()), Some(style.clone())),
        ("clear", []) => Op::Clear,
        ("push", words) if !words.is_empty() => Op::Push(words.join(" ").replace('\'', "\"")),
        ("reload", []) => Op::Reload(None),
        ("reload", [style]) => Op::Reload(Some(style.clone())),
        ("builtin", []) => Op::Builtin,
        ("status", []) => Op::Status,
        ("wall", []) => Op::Wall,
        ("style", []) => Op::Style,
        ("nav", []) => Op::Nav(None),
        ("nav", [radius]) if radius.parse::<f32>().is_ok() => Op::Nav(Some(radius.clone())),
        ("props", []) => Op::Props(None),
        ("props", [radius]) if radius.parse::<f32>().is_ok() => Op::Props(Some(radius.clone())),
        _ => return None,
    })
}
