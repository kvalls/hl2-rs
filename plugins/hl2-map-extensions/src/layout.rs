//! The building tree of a map file: buildings hold facades and storeys, storeys hold rooms, and
//! a room holds its floor, ceiling, walls and links; surfaces hold openings and fixtures.
//!
//! Coordinates are hybrid: room footprints, storey heights and a facade's corner are world units,
//! and everything on a wall, floor or ceiling is relative to it (`x`, `y`). On a wall they start at
//! its bottom left corner as seen from in front of it: a facade from the street, a room's wall from
//! inside. On a floor or ceiling they start at the room's min corner. A `style` cascades from the
//! room kit through the building, storey and room, and a surface's own `panel` or `thickness`
//! overrides it. Unknown keys are errors, so a misspelt or outdated field is named instead of
//! ignored.

use serde::Deserialize;

/// A house: the facades cut into the map's building and the storeys of rooms behind them, built
/// from one room kit (walls, reveals, default floor and ceiling, slabs).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    #[serde(rename = "building_id")]
    pub id: String,
    pub kit: String,
    /// The map, or its 3D skybox with everything still.
    #[serde(default, rename = "in")]
    pub(crate) space: crate::miniature::Space,
    /// Map x, y and yaw of the building's local coordinate system.
    #[serde(default)]
    pub pose: Option<[f32; 3]>,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub facades: Vec<Facade>,
    #[serde(default)]
    pub storeys: Vec<Storey>,
}

/// A part of the map's own outer wall: its new surface, if any, and every door and window in it.
/// The openings go through whatever the map has between its face and the rooms behind.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facade {
    #[serde(rename = "facade_id")]
    pub id: String,
    /// Its bottom left corner as seen from the street, in world units.
    pub corner: [f32; 3],
    /// Its front if it is not flat: [distance right from corner, inset] at each bend, straight
    /// between them. It may bend out, in or both ways.
    #[serde(default)]
    pub profile: Vec<[f32; 2]>,
    /// The room its front is a wall of, seen from in there: `room_id`, or `building_id/room_id`.
    /// Its front follows that room's outline.
    pub profile_of: Option<String>,
    /// The way it faces, as a yaw: 0 is +x, 90 is +y. Only multiples of 90 can be built.
    pub facing: f32,
    pub width: f32,
    pub height: f32,
    /// How far behind its face the rooms it opens into start: that side of them follows it. A
    /// room with an outline stays where its corners are.
    #[serde(default = "default_facade_thickness")]
    pub thickness: f32,
    /// The map's own material stays if unset.
    pub repaint: Option<Repaint>,
    #[serde(default)]
    pub openings: Vec<WallOpening>,
}

/// How thick a facade's wall is if the file does not say.
pub const FACADE_THICKNESS: f32 = 16.;

fn default_facade_thickness() -> f32 {
    FACADE_THICKNESS
}

/// A panel painted over a facade, around its openings, from `y` up.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repaint {
    pub panel: String,
    #[serde(default)]
    pub y: f32,
}

/// Panels and wall thickness the level below inherits; unset ones come from the level above.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    pub walls: Option<String>,
    pub floor: Option<String>,
    pub ceiling: Option<String>,
    /// Wall slab thickness (the wall panel's own if unset). Floor and ceiling slabs keep the
    /// kit's, since a room's floor and the ceiling under it share one.
    pub thickness: Option<f32>,
}

impl Style {
    /// This style over `below`: its set fields win.
    pub fn over(&self, below: &Style) -> Style {
        Style {
            walls: self.walls.clone().or_else(|| below.walls.clone()),
            floor: self.floor.clone().or_else(|| below.floor.clone()),
            ceiling: self.ceiling.clone().or_else(|| below.ceiling.clone()),
            thickness: self.thickness.or(below.thickness),
        }
    }
}

/// One storey from its floor to its ceiling height (`z`); the gap to the next storey's floor is
/// the slab between them. Without a `storey_id`, paths name it by its index.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Storey {
    #[serde(rename = "storey_id")]
    pub id: Option<String>,
    pub z: [f32; 2],
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub rooms: Vec<Room>,
}

