//! `map_ext wall`: measures the map wall under the crosshair and the space behind it, and writes
//! a building to start from. Read-only.

use crate::compose::BLOCKS;
use crate::geometry::{Aabb, Facing, Rect, rect_minus};
use crate::layout::FACADE_THICKNESS;
use crate::wall::Front;
use glam::{Vec2, Vec3};
use hl2_map_edit::brush::{self, side_at, side_rect};
use hl2_map_edit::command::{LOOK_RANGE, facing_of, tenth};
use modkit_core::World;

/// Farthest the wall is followed from the crosshair, and the space behind it measured.
const REACH: f32 = 1024.;
const DEEP: f32 = 512.;
/// The space behind is measured every `CELL` units along and up, `STEP` deep at a time.
const CELL: f32 = 16.;
const STEP: f32 = 8.;
/// A storey, floor to ceiling, and the slab over it.
const STOREY: f32 = 128.;
/// Left around a new room.
const WALL: f32 = 8.;
/// The smallest and largest side of the room written out.
const ROOM: [f32; 2] = [64., 256.];
/// Gaps in the wall and runs of a storey that are listed.
const LISTED: usize = 8;

/// A wall of the map, from the ground up.
struct Wall {
    front: Front,
    /// The plane of its face.
    face: f32,
    size: Vec2,
    /// Where the crosshair is on it.
    aim: Vec2,
    /// Places with no wall, from its corner.
    gaps: Vec<Rect>,
}

/// What stands behind a piece of wall: how far in, and what.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Behind {
    depth: f32,
    what: &'static str,
}

/// A stretch of a storey, from `x` to `to` along the wall, with the same space behind it.
struct Run {
    x: f32,
    to: f32,
    behind: Behind,
}

/// The lines of `map_ext wall` for the wall the ray `(origin, direction)` meets.
pub(crate) fn report(world: &World, ray: (Vec3, Vec3)) -> Result<Vec<String>, String> {
    let wall = Wall::at(world, ray).map_err(|e| format!("map_ext wall: {e}"))?;
    let [w, h] = wall.size.to_array().map(tenth);
    let [x, y] = wall.aim.to_array().map(tenth);
    let mut lines = vec![format!(
        "map_ext wall: {w} wide, {h} high from the ground, facing {}; the crosshair is at x {x}, y {y}",
        wall.degrees()
    )];
    for gap in wall.gaps.iter().take(LISTED) {
        let [x, y, w, h] = [gap.min, gap.max - gap.min].map(|v| v.to_array().map(tenth))[..]
            .concat()
            .try_into()
            .expect("four numbers");
        let gap = format!("  no wall at x {x}, y {y}: {w} wide, {h} high");
        lines.push(gap);
    }
    if wall.gaps.len() > LISTED {
        lines.push(format!("  ... {} more gaps", wall.gaps.len() - LISTED));
    }
    if world.lighting.is_none() {
        lines.push("  the map does not say where its open space is: only the sky counts".into());
    }
    let space = Space::behind(world, &wall);
    let mut room = None;
    for floor in wall.storeys() {
        let runs = space.runs(&wall, floor);
        let described = runs.iter().take(LISTED).map(|run| {
            let Behind { depth, what } = run.behind;
            format!("x {} to {}: {depth} deep, then {what}", run.x, run.to)
        });
        let described: Vec<String> = described.collect();
        let more = match runs.len() > LISTED {
            true => format!("; {} more", runs.len() - LISTED),
            false => String::new(),
        };
        let top = floor + STOREY;
        lines.push(format!(
            "  behind y {floor} to {top}: {}{more}",
            described.join("; ")
        ));
        if (floor..floor + STOREY + WALL).contains(&wall.aim.y) {
            room = runs.iter().find_map(|run| wall.room(run, floor));
        }
    }
    match room {
        Some(room) => lines.extend(wall.building(&room)),
        None => lines.push(format!(
            "  no room of {} x {} fits behind the crosshair",
            ROOM[0], ROOM[0]
        )),
    }
    Ok(lines)
}

