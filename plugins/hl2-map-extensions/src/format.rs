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

/// A fixture on one surface of a room: `ceiling`, `floor`, or the wall on side `-x`, `+x`,
/// `-y`, `+y`. `at` is measured from the room's min corner along the surface's tangent axes
/// (x then y on ceiling and floor; across then up on a wall); the surface's centre if omitted.
#[derive(Clone, Debug, Deserialize)]
pub struct RoomFixture {
    pub fixture: String,
    pub surface: String,
    #[serde(default)]
    pub at: Option<[f32; 2]>,
}

impl Descriptor {
    pub fn id(&self) -> &str {
        match self {
            Self::Panel(p) => &p.id,
            Self::Room(r) => &r.id,
            Self::Opening(o) => &o.id,
            Self::Entity(e) => &e.id,
            Self::Glass(g) => &g.id,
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
pub struct MapExtension {
    pub game: String,
    pub map: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub buildings: Vec<Building>,
    /// Brush edits, applied in order after this file's buildings.
    #[serde(default)]
    pub brushes: Vec<hl2_map_edit::edit::Edit>,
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
        }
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

/// A house: the facades cut into the map's building and the storeys of rooms behind them,
/// built from one room kit (walls, reveals, default floor and ceiling, ambient light, slabs).
#[derive(Clone, Debug, Deserialize)]
pub struct Building {
    pub id: String,
    pub kit: String,
    #[serde(default)]
    pub facades: Vec<Facade>,
    #[serde(default)]
    pub storeys: Vec<Storey>,
}

/// One storey from its floor to its ceiling height (the gap to the next storey's floor is the
/// slab between them), with the panels its rooms use (the kit's floor and ceiling if omitted),
/// its rooms, the doors between them, and the stairs and ladders up to the next storey.
#[derive(Clone, Debug, Deserialize)]
pub struct Storey {
    pub floor: f32,
    pub ceiling: f32,
    #[serde(default)]
    pub floor_panel: Option<String>,
    #[serde(default)]
    pub ceiling_panel: Option<String>,
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub doors: Vec<InteriorDoor>,
    #[serde(default)]
    pub links: Vec<PlacedLink>,
}

/// A room: its footprint `[x, y]` on its storey, and its fixtures.
#[derive(Clone, Debug, Deserialize)]
pub struct Room {
    pub id: String,
    pub min: [f32; 2],
    pub max: [f32; 2],
    #[serde(default)]
    pub fixtures: Vec<RoomFixture>,
}

/// An `Opening` descriptor between two rooms of a storey that face each other across one wall
/// gap: `at` is the opening's centre along that wall (a world coordinate), its sill the floor.
/// Its entities face the first room, as a facade door faces the street: a door opens into the
/// second.
#[derive(Clone, Debug, Deserialize)]
pub struct InteriorDoor {
    pub opening: String,
    pub rooms: [String; 2],
    pub at: f32,
}

/// A wall face whose texture shows windows or doors as pixels; recognized openings are cut through.
#[derive(Clone, Debug, Deserialize)]
pub struct Facade {
    pub id: String,
    /// Material of the face (a map's cubemap-patched copy matches by its base name).
    pub material: String,
    /// Box enclosing the face.
    pub face_box: Bounds,
    /// Outward axis of the face: `+x`, `-x`, `+y`, `-y`.
    pub normal: String,
    /// Texture size in pixels, the space of `openings_px` (needed when there are any).
    #[serde(default)]
    pub texture_px: Option<[f32; 2]>,
    /// Recognized openings as `[x0, y0, x1, y1]` texture pixels (y down).
    #[serde(default)]
    pub openings_px: Vec<[f32; 4]>,
    /// Openings placed by descriptor: doorways, windows.
    #[serde(default, alias = "doors")]
    pub placed: Vec<PlacedOpening>,
    /// Axis-aligned brushes the openings go through (the face's brush, its backing).
    pub cut_brushes: Vec<Bounds>,
    /// Other materials whose faces inside the cut brushes also get the openings.
    #[serde(default)]
    pub cut_materials: Vec<String>,
    /// Glass descriptor filling every recognized opening (`openings_px`).
    #[serde(default)]
    pub glass: Option<String>,
}

/// An `Opening` descriptor placed on a facade: `at` is the centre along the first tangent axis
/// and the sill along the second (for a wall facing x or y: horizontal centre, bottom height).
#[derive(Clone, Debug, Deserialize)]
pub struct PlacedOpening {
    pub opening: String,
    pub at: [f32; 2],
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

/// A stairs or ladder descriptor placed on a storey: its foot (world coordinates, at floor
/// height; a ladder's against the wall) and the yaw it climbs toward or faces, a multiple of
/// 90. It climbs to the next storey's floor.
#[derive(Clone, Debug, Deserialize)]
pub struct PlacedLink {
    pub link: String,
    pub origin: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
}
