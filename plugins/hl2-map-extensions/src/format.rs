//! Data formats: reusable building-block descriptors (`entities/*.json`) and per-map extension
//! files (`maps/<map>_ext.json`). Descriptors name installed materials and sizes only, never assets.

use serde::Deserialize;
use std::collections::BTreeMap;

/// A reusable building block, composed into rooms by id.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Descriptor {
    /// A flat slab: wall, floor or ceiling.
    Panel(Panel),
    /// A room made of panels.
    Room(RoomKit),
    /// A rectangular opening placed by size: a doorway, an arch.
    Opening(Opening),
    /// An entity placed with an opening, such as a door: class, keys and where it sits.
    Entity(EntityKit),
    /// A breakable pane filling an opening.
    Glass(GlassKit),
    /// A moving leaf filling an opening: a sliding door, a tilting window.
    Leaf(LeafKit),
    /// A fitting placed on a room surface: entities (a lamp model) and the light it gives.
    Fixture(Fixture),
    /// Stairs between storeys, with the stairwell they cut.
    Stairs(StairsKit),
    /// A ladder between storeys, with the hatch it cuts.
    Ladder(LadderKit),
}

#[derive(Clone, Debug, Deserialize)]
pub struct Panel {
    pub id: String,
    /// Installed material path without `materials/` and `.vmt`.
    pub material: String,
    /// Collision slab thickness behind the visible face, in units (0: visible face only).
    pub thickness: f32,
    /// World units per texture repeat.
    pub repeat: f32,
}

/// A placed opening's size, in units.
#[derive(Clone, Debug, Deserialize)]
pub struct Opening {
    pub id: String,
    pub width: f32,
    pub height: f32,
    /// Entity descriptors placed in the opening (a door; a window frame).
    #[serde(default)]
    pub entities: Vec<String>,
    /// Glass descriptor filling the opening as a breakable pane.
    #[serde(default)]
    pub glass: Option<String>,
    /// Leaf descriptor filling the opening as a moving brush.
    #[serde(default)]
    pub leaf: Option<String>,
}

/// A moving leaf: a brush model `thickness` deep, the size of its opening, spawned as
/// `classname` with `keyvalues` and those of its `motion`. Its faces show `picture`, or a
/// `pane` of glass framed by the `edge` panel, or that panel alone; its edges show the panel.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeafKit {
    pub id: String,
    /// `func_door` for a slide, `func_door_rotating` for a tilt.
    pub classname: String,
    pub thickness: f32,
    pub edge: String,
    #[serde(default)]
    pub picture: Option<Picture>,
    #[serde(default)]
    pub pane: Option<Pane>,
    /// The fixed frame a tilting leaf sits in; the leaf fills what it leaves of the opening.
    #[serde(default)]
    pub casing: Option<Casing>,
    pub motion: Motion,
    #[serde(default)]
    pub keyvalues: BTreeMap<String, String>,
}

/// Part of a texture, stretched over a face: `face_px` is `[x0, y0, x1, y1]` (y down) in a
/// texture of `texture_px`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub material: String,
    pub texture_px: [f32; 2],
    pub face_px: [f32; 4],
}

/// A fixed frame lining an opening, `width` wide and `depth` deep, with a `stop` standing that
/// far in front of the leaf's edges on the side it does not open to.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Casing {
    pub panel: String,
    pub width: f32,
    pub depth: f32,
    pub stop: f32,
}

/// Glass set in a frame `frame` units wide.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pane {
    pub material: String,
    pub frame: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// Into the wall, its own size away.
    Slide(Slide),
    /// About its lower edge, the top coming into the room by this many degrees.
    Tilt(f32),
}

/// Which way a leaf slides, left and right as seen from inside the room that lists its opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slide {
    Up,
    Down,
    Left,
    Right,
}

/// A breakable pane: a thin brush model of `material` spanning its opening, spawned as
/// `classname` (`func_breakable`) with `keyvalues` (Source `material` 0 is glass).
#[derive(Clone, Debug, Deserialize)]
pub struct GlassKit {
    pub id: String,
    pub classname: String,
    pub material: String,
    pub thickness: f32,
    #[serde(default)]
    pub keyvalues: BTreeMap<String, String>,
}