impl Wall {
    fn at(world: &World, (origin, direction): (Vec3, Vec3)) -> Result<Self, String> {
        let picker = brush::Picker::new(world, brush::VISIBLE);
        let hit = picker.hit((origin, direction), LOOK_RANGE);
        let hit = hit.ok_or("no brush under the crosshair")?;
        let facing = facing_of(hit.normal);
        if facing.axis == 2 {
            return Err("that is a floor or a ceiling, not a wall".into());
        }
        let own = brush::bounds(world, hit.brush).filter(|_| hit.normal[facing.axis].abs() > 0.999);
        let own = own.ok_or("only straight walls along x or y can be built on")?;
        let face = side_at(own, facing);
        let aim = Vec2::new(hit.point[1 - facing.axis], hit.point.z);
        let parts = coplanar(world, facing, face);
        if !parts
            .iter()
            .any(|p| aim.cmpge(p.min - 0.1).all() && aim.cmple(p.max + 0.1).all())
        {
            return Err("that is the sky, not a wall".into());
        }
        let mut rect = extent(&parts, aim);
        if let Some(z) = ground(world, &picker, hit.point + facing.normal() * WALL) {
            rect.min.y = rect.min.y.max(z.min(aim.y));
        }
        let holes: Vec<Rect> = { parts.iter() }.filter_map(|p| common(*p, rect)).collect();
        let left = match facing.right() > 0. {
            true => rect.min.x,
            false => rect.max.x,
        };
        let front = Front {
            facing,
            left,
            bottom: rect.min.y,
        };
        let gaps = rect_minus(rect, &holes).into_iter();
        let gaps = gaps
            .filter(|g| (g.max - g.min).min_element() > 1.)
            .map(|g| {
                let (a, b) = (front.local(g.min), front.local(g.max));
                Rect {
                    min: a.min(b),
                    max: a.max(b),
                }
            });
        Ok(Self {
            front,
            face,
            size: rect.max - rect.min,
            aim: front.local(aim),
            gaps: gaps.collect(),
        })
    }

    /// `facing` as a map file gives it.
    fn degrees(&self) -> u32 {
        let Facing { axis, sign } = self.front.facing;
        90 * axis as u32 + if sign < 0. { 180 } else { 0 }
    }

    /// The floors a room could stand on, up the wall.
    fn storeys(&self) -> impl Iterator<Item = f32> + use<> {
        let height = self.size.y;
        let floors = (0..).map(|n| n as f32 * (STOREY + WALL));
        floors.take_while(move |y| *y == 0. || y + STOREY <= height)
    }

    /// The world point `depth` behind the face at `(x, y)` on the wall.
    fn inside(&self, at: Vec2, depth: f32) -> Vec3 {
        let facing = self.front.facing;
        let mut p = Vec3::ZERO;
        p[facing.axis] = self.face - facing.sign * depth;
        p[1 - facing.axis] = self.front.left + facing.right() * at.x;
        p.z = self.front.bottom + at.y;
        p
    }

    /// The room that fits a run the crosshair is on: its floor, then its near and far corner as
    /// `x` along the wall and depth behind the face.
    fn room(&self, run: &Run, floor: f32) -> Option<(f32, [Vec2; 2])> {
        let on = (run.x..=run.to).contains(&self.aim.x);
        let (from, to) = (run.x + WALL, run.to - WALL);
        let width = (to - from).min(ROOM[1]);
        let deep = (run.behind.depth - FACADE_THICKNESS - WALL).min(ROOM[1]);
        if !on || width < ROOM[0] || deep < ROOM[0] {
            return None;
        }
        let x = (self.aim.x - width / 2.).round().min(to - width).max(from);
        let far = Vec2::new(x + width, FACADE_THICKNESS + deep);
        Some((floor, [Vec2::new(x, FACADE_THICKNESS), far]))
    }

