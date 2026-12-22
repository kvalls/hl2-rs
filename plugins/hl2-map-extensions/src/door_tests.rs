//! Doors between rooms whose walls bend, from the file to the world: what is open and what is
//! solid is worked out here from the outlines alone and compared point by point.

use crate::MapExtensions;
use crate::geometry::Aabb;
use glam::{Quat, Vec2, Vec3};
use modkit_core::world_extension::WorldExtension;
use modkit_core::{Brush, Entity, World};

const DESCRIPTORS: &[&str] = &[
    r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "s", "kind": "panel", "material": "stone/side", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "l", "kind": "panel", "material": "wood/floor", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "r", "kind": "room", "floor": "l", "ceiling": "w", "walls": "w", "reveal": "s" }"#,
    r#"{ "id": "arched", "kind": "window", "shape": { "arch": { "rise": 12 } }, "glass": "glass.window",
        "frame": { "panel": "w", "width": 1.5, "depth": 2 }, "grid": { "columns": 3, "rows": 3 } }"#,
    r#"{ "id": "hole", "kind": "opening", "width": 64, "height": 80 }"#,
];
/// The slab under a room's floor, and how far around a door its wall is filled.
const SLAB: f32 = 8.;
const HIGH: f32 = 128.;

/// Two rooms by their corners, counterclockwise, and a door from the first towards +x: over
/// `across` along y, from `up.0` to `up.1`.
struct Pair {
    name: &'static str,
    rooms: [Vec<Vec2>; 2],
    across: (f32, f32),
    up: (f32, f32),
}

fn boxed(min: [f32; 2], max: [f32; 2]) -> Vec<Vec2> {
    let corners = [min, [max[0], min[1]], max, [min[0], max[1]]];
    corners.map(Vec2::from).into()
}

/// A round room of 16 sides, a flat one or a corner towards +x.
fn round(at: [f32; 2], radius: f32, flat: bool) -> Vec<Vec2> {
    let half = if flat { 0.5 } else { 0. };
    let corner = |n: u16| {
        let angle = (f32::from(n) + half) * std::f32::consts::TAU / 16.;
        let p = Vec2::from(at) + Vec2::from_angle(angle) * radius;
        (p * 8.).round() / 8.
    };
    (0..16).map(corner).collect()
}

fn pairs() -> Vec<Pair> {
    let pair = |name, a, b, across| Pair {
        name,
        rooms: [a, b],
        across,
        up: (0., 80.),
    };
    let east = |x: f32| boxed([x, -90.], [x + 100., 90.]);
    let west = boxed([-250., -90.], [-150., 90.]);
    // Its side towards +x and +y looks almost along the wall.
    let steep: Vec<Vec2> = [[-60., -60.], [40., -60.], [64., 0.], [50., 50.], [0., 64.]]
        .map(Vec2::from)
        .into();
    let mut raised = pair(
        ")|| raised",
        round([0., 0.], 64., true),
        east(72.),
        (-20., 28.),
    );
    raised.up = (20., 90.);
    vec![
        pair(")||", round([0., 0.], 64., true), east(76.), (-32., 32.)),
        pair("||(", west, round([-60., 10.], 80., false), (-32., 32.)),
        pair(
            ")(",
            round([0., 0.], 64., true),
            round([144., 0.], 72., false),
            (-24., 24.),
        ),
        // The boxes around the two overlap along x; the rooms do not.
        pair(
            ")( off centre",
            round([0., -40.], 80., false),
            round([150., 40.], 80., true),
            (-16., 16.),
        ),
        pair("steep", steep, east(70.), (36., 60.)),
        // Slabs of 8 on both sides of 3.
        pair("thin", round([0., 0.], 64., true), east(66.), (-20., 28.)),
        pair(
            "thin corner",
            round([0., 0.], 64., false),
            east(66.),
            (-32., 32.),
        ),
        raised,
    ]
}