/// A room: its footprint (world `[x, y]`), its surfaces and the stairs or ladders standing in it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    #[serde(rename = "room_id")]
    pub id: String,
    #[serde(default)]
    pub partitions: Vec<crate::partitions::Partition>,
    /// Counterclockwise footprint, which may bend both ways, in the same coordinates as min and max.
    #[serde(default)]
    pub outline: Vec<[f32; 2]>,
    pub min: [f32; 2],
    pub max: [f32; 2],
    #[serde(default)]
    pub style: Style,
    pub floor: Option<Surface>,
    pub ceiling: Option<Surface>,
    /// The four walls, by the side of the footprint they stand on; an unset one is built from
    /// the style.
    pub wall_min_x: Option<Wall>,
    pub wall_max_x: Option<Wall>,
    pub wall_min_y: Option<Wall>,
    pub wall_max_y: Option<Wall>,
    #[serde(default)]
    pub links: Vec<Link>,
}

/// A floor or ceiling: its panel (the style's if unset) and fixtures.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub panel: Option<String>,
    /// Where it stands off the room's box if it curves: [distance from min `along`, distance into
    /// the room] pairs.
    #[serde(default)]
    pub profile: Vec<[f32; 2]>,
    /// The axis its profile goes along, `x` (the default) or `y`.
    pub along: Option<String>,
    #[serde(default)]
    pub fixtures: Vec<Fixture>,
}

/// The wall sides (their outward axis) in the order rooms list them, with their keys.
pub const SIDES: [&str; 4] = ["-x", "+x", "-y", "+y"];
pub const WALL_KEYS: [&str; 4] = ["wall_min_x", "wall_max_x", "wall_min_y", "wall_max_y"];

impl Room {
    /// The set walls with their side and key, in [`SIDES`] order.
    pub fn walls(&self) -> impl Iterator<Item = (&'static str, &'static str, &Wall)> {
        let walls = [
            &self.wall_min_x,
            &self.wall_max_x,
            &self.wall_min_y,
            &self.wall_max_y,
        ];
        SIDES
            .into_iter()
            .zip(WALL_KEYS)
            .zip(walls)
            .filter_map(|((side, key), wall)| Some((side, key, wall.as_ref()?)))
    }
    pub fn wall(&self, side: &str) -> Option<&Wall> {
        self.walls().find(|(s, _, _)| *s == side).map(|(_, _, w)| w)
    }
}

/// A wall: its panel and thickness (the style's if unset), its openings and fixtures.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    pub panel: Option<String>,
    /// Of a wall that curves with height: [height over the floor, distance into the room] pairs.
    #[serde(default)]
    pub profile: Vec<[f32; 2]>,
    pub thickness: Option<f32>,
    #[serde(default)]
    pub openings: Vec<WallOpening>,
    #[serde(default)]
    pub fixtures: Vec<Fixture>,
}

/// A door or window in a wall: a `window` or an `opening` descriptor, or a `glass` or `leaf` one
/// with the `width` and `height` to fill. `x` and `y` are its bottom left corner, and `to` the room behind the wall:
/// the one across a room's wall (its entities face the room that lists it), or the one a facade's
/// opening leads into.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallOpening {
    pub handle: Option<crate::handles::Handle>,
    pub opening: String,
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    /// Its size, the hole's: the descriptor's if unset. What is built to size (glass, a leaf and its
    /// frame) follows it; a model cannot, so an opening with one keeps the descriptor's.
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// How deep in the wall the middle of the door or window stands, from the face it is listed on;
    /// halfway through what is there of it if unset. A fixed window follows the wall, and its
    /// depth is from the wall itself.
    pub depth: Option<f32>,
    pub to: Option<String>,
    /// How far its turning leaf opens, in degrees, and the edge it turns about, as seen from where
    /// it is listed (the descriptor's if unset).
    pub turn: Option<f32>,
    pub hinge: Option<crate::format::Hinge>,
    /// Which way its turning leaf opens (the descriptor's if unset).
    pub opens: Option<crate::format::Opens>,
    /// The `glass` descriptor of a window's panes and how far its texture is turned, in degrees
    /// clockwise as seen from where it is listed: for every pane that names none of its own.
    pub glass: Option<String>,
    pub angle: Option<f32>,
    /// The panes in a door's leaf, instead of the descriptor's.
    pub windows: Option<Vec<crate::format::Pane>>,
    /// Which way its sliding leaf opens, as seen from where it is listed (the descriptor's if
    /// unset).
    pub slide: Option<crate::format::Slide>,
    /// Over that of each model that stands in it.
    #[serde(default)]
    pub look: crate::looks::ModelLook,
    /// Stairs along the outside of a facade up to it.
    pub stairs: Option<Stairs>,
}

