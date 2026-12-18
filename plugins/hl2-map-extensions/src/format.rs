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

/// Edits for one map, identified by `(game, map)`.
#[derive(Clone, Debug, Deserialize)]
pub struct MapExtension {
    pub game: String,
    pub map: String,
    #[serde(default)]
    pub facades: Vec<Facade>,
    #[serde(default)]
    pub rooms: Vec<Room>,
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
    /// Room the openings look into.
    pub room: Option<String>,
}

/// An `Opening` descriptor placed on a facade: `at` is the centre along the first tangent axis
/// and the sill along the second (for a wall facing x or y: horizontal centre, bottom height).
#[derive(Clone, Debug, Deserialize)]
pub struct PlacedOpening {
    pub opening: String,
    pub at: [f32; 2],
}

/// A room placed behind a facade, built from a room kit.
#[derive(Clone, Debug, Deserialize)]
pub struct Room {
    pub id: String,
    pub room: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    #[serde(default)]
    pub fixtures: Vec<RoomFixture>,
    /// Panel for the first storey's ceiling when the room has storeys above it.
    #[serde(default)]
    pub ceiling_panel: Option<String>,
    #[serde(default)]
    pub storeys: Vec<Storey>,
    #[serde(default)]
    pub links: Vec<PlacedLink>,
}

/// One storey above a room's first: its floor height (the top of the slab under it) and what
/// it holds. The first storey starts at the room's floor and keeps the room's own `fixtures`.
#[derive(Clone, Debug, Deserialize)]
pub struct Storey {
    pub floor: f32,
    /// Panel for this storey's floor (the top of the slab under it); the kit's floor if omitted.
    #[serde(default)]
    pub floor_panel: Option<String>,
    /// Panel for this storey's ceiling (the underside of the slab above it); the top storey
    /// keeps the kit's ceiling.
    #[serde(default)]
    pub ceiling_panel: Option<String>,
    #[serde(default)]
    pub fixtures: Vec<RoomFixture>,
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

/// A stairs or ladder descriptor placed in a room: its foot (world coordinates, at floor
/// height; a ladder's against the wall) and the yaw it climbs toward or faces, a multiple of
/// 90. It climbs to the next storey's floor above its foot.
#[derive(Clone, Debug, Deserialize)]
pub struct PlacedLink {
    pub link: String,
    pub origin: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
}
