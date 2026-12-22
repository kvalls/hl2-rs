//! The line of a room's wall on one side: its outline there, which may bend, for the openings
//! that go through it.

use super::{behind_facades, room_named};
use crate::geometry::{Facing, Rect};
use crate::layout::{Building, Room};
use crate::wall::sides::Line;
use glam::Vec2;

/// A piece of wall belongs to the side it looks at at least this much: the cosine of the angle
/// between them.
const FACES: f32 = 0.2;

/// A place this near to the end of a wall is on it: turning a building moves it a hair.
const NEAR: f32 = 0.01;

/// How far along its side a wall goes, and up.
pub(super) type Reach = Rect;

/// A room's corners, counterclockwise.
pub(super) fn corners(room: &Room) -> Vec<Vec2> {
    if !room.outline.is_empty() {
        return room.outline.iter().copied().map(Vec2::from).collect();
    }
    let (min, max) = (Vec2::from(room.min), Vec2::from(room.max));
    vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)]
}

/// The wall on the side `out` of a convex footprint, as far as it is not turned away from it.
pub(super) fn wall(corners: &[Vec2], out: Facing) -> Result<(Line, Reach), String> {
    let along = 1 - out.axis;
    let edges = corners.iter().zip(corners.iter().cycle().skip(1));
    let facing = edges.filter(|&(&a, &b)| {
        let outward = -(b - a).normalize_or_zero().perp();
        outward[out.axis] * out.sign > FACES
    });
    let mut points: Vec<Vec2> = facing
        .flat_map(|(&a, &b)| [a, b])
        .map(|p| Vec2::new(p[along], p[out.axis]))
        .collect();
    points.sort_by(|a, b| a.x.total_cmp(&b.x));
    points.dedup();
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Err("there is no wall on that side".to_owned());
    };
    let reach = Rect {
        min: Vec2::new(first.x, f32::NEG_INFINITY),
        max: Vec2::new(last.x, f32::INFINITY),
    };
    Ok((Line::through(0, points)?, reach))
}

/// The line of a room's wall on the side `out` for an opening over `rect` of it, a plane if the
/// opening keeps to the straight side in the room's furthest plane; and all of that wall's.
pub(super) fn behind(room: &Room, out: Facing, rect: Rect) -> Result<[Line; 2], String> {
    let plane = match out.sign > 0. {
        true => room.max[out.axis],
        false => room.min[out.axis],
    };
    let outline: Vec<Vec2> = room.outline.iter().copied().map(Vec2::from).collect();
    let mut flat = rect;
    let straight = crate::building::outline::span(&outline, out, plane, &mut flat);
    let (all, reach) = wall(&corners(room), out)?;
    if straight && flat.min.x <= rect.min.x && rect.max.x <= flat.max.x {
        return Ok([Line::flat(plane), all]);
    }
    within(rect, reach, &room.id)?;
    Ok([all.clone(), all])
}

/// An opening stands in that wall whole.
pub(super) fn within(rect: Rect, reach: Reach, room: &str) -> Result<(), String> {
    if rect.min.y < reach.min.y - NEAR || rect.max.y > reach.max.y + NEAR {
        return Err(format!(
            "it reaches past the floor or the ceiling of {room}"
        ));
    }
    if rect.min.x < reach.min.x - NEAR || rect.max.x > reach.max.x + NEAR {
        return Err(format!(
            "it reaches past the wall of {room} on that side, {} to {} along it",
            reach.min.x, reach.max.x
        ));
    }
    Ok(())
}

/// The front of a facade that is the wall of a room of a building listed before its own, as it
/// is from in there: `facing` looks into that room.
pub(super) fn seen_from(
    name: &str,
    facing: Facing,
    (own, before, after): (&Building, &[Building], &[Building]),
) -> Result<(Line, Reach), String> {
    let (house, id) = match name.split_once('/') {
        Some((house, id)) => (Some(house), id),
        None => (None, name),
    };
    let find = |all: &[Building]| -> Vec<usize> {
        let named = |b: &Building| house.is_none_or(|h| h == b.id) && room_named(id, b).is_some();
        (0..all.len()).filter(|&n| named(&all[n])).collect()
    };
    let found = find(before);
    let &[n] = &found[..] else {
        return Err(match (found.len(), find(after).is_empty()) {
            (0, true) => format!("profile_of: unknown room {name}"),
            (0, false) => format!(
                "profile_of: {name} has to be in a building listed before {}, or it closes the opening again",
                own.id
            ),
            _ => format!(
                "profile_of: several buildings have a room {name}: name it building_id/room_id"
            ),
        });
    };
    // Its own facades may have moved the room.
    let built = behind_facades(&before[n])?;
    let (storey, room) = room_named(id, &built).expect("found above");
    let [from, to] = [built.pose, own.pose].map(|p| p.unwrap_or_default());
    let turn = |[_, _, yaw]: [f32; 3]| Vec2::from_angle(yaw.to_radians());
    let place = |[x, y, _]: [f32; 3]| Vec2::new(x, y);
    let here = corners(room).into_iter().map(|p| {
        let world = turn(from).rotate(p) + place(from);
        turn([0., 0., -to[2]]).rotate(world - place(to))
    });
    let out = Facing {
        axis: facing.axis,
        sign: -facing.sign,
    };
    let (line, mut reach) = wall(&here.collect::<Vec<_>>(), out)?;
    (reach.min.y, reach.max.y) = (storey.z[0], storey.z[1]);
    Ok((line, reach))
}