    /// A building for a map file: this wall as its facade, with that room and a door or a window
    /// into it at the crosshair.
    fn building(&self, (floor, room): &(f32, [Vec2; 2])) -> Vec<String> {
        let [near, far] = room.map(|p| self.inside(Vec2::new(p.x, *floor), p.y));
        let show = |v: f32| tenth(v).to_string();
        let pair = |v: Vec3| format!("[{}, {}]", show(v.x), show(v.y));
        let corner = self.inside(Vec2::ZERO, 0.).to_array().map(show).join(", ");
        // As wide as the plain door, and clear of the room's corners.
        let (width, side) = (50., 4.);
        let x = self.aim.x - width / 2.;
        let x = x
            .round()
            .min(room[1].x - side - width)
            .max(room[0].x + side);
        let opening = match *floor == 0. {
            true => format!(r#""door.plain", "x": {x}"#),
            false => format!(
                r#""glass.window", "x": {x}, "y": {}, "width": {width}, "height": 64"#,
                floor + 36.
            ),
        };
        let z = self.front.bottom + floor;
        let [w, h] = self.size.to_array().map(show);
        [
            r#"{ "building_id": "new", "kit": "room.basic","#.to_owned(),
            format!(
                r#"  "facades": [{{ "facade_id": "front", "corner": [{corner}], "facing": {}, "width": {w}, "height": {h},"#,
                self.degrees()
            ),
            format!(r#"    "openings": [{{ "opening": {opening}, "to": "room" }}] }}],"#),
            format!(
                r#"  "storeys": [{{ "storey_id": "first", "z": [{}, {}],"#,
                show(z),
                show(z + STOREY)
            ),
            format!(
                r#"    "rooms": [{{ "room_id": "room", "min": {}, "max": {} }}] }}] }}"#,
                pair(near.min(far)),
                pair(near.max(far))
            ),
        ]
        .to_vec()
    }
}

/// The sides in one plane of the brushes that make a wall.
fn coplanar(world: &World, facing: Facing, face: f32) -> Vec<Rect> {
    let solid = world.brushes.iter().enumerate();
    let solid = solid.filter(|(_, b)| b.contents & BLOCKS & brush::VISIBLE != 0);
    let boxes = solid.filter_map(|(i, _)| Some((i, brush::bounds(world, i)?)));
    let sky = |i: usize| {
        let sides = brush::sides(world, i).unwrap_or_default();
        let mut own = sides.iter().filter(|s| s.facing == facing);
        own.any(|s| hl2_map_edit::sky::is_sky(&s.material))
    };
    boxes
        .filter(|(i, b)| (side_at(*b, facing) - face).abs() < 0.1 && !sky(*i))
        .map(|(_, b)| side_rect(b, facing))
        .collect()
}

/// How far the wall goes to both sides at the crosshair's height, and up and down from it.
fn extent(parts: &[Rect], aim: Vec2) -> Rect {
    let mut out = Rect { min: aim, max: aim };
    for (along, across) in [(0, 1), (1, 0)] {
        let held = |p: &&Rect| (p.min[across]..=p.max[across]).contains(&aim[across]);
        let mut line: Vec<[f32; 2]> = { parts.iter().filter(held) }
            .map(|p| [p.min[along], p.max[along]])
            .collect();
        line.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut from = f32::NEG_INFINITY;
        let mut to = f32::NEG_INFINITY;
        for [a, b] in line {
            if a > to + 0.1 {
                if to >= aim[along] {
                    break;
                }
                from = a;
            }
            to = to.max(b);
        }
        out.min[along] = from.clamp(aim[along] - REACH, aim[along]);
        out.max[along] = to.clamp(aim[along], aim[along] + REACH);
    }
    out
}

/// The height of the ground under a point: the first brush or terrain below it.
fn ground(world: &World, picker: &brush::Picker, from: Vec3) -> Option<f32> {
    let brush = picker.hit((from, -Vec3::Z), REACH).map(|h| h.point.z);
    let terrain = world.terrain.iter().flat_map(|s| {
        let corners = s.indices.as_chunks::<3>().0.iter();
        corners.map(|t| t.map(|i| s.vertices[i as usize].position))
    });
    let under = terrain.filter_map(|t| {
        let flat = t.map(|p| p.with_z(0.));
        let w = hl2_map_edit::baked::weights(flat, from.with_z(0.));
        let z: f32 = t.iter().zip(w).map(|(p, w)| p.z * w).sum();
        (w.iter().all(|w| *w >= 0.) && z <= from.z).then_some(z)
    });
    under.chain(brush).reduce(f32::max)
}

fn common(a: Rect, b: Rect) -> Option<Rect> {
    let (min, max) = (a.min.max(b.min), a.max.min(b.max));
    min.cmplt(max).all().then_some(Rect { min, max })
}

/// What is already used behind a wall.
struct Space<'a> {
    world: &'a World,
    /// Sky brushes there, and those that fill space the map calls open.
    sky: Vec<Aabb>,
    solid: Vec<Aabb>,
}

impl<'a> Space<'a> {
    fn behind(world: &'a World, wall: &Wall) -> Self {
        let (a, b) = (wall.inside(Vec2::ZERO, 0.), wall.inside(wall.size, DEEP));
        let region = Aabb {
            min: a.min(b) - STOREY,
            max: a.max(b) + STOREY,
        };
        let (mut sky, mut solid) = (Vec::new(), Vec::new());
        for i in brush::find(world, region) {
            let Some(b) = brush::bounds(world, i) else {
                continue;
            };
            let materials = world.brush_side_materials.get(i);
            if materials.is_some_and(|m| m.iter().any(|m| hl2_map_edit::sky::is_sky(m))) {
                sky.push(b);
            } else if world.brushes[i].contents & BLOCKS != 0 {
                solid.push(b);
            }
        }
        Self { world, sky, solid }
    }