/// Stairs from the foot of a facade up to the bottom edge of an opening in it, along the
/// wall; the top one is the landing, centred on the opening.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stairs {
    #[serde(default)]
    pub style: StairStyle,
    /// The end they start at, as seen from the street.
    #[serde(default)]
    pub from: crate::format::Hand,
    /// How far they stand out from the wall.
    #[serde(default = "default_stairs_width")]
    pub width: f32,
    /// How many there are with the landing; as many as it takes for none to be higher than
    /// `height`, if unset.
    pub steps: Option<u32>,
    #[serde(default = "default_step_height")]
    pub height: f32,
    /// How deep each step is, and how long the landing.
    #[serde(default = "default_step_depth")]
    pub depth: f32,
    #[serde(default = "default_landing")]
    pub landing: f32,
    /// How thick a hollow step is.
    #[serde(default = "default_step_thickness")]
    pub thickness: f32,
    /// The materials of the sides, the upright faces and the ones walked on.
    #[serde(with = "hl2_map_edit::material")]
    pub side: String,
    #[serde(with = "hl2_map_edit::material")]
    pub riser: String,
    #[serde(with = "hl2_map_edit::material")]
    pub tread: String,
}

/// How each step is built: solid down to the ground, or a slab that sticks out of the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StairStyle {
    #[default]
    Solid,
    Hollow,
}

// Steps as the map makers build them in the station (d1_trainstation_02): 8 up, 12 deep, 2 thick.
pub(crate) fn default_step_thickness() -> f32 {
    2.
}
fn default_stairs_width() -> f32 {
    48.
}
fn default_step_height() -> f32 {
    8.
}
fn default_step_depth() -> f32 {
    12.
}
fn default_landing() -> f32 {
    64.
}

/// A `Fixture` descriptor on a surface, its middle at `x`, `y`; the surface's centre if unset.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub fixture: String,
    pub x: Option<f32>,
    pub y: Option<f32>,
    /// The circuit that switches this lamp, in place of its descriptor's.
    #[serde(default)]
    pub circuit: Option<String>,
    /// Its unlit model, in place of its descriptor's.
    #[serde(default)]
    pub off: Option<String>,
    /// The damage that breaks it, in place of its descriptor's; 0 for a lamp that cannot.
    #[serde(default)]
    pub health: Option<u32>,
    /// Over those of its descriptor, effect by effect.
    #[serde(default)]
    pub effects: crate::effects::Effects,
    /// Makes it a switch, or changes some of its descriptor's settings.
    #[serde(default)]
    pub switch: Option<crate::switches::Switch>,
    /// The circuits that a switch is for, in place of its descriptor's.
    #[serde(default)]
    pub controls: Option<Vec<String>>,
    /// What its seats' hints are called: `<seat_name>_seat<n>`.
    #[serde(default)]
    pub seat_name: Option<String>,
    /// The hint group of the characters that sit there by themselves, in place of the
    /// building's `<building_id>_seats`.
    #[serde(default)]
    pub seat_group: Option<String>,
    /// Over that of its descriptor, key by key.
    #[serde(default)]
    pub look: crate::looks::ModelLook,
    /// Over its descriptor's `off_look`, key by key.
    #[serde(default)]
    pub off_look: crate::looks::ModelLook,
}

/// A stairs or ladder descriptor standing in the room: its foot at `x`, `y` from the room's min corner
/// (a ladder's against the wall behind it) and the yaw it climbs toward or faces, a multiple of
/// 90. It climbs to the next storey's floor.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    #[serde(rename = "link_id")]
    pub id: Option<String>,
    pub link: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub yaw: f32,
    /// Of stairs only: solid if unset, and how thick a hollow step is.
    pub style: Option<StairStyle>,
    pub thickness: Option<f32>,
    /// Of hollow stairs: how wide the slanted plank is that carries each end of the steps not
    /// at a wall; none if unset.
    pub beam: Option<f32>,
}