/// Where a line along x at `y` goes in and out of a convex room.
fn inside(room: &[Vec2], y: f32) -> Option<(f32, f32)> {
    // Off the corners, which stand on eighths.
    let y = if (y * 8.).fract() == 0. {
        y + 0.0007
    } else {
        y
    };
    let edges = room.iter().zip(room.iter().cycle().skip(1));
    let on = edges.filter(|(a, b)| (a.y - y) * (b.y - y) < 0.);
    let on = on.map(|(a, b)| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y));
    on.fold(None, |span: Option<(f32, f32)>, x| {
        let (lo, hi) = span.unwrap_or((x, x));
        Some((lo.min(x), hi.max(x)))
    })
}

impl Pair {
    fn file(&self, opening: &str, yaw: Option<f32>, back: bool) -> String {
        let bounds = |room: &[Vec2]| {
            let min = room.iter().copied().reduce(Vec2::min).unwrap();
            let max = room.iter().copied().reduce(Vec2::max).unwrap();
            (min, max)
        };
        // Listed from the first room, or from the other one.
        let (from, side) = match back {
            false => (0, "wall_max_x"),
            true => (1, "wall_min_x"),
        };
        let rooms: Vec<String> = (0..2)
            .map(|n| {
                let room = &self.rooms[n];
                let (min, max) = bounds(room);
                let corners: Vec<[f32; 2]> = room.iter().map(|p| p.to_array()).collect();
                let outline = match room.len() {
                    4 => String::new(),
                    _ => format!(r#""outline": {corners:?},"#),
                };
                // From inside, right is towards -y on the wall towards +x.
                let x = match back {
                    false => max.y - self.across.1,
                    true => self.across.0 - min.y,
                };
                let wall = match n == from {
                    false => String::new(),
                    true => format!(
                        r#", "{side}": {{ "openings": [{{ "x": {x}, "y": {}, "width": {}, "height": {}, "to": "{}", {opening} }}] }}"#,
                        self.up.0,
                        self.across.1 - self.across.0,
                        self.up.1 - self.up.0,
                        ["b", "a"][n],
                    ),
                };
                format!(
                    r#"{{ "room_id": "{}", {outline} "min": {:?}, "max": {:?} {wall} }}"#,
                    ["a", "b"][n],
                    min.to_array(),
                    max.to_array()
                )
            })
            .collect();
        let pose = yaw.map_or(String::new(), |yaw| format!(r#""pose": [30, -20, {yaw}],"#));
        format!(
            r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "r", {pose}
            "storeys": [{{ "z": [0, {HIGH}], "rooms": [{}] }}] }}] }}"#,
            rooms.join(", ")
        )
    }

    fn build(&self, opening: &str, yaw: Option<f32>, back: bool, solid: bool) -> World {
        let text = self.file(opening, yaw, back);
        built(&text, solid).unwrap_or_else(|e| panic!("{}: {e}", self.name))
    }
}

fn built(text: &str, solid: bool) -> Result<World, String> {
    let descriptors = [crate::DESCRIPTORS, DESCRIPTORS].concat();
    let extensions = MapExtensions::parse(&descriptors, &[text])?;
    let mut world = World::default();
    if solid {
        let block = Aabb {
            min: Vec3::new(-500., -500., -64.),
            max: Vec3::new(500., 500., 192.),
        };
        world.brushes.push(block.brush(1));
        world.brush_side_materials.push(vec![String::new(); 6]);
    }
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    assert_eq!(world.brushes.len(), world.brush_side_materials.len());
    Ok(world)
}

fn holds(brush: &Brush, p: Vec3) -> bool {
    let mut planes = brush.planes.iter();
    !brush.planes.is_empty() && planes.all(|q| q.normal.dot(p) < q.distance)
}

fn solid(world: &World, p: Vec3) -> bool {
    world.brushes.iter().any(|b| holds(b, p))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Open,
    Solid,
    Free,
}

