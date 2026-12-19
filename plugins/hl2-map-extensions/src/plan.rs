//! A building in world terms, as the builders use it: the layout tree lowered (`lower`), with
//! each room's panels resolved through the style cascade and every opening, fixture and link
//! placed in world coordinates.

use crate::format::{Facade, Slide};

pub struct Building {
    pub id: String,
    pub kit: String,
    /// Each with the room openings bound to it (`Facade::placed`).
    pub facades: Vec<Facade>,
    pub storeys: Vec<Storey>,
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

/// An `Opening` descriptor between two rooms of a storey that face each other across one wall
/// gap: `at` is the opening's centre along that wall (a world coordinate), `sill` its bottom
/// above the floor. Its entities face the first room.
pub struct InteriorDoor {
    /// Its path in the layout tree, for the brushes it makes.
    pub path: String,
    pub opening: String,
    pub rooms: [String; 2],
    pub at: f32,
    pub sill: f32,
    pub slide: Option<Slide>,
}

/// An `Opening` descriptor placed on a facade: `at` is the centre along the first tangent axis
/// and the sill along the second (for a wall facing x or y: horizontal centre, bottom height).
#[derive(Clone, Debug)]
pub struct PlacedOpening {
    pub opening: String,
    pub at: [f32; 2],
    /// Which way its leaf slides, if not the descriptor's.
    pub slide: Option<Slide>,
}

/// A stairs or ladder descriptor: its foot (world coordinates, at floor height; a ladder's
/// against the wall) and the yaw it climbs toward or faces.
pub struct PlacedLink {
    /// Its path in the layout tree, for the brushes it makes.
    pub path: String,
    pub link: String,
    pub origin: [f32; 3],
    pub yaw: f32,
}

/// A fixture on one surface of a room: `ceiling`, `floor`, or the wall on side `-x`, `+x`,
/// `-y`, `+y`. `at` is measured from the room's min corner along the surface's tangent axes;
/// the surface's centre if unset.
pub struct RoomFixture {
    pub fixture: String,
    pub surface: String,
    pub at: Option<[f32; 2]>,
}
