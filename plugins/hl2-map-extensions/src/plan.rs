//! A building in world terms, as the builders use it: the layout tree lowered (`lower`), with
//! each room's panels resolved through the style cascade and every opening, fixture and link
//! placed in world coordinates.

use crate::contents::Contents;
use crate::format::{Hinge, Slide};
use crate::geometry::{Facing, Rect};
use crate::wall::sides::{Hole, Line, Wall};
use glam::Vec2;

pub struct Building {
    pub id: String,
    pub kit: String,
    pub facades: Vec<Facade>,
    pub storeys: Vec<Storey>,
}

/// A part of the map's outer wall, with its openings.
pub struct Facade {
    pub id: String,
    /// `building/facades/id`.
    pub path: String,
    pub facing: Facing,
    /// The plane of its face, and that of the rooms' walls behind its openings.
    pub face: f32,
    pub inner: f32,
    /// Its sides as they are, and how far they go.
    pub wall: Wall,
    pub area: Rect,
    /// The panel painted over it, and where (along it, up).
    pub repaint: Option<(String, Rect)>,
    pub placed: Vec<PlacedOpening>,
    /// The stairs up to its openings.
    pub stairs: Vec<crate::steps::Flight>,
}

/// One storey: its floor and ceiling heights, its rooms, the openings between them, and the
/// stairs and ladders up to the next storey.
pub struct Storey {
    /// `building/storey`, the start of its rooms' paths.
    pub path: String,
    pub floor: f32,
    pub ceiling: f32,
    pub rooms: Vec<Room>,
    pub doors: Vec<InteriorDoor>,
    pub links: Vec<PlacedLink>,
}

/// A room's footprint `[x, y]`, panels and fixtures.
pub struct Room {
    pub lining: crate::profile::Lining,
    pub outline: Vec<glam::Vec2>,
    pub partitions: Vec<crate::partitions::Partition>,
    pub id: String,
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub panels: Panels,
    pub fixtures: Vec<RoomFixture>,
}

/// A room's panel ids: floor, ceiling, and each wall with its slab thickness, by
/// `layout::WALL_KEYS` order (min x, max x, min y, max y).
pub struct Panels {
    pub floor: String,
    pub ceiling: String,
    pub walls: [(String, f32); 4],
}

impl Panels {
    /// The wall on side `axis` (0 or 1), at the room's min (`low`) or max.
    pub fn wall(&self, axis: usize, low: bool) -> &(String, f32) {
        &self.walls[axis * 2 + usize::from(!low)]
    }
}

/// An opening between two rooms of a storey that face each other across one wall
/// gap. Its entities face the first room.
pub struct InteriorDoor {
    /// Its path in the layout tree, for the brushes it makes.
    pub path: String,
    pub rooms: [String; 2],
    pub outward: Facing,
    pub placed: PlacedOpening,
}

impl InteriorDoor {
    /// What it opens of the map: what is between the two rooms, and where the walls bend or it
    /// has an arch, a little of both rooms too.
    pub fn volume(&self) -> Option<modkit_core::Brush> {
        let (wall, hole) = (&self.placed.wall, self.placed.hole());
        if wall.is_flat() {
            let gap = self.gap();
            return (!gap.is_empty()).then(|| gap.brush(1));
        }
        let (face, _) = wall.reach(hole.rect);
        wall.volume(hole, face)
    }

    /// The box between two flat walls.
    pub fn gap(&self) -> crate::geometry::Aabb {
        let (wall, rect) = (&self.placed.wall, self.placed.hole().rect);
        crate::compose::prism(wall.facing, wall.reach(rect), rect)
    }
}

/// What stands in an opening placed in a wall: `at` is the centre along the first tangent axis
/// and the sill along the second (for a wall facing x or y: horizontal centre, bottom height).
#[derive(Clone, Debug)]
pub struct PlacedOpening {
    pub opening: Contents,
    pub at: [f32; 2],
    pub choices: Choices,
    /// The room behind it, if it is in a facade.
    pub to: Option<String>,
    /// The wall it goes through.
    pub wall: Wall,
    /// Where the middle of what stands in it is across the wall.
    pub middle: Line,
}

impl PlacedOpening {
    /// The hole it stands in.
    pub fn hole(&self) -> Hole {
        let (width, height) = (self.opening.width, self.opening.height);
        let min = Vec2::new(self.at[0] - width / 2., self.at[1]);
        Hole {
            rect: Rect {
                min,
                max: min + Vec2::new(width, height),
            },
            rise: self.opening.rise,
        }
    }
}

/// What the file may settle for one opening.
#[derive(Clone, Debug, Default)]
pub struct Choices {
    /// Which way its leaf slides, or how far it turns in degrees and about which edge, if not as
    /// the descriptor says.
    pub slide: Option<Slide>,
    pub turn: Option<f32>,
    pub hinge: Option<Hinge>,
    pub opens: Option<crate::format::Opens>,
}

/// A stairs or ladder descriptor: its foot (world coordinates, at floor height; a ladder's
/// against the wall) and the yaw it climbs toward or faces.
pub struct PlacedLink {
    pub ladder: bool,
    /// Its path in the layout tree, for the brushes it makes.
    pub path: String,
    pub link: String,
    pub origin: [f32; 3],
    pub yaw: f32,
    /// How thick the steps of hollow stairs are; none for solid ones.
    pub hollow: Option<f32>,
    /// How wide the planks at their open ends are, 0 for none.
    pub beam: f32,
}

/// A fixture on one surface of a room: `ceiling`, `floor`, or the wall on side `-x`, `+x`,
/// `-y`, `+y`. `at` is measured from the room's min corner along the surface's tangent axes;
/// the surface's centre if unset.
pub struct RoomFixture {
    pub fixture: String,
    pub surface: String,
    pub at: Option<[f32; 2]>,
    /// How far into the room its surface stands there, off the room's box.
    pub inset: f32,
    /// The circuit it is in and the model it shows when it is off or broken.
    pub circuit: Option<String>,
    pub off: Option<String>,
    pub off_look: crate::looks::ModelLook,
    /// The damage that breaks it, if it can.
    pub health: Option<u32>,
    pub effects: crate::effects::Effects,
    pub switch: Option<crate::switches::Placed>,
    /// Of its descriptor under that of its entry, over those of its models.
    pub look: crate::looks::ModelLook,
    /// Of its entry in the map file, for errors.
    pub seats: crate::seats::Named,
    pub path: String,
}