impl Pair {
    /// What has to be at a place: the rooms and the hole are open, and the wall around the hole
    /// and under it is solid.
    fn expected(&self, p: Vec3) -> Place {
        let [a, b] = [0, 1].map(|n| inside(&self.rooms[n], p.y));
        let within = |span: Option<(f32, f32)>| span.is_some_and(|s| s.0 < p.x && p.x < s.1);
        let high = 0. < p.z && p.z < HIGH;
        if high && (within(a) || within(b)) {
            return Place::Open;
        }
        let (Some(a), Some(b)) = (a, b) else {
            return Place::Free;
        };
        if !(a.1 < p.x && p.x < b.0) {
            return Place::Free;
        }
        let (lo, hi) = self.across;
        let over = lo < p.y && p.y < hi;
        let (sill, top) = self.up;
        if over && sill < p.z && p.z < top {
            return Place::Open;
        }
        let near = lo - SLAB < p.y && p.y < hi + SLAB;
        let around = near && sill < p.z && p.z < top + SLAB;
        let under = over && sill - SLAB < p.z && p.z < sill;
        match around || under {
            true => Place::Solid,
            false => Place::Free,
        }
    }

    fn check(&self, world: &World, yaw: Option<f32>, what: &str) {
        let turn = Vec2::from_angle(yaw.unwrap_or(0.).to_radians());
        let move_by = if yaw.is_some() {
            Vec2::new(30., -20.)
        } else {
            Vec2::ZERO
        };
        let mut seen = [0; 2];
        let heights = [-9.3, -5.1, 1.3, 9.7, 40.3, 77.9, 83.1, 89.2, 95.3, 120.7];
        for z in heights {
            for i in -60i16..60 {
                for j in -34i16..34 {
                    let p = Vec3::new(f32::from(i) * 4.13 + 0.37, f32::from(j) * 2.93 + 0.21, z);
                    let expected = self.expected(p);
                    // Off the edges of everything.
                    let near = [Vec3::X, Vec3::Y, Vec3::Z].into_iter();
                    let mut near = near.flat_map(|a| [p + a * 0.06, p - a * 0.06]);
                    if expected == Place::Free || near.any(|q| self.expected(q) != expected) {
                        continue;
                    }
                    let at = turn.rotate(p.truncate()) + move_by;
                    let is = solid(world, at.extend(z));
                    let name = self.name;
                    assert_eq!(is, expected == Place::Solid, "{name} {what}: {p}");
                    seen[usize::from(is)] += 1;
                }
            }
        }
        assert!(seen[0] > 1000 && seen[1] > 40, "{} {seen:?}", self.name);
    }

    /// The faces in the hole go from the wall of one room to that of the other, and the rooms'
    /// walls are whole up to it.
    fn check_faces(&self, world: &World) {
        let name = self.name;
        let (lo, hi) = self.across;
        let mut lined = 0.;
        for face in &world.surfaces {
            let n = face.vertices[0].normal;
            let sill = face.material == "wood/floor" && n.z > 0.5;
            let own = face.vertices.iter().all(|v| {
                let (p, y) = (v.position, v.position.y.clamp(lo + 0.01, hi - 0.01));
                let [a, b] = [0, 1].map(|n| inside(&self.rooms[n], y).unwrap());
                let ends = (p.x - a.1).abs() < 0.1 || (p.x - b.0).abs() < 0.1;
                ends && lo - 0.01 < p.y && p.y < hi + 0.01
            });
            let side = face.material == "stone/side";
            assert!(!side || own, "{name}: a side ends off the walls");
            if side || (sill && own) {
                lined += area(face);
            }
        }
        let gap = |y: f32| {
            let [a, b] = [0, 1].map(|n| inside(&self.rooms[n], y).unwrap());
            b.0 - a.1
        };
        let steps = 2000u16;
        let across = (0..steps).map(|i| lo + (hi - lo) * (f32::from(i) + 0.5) / f32::from(steps));
        let flat = across.map(gap).sum::<f32>() / f32::from(steps) * (hi - lo);
        let jambs = (gap(lo + 0.001) + gap(hi - 0.001)) * (self.up.1 - self.up.0);
        let expected = 2. * flat + jambs;
        assert!((lined - expected).abs() < 2., "{name}: {lined} {expected}");
        for n in 0..2 {
            let room = &self.rooms[n];
            let (min, max) = (
                room.iter().copied().reduce(Vec2::min).unwrap(),
                room.iter().copied().reduce(Vec2::max).unwrap(),
            );
            let (from, to) = (min.y, max.y);
            let walls = world.surfaces.iter().filter(|s| {
                let v = &s.vertices[0];
                let side = if n == 0 { -1. } else { 1. };
                let there = |v: &modkit_core::Vertex| {
                    let y = v.position.y.clamp(from + 0.001, to - 0.001);
                    let span = inside(room, y).unwrap();
                    (v.position.x - if n == 0 { span.1 } else { span.0 }).abs() < 0.1
                };
                s.material == "plaster/wall"
                    && v.normal.x * side > 0.01
                    && s.vertices.iter().all(there)
            });
            // As seen along x.
            let seen: f32 = walls.map(|s| area(s) * s.vertices[0].normal.x.abs()).sum();
            let door = (hi - lo) * (self.up.1 - self.up.0);
            let edges = room.iter().zip(room.iter().cycle().skip(1));
            let long = edges.map(|(a, b)| if n == 0 { b.y - a.y } else { a.y - b.y });
            let whole = long.map(|l| l.max(0.)).sum::<f32>() * HIGH;
            assert!(
                (seen - (whole - door)).abs() < 2.,
                "{name} {n}: {seen} {whole}"
            );
        }
    }
}

