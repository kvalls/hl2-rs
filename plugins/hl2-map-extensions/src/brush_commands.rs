//! The `brush_*` console commands: one for each thing to do with a brush, so that completion lists
//! them and `help` explains each. Their words are `hl2_map_edit::command`'s.

use crate::command::{Op, request};
use hl2_ui::console::{Console, Effect};
use source_ui::console::command::{Arg, Outcome, Spec};

/// A map brush: the one aimed at, or its bounds as six numbers.
const BRUSH: Arg<<Console as source_ui::console::command::Context>::Names> = Arg::Choices(&[(
    "look",
    "the brush under the crosshair; or give its bounds, 6 numbers",
)]);
/// A box: six numbers, or a size at the crosshair.
const BOX: Arg<<Console as source_ui::console::command::Context>::Names> = Arg::Choices(&[(
    "@look",
    "@look <sx sy sz>: a box of that size at the crosshair; or 6 numbers",
)]);

/// Every command, in the order `help` and the docs give them.
pub const SPECS: &[Spec<Console>] = &[
    spec(
        "brush_look",
        "brush_look: describe the brush under the crosshair: its bounds, what made it, and each side's material",
        &[],
    ),
    spec(
        "brush_info",
        "brush_info <look|6 numbers>: describe a brush, named by its bounds",
        &[BRUSH],
    ),
    spec(
        "brush_find",
        "brush_find <x> <y> <z> [radius]: list the brushes near a point (64 units)",
        &[Arg::Free, Arg::Free, Arg::Free, Arg::Free],
    ),
    spec(
        "brush_grid",
        "brush_grid <units>: snap @look boxes to a grid (0: off)",
        &[Arg::Free],
    ),
    spec(
        "brush_materials",
        "brush_materials <part of a name>: list installed materials",
        &[Arg::Free],
    ),
    spec(
        "brush_add",
        "brush_add <@look sx sy sz|6 numbers> <material> [repeat]: add a brush to the map; reloads in place",
        &[BOX],
    ),
    spec(
        "brush_remove",
        "brush_remove <look|6 numbers>: remove a brush of the map; reloads in place",
        &[BRUSH],
    ),
    spec(
        "brush_reshape",
        "brush_reshape <look|6 numbers> <@look sx sy sz|6 numbers>: give a brush of the map a new box; reloads in place",
        &[BRUSH, BOX],
    ),
    spec(
        "brush_cut",
        "brush_cut <look|6 numbers> <@look sx sy sz|6 numbers> <material>: cut a box out of a brush, its inner sides in the material; reloads in place",
        &[BRUSH, BOX],
    ),
    spec(
        "brush_paint",
        "brush_paint <look|6 numbers|entity> <side|look|all> <material|-> [repeat] [u v]: paint a side (+x -x +y -y +z -z) of a brush or a placed one, at once; - keeps the material",
        &[
            BRUSH,
            Arg::Values(&["look", "all", "+x", "-x", "+y", "-y", "+z", "-z"]),
        ],
    ),
    spec(
        "brush_move",
        "brush_move <look|6 numbers|entity> <x> <y> <z>: move a brush of the map by that much and reload in place, or put a placed one there at once",
        &[BRUSH],
    ),
    spec(
        "brush_spawn",
        "brush_spawn <@look sx sy sz|6 numbers> <material> [repeat]: place a brush one can move, at once; prints its entity id",
        &[BOX],
    ),
    spec(
        "brush_lift",
        "brush_lift <look|6 numbers>: turn a brush of the map into a placed one; reloads in place",
        &[BRUSH],
    ),
    spec(
        "brush_list",
        "brush_list: list the placed brushes and their entity ids",
        &[],
    ),
    spec(
        "brush_rotate",
        "brush_rotate <entity> <pitch> <yaw> <roll>: turn a placed brush to these angles, at once",
        &[Arg::Free, Arg::Free, Arg::Free, Arg::Free],
    ),
    spec(
        "brush_size",
        "brush_size <entity> <6 numbers>: give a placed brush a new box about its own origin, at once",
        &[Arg::Free],
    ),
    spec(
        "brush_kill",
        "brush_kill <entity>: remove a placed brush, or any brush entity of the map, at once",
        &[Arg::Free],
    ),
    spec(
        "brush_undo",
        "brush_undo: take back the last brush edit: at once for a placed brush, else by reloading in place",
        &[],
    ),
];

const fn spec(
    name: &'static str,
    help: &'static str,
    args: &'static [Arg<<Console as source_ui::console::command::Context>::Names>],
) -> Spec<Console> {
    Spec {
        name,
        help,
        args,
        run,
        value: None,
        setting: None,
    }
}

fn run(_: &mut Console, spec: &Spec<Console>, args: &[String]) -> Outcome<Effect> {
    let op = parse(spec.name, args).map_err(|e| match e.is_empty() {
        true => spec.usage(),
        false => format!("{}: {e}", spec.name),
    })?;
    request(op)
}

/// What a command and its words ask for. An empty error: words are missing.
pub fn parse(name: &str, args: &[String]) -> Result<Op, String> {
    let op = name.strip_prefix("brush_").unwrap_or(name);
    match (op, args) {
        ("undo", []) => Ok(Op::Undo),
        ("materials", [pattern]) => Ok(Op::Materials(pattern.clone())),
        ("undo" | "materials", _) => Err(String::new()),
        _ => {
            let words: Vec<String> = [&[op.to_owned()], args].concat();
            hl2_map_edit::command::parse(&words)?;
            Ok(Op::Brush(words))
        }
    }
}