    /// What uses a point, if anything: a room must not reach it.
    fn used(&self, p: Vec3) -> Option<&'static str> {
        if self.world.opened.iter().any(|o| o.contains(p)) {
            return Some("what an edit built");
        }
        if self.sky.iter().any(|b| b.contains(p)) {
            return Some("the sky");
        }
        let map = self.world.lighting.as_deref()?;
        let leaf = map.leaf_at(p)?;
        // A brush too small to bound the map's open space lies in it.
        let open = map.leaves[leaf].contents & brush::SOLID as i32 == 0
            && !self.solid.iter().any(|b| b.contains(p));
        open.then_some("the map's own space")
    }

    fn at(&self, wall: &Wall, at: Vec2) -> Behind {
        let used = |depth: f32| self.used(wall.inside(at, depth));
        let mut depth = STEP / 2.;
        while depth < DEEP {
            if let Some(what) = used(depth) {
                let (mut free, mut met) = ((depth - STEP).max(0.), depth);
                while met - free > 0.5 {
                    let middle = (free + met) / 2.;
                    match used(middle) {
                        Some(_) => met = middle,
                        None => free = middle,
                    }
                }
                let depth = met.floor();
                return Behind { depth, what };
            }
            depth += STEP;
        }
        Behind {
            depth: DEEP,
            what: "still nothing",
        }
    }

    /// The storey that stands on `floor` along the wall, each place as deep as its shallowest.
    fn runs(&self, wall: &Wall, floor: f32) -> Vec<Run> {
        // Every `CELL` units and at both ends, just inside them.
        let places = |length: f32| {
            let inner = (1..).map(|n| n as f32 * CELL);
            let inner = inner.take_while(move |v| *v < length - 1.);
            let ends = (1., length - 1.);
            std::iter::once(ends.0).chain(inner).chain([ends.1])
        };
        let height = STOREY.min(wall.size.y - floor);
        let columns = places(wall.size.x).filter_map(|x| {
            let at = places(height).map(|y| self.at(wall, Vec2::new(x, floor + y)));
            let shallowest = at.min_by(|a, b| a.depth.total_cmp(&b.depth))?;
            Some((x, shallowest))
        });
        let columns: Vec<(f32, Behind)> = columns.collect();
        let mut runs: Vec<Run> = Vec::new();
        for pair in columns.windows(2) {
            let [(from, a), (to, b)] = [pair[0], pair[1]];
            let behind = if a.depth <= b.depth { a } else { b };
            match runs.last_mut() {
                Some(last) if last.behind == behind => last.to = to,
                _ => runs.push(Run {
                    x: from,
                    to,
                    behind,
                }),
            }
        }
        if let Some(first) = runs.first_mut() {
            first.x = 0.;
        }
        if let Some(last) = runs.last_mut() {
            last.to = tenth(wall.size.x);
        }
        runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DESCRIPTORS, MapExtensions};
    use hl2_map_edit::brush::Sides;
    use modkit_core::lighting::{LightLeaf, LightNode, LightingData};
    use modkit_core::world_extension::WorldExtension;

    /// Solid to `x` = 300, the map's open space past it.
    fn tree() -> LightingData {
        let leaf = |contents| LightLeaf {
            contents,
            flags: 0,
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
            ambient_count: 0,
            ambient_first: 0,
            sky_faces: Vec::new(),
            brushes: Vec::new(),
        };
        LightingData {
            nodes: vec![LightNode {
                normal: Vec3::X,
                distance: 300.,
                children: [-1, -2],
            }],
            leaves: vec![leaf(0), leaf(1)],
            ..Default::default()
        }
    }