fn area(face: &modkit_core::Surface) -> f32 {
    let all = face.indices.as_chunks::<3>().0.iter();
    let all = all.map(|t| t.map(|i| face.vertices[i as usize].position));
    all.map(hl2_map_edit::polygon::area).sum()
}

const HOLE: &str = r#""opening": "hole""#;

#[test]
fn a_door_between_bent_walls_is_open_and_the_wall_around_it_whole() {
    for pair in pairs() {
        for solid in [false, true] {
            let what = if solid { "in rock" } else { "in the void" };
            let world = pair.build(HOLE, None, false, solid);
            pair.check(&world, None, what);
            pair.check_faces(&world);
        }
    }
}

#[test]
fn a_door_is_the_same_from_either_room_and_in_a_turned_building() {
    for pair in pairs() {
        pair.check(&pair.build(HOLE, None, true, false), None, "listed behind");
        pair.check(
            &pair.build(HOLE, Some(33.), false, false),
            Some(33.),
            "turned",
        );
    }
}

/// The leaf's points, `inset` from its edges, where its entity stands.
fn leaf_points(world: &World, class: &str, inset: f32) -> (Entity, Vec3, Vec<Vec3>) {
    let entity = world.entities.iter().find(|e| e.class() == class).unwrap();
    let id: usize = entity.get("model").unwrap()[1..].parse().unwrap();
    let model = world.brush_models.iter().find(|m| m.id == id).unwrap();
    let (min, max) = (model.mins + inset, model.maxs - inset);
    let mut points = Vec::new();
    for x in [0., 0.5, 1.] {
        for y in 0..=8 {
            for z in [0., 0.5, 1.] {
                points.push(min + (max - min) * Vec3::new(x, f32::from(y as u8) / 8., z));
            }
        }
    }
    let origin = modkit_core::parse_vec3(entity.get("origin").unwrap()).unwrap();
    (entity.clone(), origin, points)
}

