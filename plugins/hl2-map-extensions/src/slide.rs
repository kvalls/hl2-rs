//! Where a sliding leaf ends up once open: inside the walls of its building, never in a room or
//! across another opening of the same wall, on its own storey or the next ones.

use crate::Catalog;
use crate::contents::Contents;
use crate::format::{Motion, Slide};
use crate::geometry::{Facing, Rect};
use crate::layout::{Building, Room, Storey, WallOpening};
use crate::lower::{MAX_GAP, room_named, street, wall_seen};
use crate::wall::Front;
use glam::Vec2;

/// An opening in its building: its storey, the room it is in the wall of, and the rectangle it
/// takes there (along the wall, up), in world units.
struct Hole<'a> {
    storey: &'a Storey,
    room: &'a Room,
    /// The way out of the room through it.
    facing: Facing,
    /// Its wall as seen from where it is listed, a room or the street.
    seen: Front,
    street: bool,
    kit: Contents,
    listed: &'a WallOpening,
    rect: Rect,
    path: String,
}

impl Hole<'_> {
    /// The plane of the wall's face in the room.
    fn plane(&self) -> f32 {
        match self.facing.sign > 0. {
            true => self.room.max[self.facing.axis],
            false => self.room.min[self.facing.axis],
        }
    }
    /// Whether two openings go through the same wall, listed from either side of it.
    fn shares_wall(&self, other: &Hole) -> bool {
        let out = (other.plane() - self.plane()) * self.facing.sign;
        let across = other.facing.sign != self.facing.sign;
        // Two round rooms side by side may each reach past the furthest place of the other.
        let round = |h: &Hole| !h.room.outline.is_empty();
        let past = across && !std::ptr::eq(self.room, other.room) && (round(self) || round(other));
        let near = if past { -MAX_GAP } else { -0.5 };
        let far = if across { MAX_GAP } else { 0.5 };
        other.facing.axis == self.facing.axis && (near..=far).contains(&out)
    }
}

/// Every sliding leaf of the building has a place in the walls to slide to, and no other
/// opening names a direction. Errors name the opening's path.
pub(crate) fn check(building: &Building, catalog: &Catalog) -> Result<(), String> {
    let holes = holes(building, catalog);
    for hole in &holes {
        let kit = hole.kit.leaf.as_ref();
        let turns = turns(hole, kit.map(|k| k.motion));
        turns.map_err(|e| format!("{}: {e}", hole.path))?;
        match kit.map(|k| k.motion) {
            Some(Motion::Slide(own)) => {
                let slide = hole.listed.slide.unwrap_or(own);
                let parked = parked(hole.rect, hole.seen.facing, slide);
                fits(hole, parked, building, &holes)
            }
            _ if hole.listed.slide.is_some() => {
                Err(format!("{} has no leaf that slides", hole.listed.opening))
            }
            _ => Ok(()),
        }
        .map_err(|e| format!("{}: {e}", hole.path))?;
    }
    Ok(())
}

/// Only a leaf that turns takes a hinge, an angle and a way; past a right angle it would stand
/// in the wall.
fn turns(hole: &Hole, motion: Option<Motion>) -> Result<(), String> {
    let listed = hole.listed;
    if listed.turn.is_none() && listed.hinge.is_none() && listed.opens.is_none() {
        return Ok(());
    }
    match (listed.turn, motion) {
        (Some(degrees), Some(Motion::Turn(_))) => check_angle(degrees),
        (_, Some(Motion::Turn(_))) => Ok(()),
        _ => Err(format!("{} has no leaf that turns", listed.opening)),
    }
}

pub(crate) fn check_angle(degrees: f32) -> Result<(), String> {
    if degrees > 0. && degrees <= 90. {
        Ok(())
    } else {
        Err(format!("turn {degrees}: it opens by up to 90 degrees"))
    }
}

fn holes<'a>(building: &'a Building, catalog: &Catalog) -> Vec<Hole<'a>> {
    let mut holes = Vec::new();
    let mut add = |(storey, room, facing), (seen, street): (Front, bool), listed, path: String| {
        if let Ok(kit) = crate::contents::of(listed, catalog, seen.facing.right()) {
            let size = Vec2::new(kit.width, kit.height);
            let rect = seen.rect([listed.x, listed.y], size);
            holes.push(Hole {
                storey,
                room,
                facing,
                seen,
                street,
                kit,
                listed,
                rect,
                path,
            });
        }
    };
    for facade in &building.facades {
        for (n, opening) in facade.openings.iter().enumerate() {
            let to = opening.to.as_deref().and_then(|t| room_named(t, building));
            if let (Ok(seen), Some((storey, room))) = (street(facade), to) {
                let path = format!("{}/facades/{}/openings/{n}", building.id, facade.id);
                add((storey, room, seen.facing), (seen, true), opening, path);
            }
        }
    }
    for (s, storey) in building.storeys.iter().enumerate() {
        let id = storey.id.clone().unwrap_or_else(|| s.to_string());
        for room in &storey.rooms {
            for (side, key, wall) in room.walls() {
                let facing = Facing::parse(side).expect("a wall side");
                let seen = wall_seen(room, side, storey.z[0]);
                for (n, opening) in wall.openings.iter().enumerate() {
                    let path = format!("{}/{id}/{}/{key}/openings/{n}", building.id, room.id);
                    add((storey, room, facing), (seen, false), opening, path);
                }
            }
        }
    }
    holes
}

/// The rectangle of an open leaf: its opening's, `rect` of a wall that faces `facing`, one size
/// further.
pub(crate) fn parked(rect: Rect, facing: Facing, slide: Slide) -> Rect {
    let size = rect.max - rect.min;
    let left = Vec2::new(-facing.right(), 0.);
    let by = size
        * match slide {
            Slide::Up => Vec2::Y,
            Slide::Down => Vec2::NEG_Y,
            Slide::Left => left,
            Slide::Right => -left,
        };
    Rect {
        min: rect.min + by,
        max: rect.max + by,
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.min.cmplt(b.max).all() && b.min.cmplt(a.max).all()
}

fn fits(hole: &Hole, parked: Rect, building: &Building, holes: &[Hole]) -> Result<(), String> {
    let (axis, along) = (hole.facing.axis, 1 - hole.facing.axis);
    let (from, to) = (hole.room.min[along], hole.room.max[along]);
    if !hole.street && (parked.min.x < from || parked.max.x > to) {
        return Err(format!(
            "its leaf slides out of the {}-unit wall",
            to - from
        ));
    }
    let others = holes.iter().filter(|h| !std::ptr::eq(*h, hole));
    for other in others {
        if hole.shares_wall(other) && overlap(parked, other.rect) {
            return Err(format!("its leaf slides into {}", other.path));
        }
    }
    let depth = hole.plane() + 0.5 * hole.facing.sign;
    let others = building.storeys.iter();
    for storey in others.filter(|s| !std::ptr::eq(*s, hole.storey)) {
        for room in &storey.rooms {
            let inside = Rect {
                min: Vec2::new(room.min[along], storey.z[0]),
                max: Vec2::new(room.max[along], storey.z[1]),
            };
            if room.min[axis] < depth && depth < room.max[axis] && overlap(parked, inside) {
                return Err(format!("its leaf slides into the room {}", room.id));
            }
        }
    }
    Ok(())
}