    /// A street at `z` 10 before a wall of two brushes that faces -x and goes below it, with a
    /// gap between them up high, and sky behind its far end.
    fn street() -> World {
        let mut world = World::default();
        let mut add = |min: [f32; 3], max: [f32; 3], material: &str| {
            let sides = Sides::all(material, Default::default());
            brush::add(&mut world, Aabb::from_bounds([min, max]), &sides, 1);
        };
        add([-500., -500., 0.], [0., 900., 10.], "street/a");
        add([0., 0., -50.], [16., 200., 400.], "wall/a");
        add([0., 200., -50.], [16., 240., 200.], "wall/a");
        add([0., 240., -50.], [16., 600., 400.], "wall/a");
        add([0., 0., 400.], [16., 600., 500.], "tools/toolsskybox");
        add([72., 500., 0.], [90., 600., 400.], "tools/toolsskybox");
        world.lighting = Some(std::sync::Arc::new(tree()));
        world
    }

    fn look(world: &World, y: f32, z: f32) -> Vec<String> {
        report(world, (Vec3::new(-100., y, z), Vec3::X)).unwrap()
    }

    #[test]
    fn the_wall_is_measured_from_the_ground() {
        let lines = look(&street(), 150., 60.);
        // It faces -x: right is toward -y, so its corner is at y 600.
        assert_eq!(
            lines[0],
            "map_ext wall: 600 wide, 390 high from the ground, facing 180; the crosshair is at x 450, y 50"
        );
        assert_eq!(lines[1], "  no wall at x 360, y 190: 40 wide, 200 high");
        assert!(
            lines[2].starts_with("  behind y 0 to 128: x 0 to "),
            "{lines:?}"
        );
        assert!(lines[2].contains(": 72 deep, then the sky; "), "{lines:?}");
        assert!(
            lines[2].ends_with(" to 600: 300 deep, then the map's own space"),
            "{lines:?}"
        );
        assert!(lines[3].starts_with("  behind y 136 to 264: "), "{lines:?}");
    }

    /// What it writes is a map file's building as it stands: it loads, cuts the wall and its room
    /// keeps off everything else, at the street and upstairs.
    #[test]
    fn the_building_it_writes_can_be_pasted() {
        for (z, opening) in [(60., "door.plain"), (200., "glass.window")] {
            let mut world = street();
            let lines = look(&world, 150., z);
            let from = lines.iter().position(|l| l.starts_with('{'));
            let building = lines[from.unwrap_or_else(|| panic!("{lines:?}"))..].join("\n");
            assert!(building.contains(opening), "{building}");
            let map = format!(r#"{{ "game": "hl2", "map": "m", "buildings": [{building}] }}"#);
            let extensions = MapExtensions::parse(DESCRIPTORS, &[&map]).unwrap();
            let before = world.brushes.len();
            assert!(extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS) > 0);
            assert_eq!(extensions.take_report().len(), 1, "a problem was reported");
            assert!(world.brushes.len() > before);
            let built = world.opened.iter().map(|o| (o.min.x, o.max.x));
            assert!(
                { built }.all(|(a, b)| a >= 0. && b <= 300.),
                "{:?}",
                world.opened
            );
            // Measured again, its room is in the way.
            let again = look(&world, 400., z);
            let used = again.iter().any(|l| l.contains("what an edit built"));
            assert!(used, "{again:?}");
        }
    }

    #[test]
    fn only_a_straight_wall_is_measured() {
        let world = street();
        let down = report(&world, (Vec3::new(-100., 0., 100.), -Vec3::Z));
        assert!(down.unwrap_err().contains("not a wall"));
        let sky = report(&world, (Vec3::new(-100., 100., 450.), Vec3::X));
        assert!(sky.unwrap_err().contains("the sky"));
        let up = report(&world, (Vec3::new(-100., 0., 100.), Vec3::Z));
        assert!(up.unwrap_err().contains("no brush"));
        // Behind its far end the sky leaves too little.
        let sky = look(&world, 560., 60.);
        assert!(sky.last().unwrap().contains("no room of"), "{sky:?}");
    }
}