/// A door that turns is clear of the wall from closed to open, whichever way it goes, and stands
/// between the two walls when it is closed.
#[test]
fn a_turning_door_opens_in_a_bent_wall() {
    // The others are too thin for a flat leaf.
    let fits = [")||", "||(", ")(", ")|| raised"];
    for mut pair in pairs().into_iter().filter(|p| fits.contains(&p.name)) {
        pair.up = (0., 100.);
        for opens in ["in", "out"] {
            for hinge in ["left", "right"] {
                let opening =
                    format!(r#""opening": "door.hinged", "opens": "{opens}", "hinge": "{hinge}""#);
                let world = pair.build(&opening, None, false, false);
                let (entity, origin, points) = leaf_points(&world, "func_door_rotating", 0.05);
                let flags: u32 = entity.get("spawnflags").unwrap().parse().unwrap();
                let way = if flags & 2 != 0 { -1f32 } else { 1. };
                for p in &points {
                    let p = origin + *p;
                    let [a, b] = [0, 1].map(|n| inside(&pair.rooms[n], p.y).unwrap());
                    assert!(a.1 < p.x && p.x < b.0, "{} closed: {p}", pair.name);
                }
                // Its edge turns about a line one unit in, so its corners there brush the side.
                let free = points.iter().filter(|p| p.truncate().length() > 1.5);
                let points: Vec<Vec3> = free.copied().collect();
                for degrees in [0f32, 15., 45., 75., 90.] {
                    let turn = Quat::from_rotation_z(way * degrees.to_radians());
                    for p in &points {
                        let p = origin + turn * *p;
                        assert!(
                            !solid(&world, p),
                            "{} {opens} {hinge} {degrees}: {p}",
                            pair.name
                        );
                    }
                }
            }
        }
    }
}

/// A door that slides stays in the wall, or the file is refused.
#[test]
fn a_sliding_door_may_not_come_out_of_a_bent_wall() {
    let slides = |across: (f32, f32), way: &str| {
        let pair = Pair {
            name: "slides",
            rooms: [
                round([0., 0.], 100., true),
                boxed([104., -90.], [204., 90.]),
            ],
            across,
            up: (0., 100.),
        };
        let opening = format!(r#""opening": "door.sliding", "slide": "{way}""#);
        let world = built(&pair.file(&opening, None, false), false)?;
        let (entity, origin, points) = leaf_points(&world, "func_door", 0.05);
        let to = modkit_core::parse_vec3(entity.get("movedir").unwrap()).unwrap();
        let to = Quat::from_rotation_z(to.y.to_radians()) * Vec3::X;
        for by in [0., 18., 28.] {
            for p in &points {
                let p = origin + *p + to * by;
                for room in &pair.rooms {
                    let there = inside(room, p.y);
                    assert!(
                        !there.is_some_and(|(lo, hi)| lo < p.x && p.x < hi),
                        "{way} {by}: {p}"
                    );
                }
            }
        }
        Ok::<(), String>(())
    };
    // Beside the middle of the round wall it may go away from the middle, where the wall is
    // deeper, and not over it, where the room comes further out than the leaf stands.
    assert_eq!(slides((30., 62.), "left"), Ok(()));
    let e = slides((30., 62.), "right").unwrap_err();
    assert!(e.contains("sticks out of the wall, which bends"), "{e}");
    assert_eq!(slides((-62., -30.), "right"), Ok(()));
    assert!(slides((-62., -30.), "left").is_err());
}

/// An arched window between a round room and a flat one: the corners over the arch are closed
/// and its hole is lined, with panes and bars between the two walls.
#[test]
fn an_arched_window_stands_between_two_rooms() {
    let arch = r#""opening": "arched""#;
    let flat = [
        boxed([-160., -90.], [60., 90.]),
        boxed([76., -90.], [160., 90.]),
    ];
    let bent = [round([0., 0.], 64., true), boxed([76., -90.], [160., 90.])];
    for (name, rooms) in [("flat", flat), (")||", bent)] {
        let pair = Pair {
            name,
            rooms,
            across: (-30., 30.),
            up: (30., 110.),
        };
        for back in [false, true] {
            let world = pair.build(arch, None, back, false);
            let wall = |y: f32| [0, 1].map(|n| inside(&pair.rooms[n], y).unwrap());
            for (y, z, closed) in [
                (-29.1, 108.7, true),
                (29.1, 108.7, true),
                (-24.3, 108.9, true),
                (-20.3, 50.1, false),
                (0.3, 60.1, false),
                (20.3, 40.1, false),
                (33.1, 60.1, true),
                (0.3, 113.1, true),
                (0.3, 27.1, true),
            ] {
                let [a, b] = wall(y);
                for part in [0.03, 0.25, 0.47, 0.75, 0.97] {
                    let p = Vec3::new(a.1 + (b.0 - a.1) * part, y, z);
                    assert_eq!(solid(&world, p), closed, "{name} {back}: {p}");
                }
            }
            let sides = world.surfaces.iter().filter(|s| s.material == "stone/side");
            let mut top = 0;
            for face in sides {
                for v in &face.vertices {
                    let [a, b] = wall(v.position.y.clamp(-29.9, 29.9));
                    let ends = (v.position.x - a.1).abs() < 0.1 || (v.position.x - b.0).abs() < 0.1;
                    assert!(ends, "{name} {back}: {}", v.position);
                }
                top += usize::from(face.vertices[0].normal.z < -0.01);
            }
            assert_eq!(top, 8, "{name} {back}: the arch is lined");
            let panes = world.entities.iter();
            let panes = panes.filter(|e| e.class() == "func_breakable");
            assert_eq!(panes.count(), 9);
        }
    }
}

/// A wall's texture stands upright on every side of a round room, at its own size.
#[test]
fn the_texture_of_a_round_wall_is_upright() {
    let world = pairs()[0].build(HOLE, None, false, false);
    let mut slanted = 0;
    for face in world
        .surfaces
        .iter()
        .filter(|s| s.material == "plaster/wall")
    {
        let n = face.vertices[0].normal;
        if n.z.abs() > 0.5 {
            continue;
        }
        slanted += usize::from(n.x.abs().max(n.y.abs()) < 0.99);
        let first = &face.vertices[0];
        for v in &face.vertices {
            let (by, uv) = (v.position - first.position, (v.uv - first.uv) * 128.);
            assert!((uv.y + by.z).abs() < 0.01, "upside down at {}", v.position);
            // It runs the way the wall's own axis does, as on a straight wall.
            let along = by[usize::from(n.x.abs() >= n.y.abs())];
            let across = by.truncate().length() * along.signum();
            assert!((uv.x - across).abs() < 0.01, "mirrored at {}", v.position);
        }
    }
    assert!(slanted >= 12, "{slanted}");
}

/// Room `a` has a slanted side between (60, -100) and (100, -60), and `b` is behind it from
/// x 116; `openings` are in the wall of `a` towards it, `more` is more of the building.
fn slanted(openings: &str, more: &str) -> String {
    format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "r", {more}
        "storeys": [{{ "z": [0, 128], "rooms": [
            {{ "room_id": "a", "min": [-100, -100], "max": [100, 100],
               "outline": [[-100, -100], [60, -100], [100, -60], [100, 100], [-100, 100]],
               "wall_max_x": {{ "openings": [{openings}] }} }},
            {{ "room_id": "b", "min": [116, -100], "max": [216, 100] }}] }}] }}] }}"#
    )
}

