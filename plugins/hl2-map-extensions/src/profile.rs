//! Floors, ceilings and walls that curve: each a line that stands off the room's box into the
//! room, by [distance along, distance in] pairs, straight between them and flat past the ends.

use crate::geometry::{Facing, Rect};
use crate::layout::{Room, SIDES};
use crate::wall::sides::Line;
use glam::Vec2;

/// A room's surfaces that are not flat, in world units. Walls are in `SIDES` order.
#[derive(Clone, Debug, Default)]
pub struct Lining {
    pub floor: Option<Line>,
    pub ceiling: Option<Line>,
    pub walls: [Option<Line>; 4],
}

/// The line of `samples` over `long` units from `start`, into the room from `plane` the way of
/// `sign`.
fn line(
    samples: &[[f32; 2]],
    (start, long, most): (f32, f32, f32),
    (run, plane, sign): (usize, f32, f32),
) -> Result<Line, String> {
    let ordered = samples.windows(2).all(|p| p[1][0] > p[0][0]);
    let within = samples
        .iter()
        .all(|&[x, d]| (0. ..=long).contains(&x) && (0. ..=most).contains(&d));
    if samples.len() < 2 || !ordered || !within {
        return Err(format!(
            "profile: at least two [along, in] pairs, along going up from 0 to {long}, in from 0 to {most}"
        ));
    }
    let (first, last) = (samples[0], samples[samples.len() - 1]);
    let ends = [(0., first[1]), (long, last[1])];
    let mut points: Vec<Vec2> = samples
        .iter()
        .map(|&[x, d]| Vec2::new(start + x, plane + sign * d))
        .collect();
    if first[0] > 0. {
        points.insert(0, Vec2::new(start + ends[0].0, plane + sign * ends[0].1));
    }
    if last[0] < long {
        points.push(Vec2::new(start + ends[1].0, plane + sign * ends[1].1));
    }
    Line::through(run, points)
}

/// The line of a room's wall on `side` if it curves with height.
pub(crate) fn wall(
    room: &Room,
    side: usize,
    [floor, top]: [f32; 2],
) -> Result<Option<Line>, String> {
    let Some(wall) = room.wall(SIDES[side]).filter(|w| !w.profile.is_empty()) else {
        return Ok(None);
    };
    if !room.outline.is_empty() {
        return Err("profile: a wall of a room with an outline cannot curve with height".into());
    }
    let out = Facing::parse(SIDES[side]).expect("a wall side");
    let plane = match out.sign > 0. {
        true => room.max[out.axis],
        false => room.min[out.axis],
    };
    let most = (room.max[out.axis] - room.min[out.axis]) / 2.;
    line(
        &wall.profile,
        (floor, top - floor, most),
        (1, plane, -out.sign),
    )
    .map(Some)
}

/// A room's lines, checked: a floor can be walked, and floor and ceiling stay apart.
pub(crate) fn lining(room: &Room, z: [f32; 2]) -> Result<Lining, String> {
    let height = z[1] - z[0];
    let flat = |surface: &Option<crate::layout::Surface>, plane: f32, sign: f32| {
        let Some(s) = surface.as_ref().filter(|s| !s.profile.is_empty()) else {
            return Ok::<_, String>((None, 0.));
        };
        let run = match s.along.as_deref() {
            None | Some("x") => 0,
            Some("y") => 1,
            Some(other) => return Err(format!("along {other}: x or y")),
        };
        let long = room.max[run] - room.min[run];
        let steep = s
            .profile
            .windows(2)
            .any(|p| (p[1][1] - p[0][1]).abs() > p[1][0] - p[0][0]);
        if sign > 0. && steep {
            return Err("profile: a floor steeper than 45 degrees cannot be walked".into());
        }
        let most = s.profile.iter().fold(0f32, |m, p| m.max(p[1]));
        let made = line(
            &s.profile,
            (room.min[run], long, height),
            (run, plane, sign),
        )?;
        Ok((Some(made), most))
    };
    let (floor, up) = flat(&room.floor, z[0], 1.).map_err(|e| format!("floor: {e}"))?;
    let (ceiling, down) = flat(&room.ceiling, z[1], -1.).map_err(|e| format!("ceiling: {e}"))?;
    if up + down >= height {
        return Err("floor and ceiling profiles meet".into());
    }
    let mut walls: [Option<Line>; 4] = Default::default();
    for (side, made) in walls.iter_mut().enumerate() {
        *made =
            wall(room, side, z).map_err(|e| format!("{}: {e}", crate::layout::WALL_KEYS[side]))?;
    }
    Ok(Lining {
        floor,
        ceiling,
        walls,
    })
}

impl Lining {
    pub fn is_flat(&self) -> bool {
        self.floor.is_none() && self.ceiling.is_none() && self.walls.iter().all(Option::is_none)
    }

    /// The height of the floor at a place (x, y) on a storey whose floor is at `z`.
    pub fn floor_at(&self, at: Vec2, z: f32) -> f32 {
        self.floor.as_ref().map_or(z, |l| l.at(at))
    }

    /// An opening over `rect` of the wall `plane` across `axis` stands above the floor and under
    /// the ceiling.
    pub fn clear(&self, rect: Rect, (axis, plane): (usize, f32)) -> Result<(), String> {
        let ends = [rect.min.x, rect.max.x].map(|along| {
            let mut at = Vec2::splat(along);
            at[axis] = plane;
            at
        });
        let range = |line: &Line, sign: f32| {
            let over = (ends[0].min(ends[1]), ends[0].max(ends[1]));
            let run = line.run();
            line.furthest((over.0[run], over.1[run]), sign)
        };
        let buried = self
            .floor
            .as_ref()
            .is_some_and(|f| range(f, 1.) > rect.min.y + 0.5);
        let covered = self
            .ceiling
            .as_ref()
            .is_some_and(|c| range(c, -1.) < rect.max.y - 0.5);
        match (buried, covered) {
            (true, _) => Err("the floor rises over its sill".into()),
            (_, true) => Err("the ceiling hangs under its head".into()),
            _ => Ok(()),
        }
    }
}