/// An entity template. `offset` places its origin in the opening's frame: along the opening
/// from its first edge, up from the sill, and along the outward normal from the middle of the
/// cut depth. The template's local +y runs along the opening, as a door leaf from its hinge.
#[derive(Clone, Debug, Deserialize)]
pub struct EntityKit {
    pub id: String,
    pub classname: String,
    #[serde(default)]
    pub keyvalues: BTreeMap<String, String>,
    #[serde(default)]
    pub offset: [f32; 3],
    /// Degrees added to the yaw that turns the template's local +y along the opening.
    #[serde(default)]
    pub yaw: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RoomKit {
    pub id: String,
    pub floor: String,
    pub ceiling: String,
    pub walls: String,
    /// Panel for the sides of openings cut through existing walls.
    pub reveal: String,
    /// Baked light every surface of the room gets before its lamps (linear, 1 = full bright).
    #[serde(default = "default_ambient")]
    pub ambient: [f32; 3],
    /// Thickness of the slabs between storeys.
    #[serde(default = "default_slab")]
    pub slab: f32,
}

fn default_ambient() -> [f32; 3] {
    [0.1, 0.1, 0.11]
}

fn default_slab() -> f32 {
    8.
}

/// A reusable fitting. Entity offsets are in the frame of the room surface it is placed on:
/// along its first and second tangent axes and out into the room; their local +x faces into
/// the room from a wall.
#[derive(Clone, Debug, Deserialize)]
pub struct Fixture {
    pub id: String,
    #[serde(default)]
    pub entities: Vec<String>,
    #[serde(default)]
    pub light: Option<LampLight>,
}

/// A lamp's light, in Source `light` terms: colour 0..255, brightness, and the distances at
/// which it falls to half and to nothing. It is baked into the room's lightmap and also lights
/// models through a `light_dynamic`.
#[derive(Clone, Debug, Deserialize)]
pub struct LampLight {
    pub color: [f32; 3],
    pub brightness: f32,
    pub fifty_percent: f32,
    pub zero_percent: f32,
    /// Where the light sits, in the fixture's frame.
    #[serde(default)]
    pub offset: [f32; 3],
}

impl Descriptor {
    pub fn id(&self) -> &str {
        match self {
            Self::Panel(p) => &p.id,
            Self::Room(r) => &r.id,
            Self::Opening(o) => &o.id,
            Self::Entity(e) => &e.id,
            Self::Glass(g) => &g.id,
            Self::Leaf(l) => &l.id,
            Self::Fixture(f) => &f.id,
            Self::Stairs(s) => &s.id,
            Self::Ladder(l) => &l.id,
        }
    }
}

/// Axis-aligned box as `[min, max]`, in map units.
pub type Bounds = [[f32; 3]; 2];

/// Edits for one map. A map may have several files, identified by `(game, map, name)`; the
/// `edits` file (named [`EDITS`]) is the one the `brush` commands write, applied after the others.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapExtension {
    pub game: String,
    pub map: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub buildings: Vec<crate::layout::Building>,
    /// Brush edits, applied in order after this file's buildings.
    #[serde(default)]
    pub brushes: Vec<hl2_map_edit::edit::Edit>,
    /// Static props of the map taken out (`map_ext props` lists those nearby).
    #[serde(default)]
    pub remove_static_props: Vec<StaticProp>,
    /// Brush entities placed from the console, spawned once the map is in. Only the `edits`
    /// file has them.
    #[serde(default)]
    pub placed: Vec<hl2_map_edit::entity::Placed>,
}

/// One of the map's static props, by its model and where it stands.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticProp {
    pub model: String,
    pub origin: [f32; 3],
}

/// The name of the map file the `brush` commands write.
pub const EDITS: &str = "edits";