/// An opening of [`slanted`] from `lo` to `hi` along y and from `up.0` to `up.1`.
fn gap((lo, hi): (f32, f32), up: (f32, f32), opening: &str) -> String {
    let (x, wide, high) = (100. - hi, hi - lo, up.1 - up.0);
    format!(
        r#"{{ "x": {x}, "y": {}, "width": {wide}, "height": {high}, "to": "b", {opening} }}"#,
        up.0
    )
}

/// What fills the wall around one opening stays out of the others, however near they are.
#[test]
fn openings_close_together_in_a_bent_wall_are_all_open() {
    let is = |openings: [String; 2], more: &str, y: f32, z: f32| {
        let world = built(&slanted(&openings.join(", "), more), false).unwrap();
        // Between the two rooms' walls, all the way across.
        let from = (160. + y).min(100.);
        let parts = [0.05, 0.3, 0.47, 0.7, 0.95].map(|t| from + (116. - from) * t);
        parts.map(|x| solid(&world, Vec3::new(x, y, z)))
    };
    let side = |z| (0., z);
    let two = |second: (f32, f32)| {
        [
            gap((-96., -66.), side(80.), HOLE),
            gap(second, side(80.), HOLE),
        ]
    };
    for (y, closed) in [(-67., false), (-64., true), (-61., false), (-55., false)] {
        assert_eq!(is(two((-62., -30.)), "", y, 40.1), [closed; 5], "{y}");
    }
    // One in the straight part beside one in the slanted.
    let flat = || {
        [
            gap((-96., -62.), side(80.), HOLE),
            gap((-56., -24.), side(80.), HOLE),
        ]
    };
    for (y, closed) in [(-55.5, false), (-54.5, false), (-59., true)] {
        assert_eq!(is(flat(), "", y, 40.1), [closed; 5], "{y}");
    }
    // One 4 over the other: neither what is over the lower nor the threshold of the upper.
    let over = || {
        [
            gap((-96., -64.), side(60.), HOLE),
            gap((-96., -64.), (64., 110.), HOLE),
        ]
    };
    for (z, closed) in [(58.1, false), (62.1, true), (66.1, false), (71.1, false)] {
        assert_eq!(is(over(), "", -80.3, z), [closed; 5], "{z}");
    }
}