impl MapExtension {
    /// The (empty) `edits` file of a map.
    pub fn edits_for(game: &str, map: &str) -> Self {
        Self {
            game: game.to_owned(),
            map: map.to_owned(),
            name: EDITS.to_owned(),
            buildings: Vec::new(),
            brushes: Vec::new(),
            remove_static_props: Vec::new(),
            placed: Vec::new(),
        }
    }
    /// Refuses malformed brush edits, placed brushes outside the `edits` file, ones that cannot
    /// be built and ids that do not name one record.
    pub fn check_edits(&self) -> Result<(), String> {
        for (i, edit) in self.brushes.iter().enumerate() {
            hl2_map_edit::edit::check(edit)
                .map_err(|e| format!("{} brush edit {}: {e}", self.file_name(), i + 1))?;
        }
        let error = |e: String| Err(format!("{} placed brush {e}", self.file_name()));
        if !self.placed.is_empty() && !self.name.eq_ignore_ascii_case(EDITS) {
            return error(format!("only the {EDITS} file has them"));
        }
        let mut ids = std::collections::BTreeSet::new();
        for placed in &self.placed {
            if placed.id == 0 || !ids.insert(placed.id) {
                return error(format!("{}: ids are from 1, each used once", placed.id));
            }
            if let Err(e) = placed.check() {
                return error(format!("{}: {e}", placed.id));
            }
        }
        Ok(())
    }
    pub fn is_for(&self, game: &str, map: &str) -> bool {
        self.game.eq_ignore_ascii_case(game) && self.map.eq_ignore_ascii_case(map)
    }
    /// The same file: same game, map and name.
    pub fn same_file(&self, other: &Self) -> bool {
        self.is_for(&other.game, &other.map) && self.name.eq_ignore_ascii_case(&other.name)
    }
    /// Where the file lives in a folder: `maps/<map>_ext.json`, or `maps/<map>_<name>.json`.
    pub fn file_name(&self) -> String {
        let map = self.map.to_ascii_lowercase();
        if self.name.is_empty() {
            format!("{map}_ext.json")
        } else {
            format!("{map}_{}.json", self.name.to_ascii_lowercase())
        }
    }
}

/// A wall face of the map whose texture shows windows or doors as pixels; recognized openings
/// are cut through, and so are the openings of the room walls standing against it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facade {
    #[serde(rename = "facade_id")]
    pub id: String,
    /// Material of the face (a map's cubemap-patched copy matches by its base name).
    pub material: String,
    /// Box enclosing the face, or the part of it whose recognized openings are meant.
    pub face_box: Bounds,
    /// Outward axis of the face: `+x`, `-x`, `+y`, `-y`.
    pub normal: String,
    /// Texture size in pixels, the space of `openings_px` (needed when there are any).
    #[serde(default)]
    pub texture_px: Option<[f32; 2]>,
    /// Recognized openings as `[x0, y0, x1, y1]` texture pixels (y down).
    #[serde(default)]
    pub openings_px: Vec<[f32; 4]>,
    /// The openings of room walls bound to this facade, in world terms: filled when the
    /// building tree is lowered, never read from the file.
    #[serde(skip)]
    pub placed: Vec<crate::plan::PlacedOpening>,
    /// `building/facades/id`, set by lowering.
    #[serde(skip)]
    pub path: String,
    /// Axis-aligned brushes the openings go through (the face's brush, its backing).
    pub cut_brushes: Vec<Bounds>,
    /// Other materials whose faces inside the cut brushes also get the openings.
    #[serde(default)]
    pub cut_materials: Vec<String>,
    /// Glass descriptor filling every recognized opening (`openings_px`).
    #[serde(default)]
    pub glass: Option<String>,
    /// Leaf descriptor, one that tilts, filling every recognized opening instead of glass.
    #[serde(default)]
    pub leaf: Option<String>,
    /// Panel the face is repainted with, around its openings (the map's own material if unset).
    #[serde(default)]
    pub panel: Option<String>,
}

/// A flight of solid steps from one storey to the next. The step count follows from the
/// height to climb (no riser above `max_rise`, which stays under the player's 18-unit step).
/// Its cutout opens the slab above every step where a player stepping up onto it (`headroom`
/// above the tread: 72 tall, lifted 18 by the step-up, and a margin) would hit it, back by
/// the player's width, through to the top step.
#[derive(Clone, Debug, Deserialize)]
pub struct StairsKit {
    pub id: String,
    pub max_rise: f32,
    pub tread: f32,
    pub width: f32,
    #[serde(default = "default_headroom")]
    pub headroom: f32,
    /// Panels for treads, risers and sides.
    pub treads: String,
    pub risers: String,
    pub sides: String,
}

fn default_headroom() -> f32 {
    96.
}

/// A ladder against a wall up to the next storey: model segments stacked to its height, a
/// `func_useableladder` line `standoff` out from the wall, dismount points, and the hatch it
/// cuts in the slab it climbs through. Offsets are `[forward, left, up]` from its foot at the
/// wall, forward pointing away from the wall; top dismounts are measured from the top floor.
#[derive(Clone, Debug, Deserialize)]
pub struct LadderKit {
    pub id: String,
    #[serde(default)]
    pub entities: Vec<String>,
    /// Height of one model segment.
    pub segment: f32,
    pub standoff: f32,
    /// Hatch size: across the wall, and out from it.
    pub hatch: [f32; 2],
    #[serde(default)]
    pub bottom_dismounts: Vec<[f32; 3]>,
    #[serde(default)]
    pub top_dismounts: Vec<[f32; 3]>,
}