/// A door from outside that goes through the same slanted side stays open too.
#[test]
fn a_door_beside_a_facade_opening_leaves_it_open() {
    let facade = r#""facades": [{ "facade_id": "f", "corner": [-100, -116, 0], "facing": 270,
        "width": 200, "height": 128, "thickness": 16,
        "openings": [{ "x": 124, "y": 0, "width": 64, "height": 80, "opening": "hole", "to": "a" }] }],"#;
    let door = gap((-74., -40.), (0., 80.), HOLE);
    let world = built(&slanted(&door, facade), false).unwrap();
    for x in [82., 84., 86.6, 87.5] {
        for y in [-110., -99., -90., -81., -79., -77., -75.] {
            let p = Vec3::new(x, y, 40.1);
            assert!(!solid(&world, p), "{p}");
        }
    }
    // On the door's other side its wall is filled.
    assert!(solid(&world, Vec3::new(108.3, -37., 40.1)));
}

/// An arch in the straight part of a side keeps its corners when a door beside it goes through
/// the slanted part.
#[test]
fn an_arch_beside_a_door_in_a_bent_wall_keeps_its_corners() {
    let arch = r#""opening": "arched""#;
    let window = gap((20., 80.), (20., 100.), arch);
    let door = gap((-96., -64.), (0., 80.), HOLE);
    let wall = |openings: &str| {
        let world = built(&slanted(openings, ""), false).unwrap();
        for x in [100.3, 104., 107.7, 108.3, 112., 115.7] {
            for y in [20.7, 79.3] {
                assert!(solid(&world, Vec3::new(x, y, 98.9)), "{x} {y}");
            }
        }
        let faces = world.surfaces.iter().filter(|s| {
            let mut all = s.vertices.iter();
            s.material == "plaster/wall" && all.all(|v| (v.position.x - 100.).abs() < 0.01)
        });
        faces.map(area).sum::<f32>()
    };
    let alone = wall(&window);
    let both = wall(&format!("{window}, {door}"));
    assert!((alone - both).abs() < 1., "{alone} {both}");
}

/// In a building with a pose, brushes of the map that only stand where it is before it is
/// turned take nothing out of its walls.
#[test]
fn the_wall_around_a_door_ignores_the_map_where_a_posed_building_is_not() {
    let text = slanted(
        &gap((-96., -64.), (0., 80.), HOLE),
        r#""pose": [1000, 0, 0],"#,
    );
    let descriptors = [crate::DESCRIPTORS, DESCRIPTORS].concat();
    let extensions = MapExtensions::parse(&descriptors, &[&text]).unwrap();
    let mut world = World::default();
    let far = Aabb {
        min: Vec3::new(50., -120., 0.),
        max: Vec3::new(130., 120., 128.),
    };
    world.brushes.push(far.brush(1));
    world.brush_side_materials.push(vec![String::new(); 6]);
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    for x in [81., 88., 94., 100., 105., 111., 115.] {
        let p = Vec3::new(1000. + x, -80., 84.1);
        assert!(solid(&world, p), "{p}");
    }
}
