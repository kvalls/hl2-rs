//! Moving leaves: which way they slide and tilt on every wall, what a layout may not ask of
//! them, how they are built and how they are lit.

use crate::geometry::Aabb;
use crate::{DESCRIPTORS, MapExtensions};
use glam::{EulerRot, Quat, Vec2, Vec3};
use hl2_map_edit::brush::{self, Sides, Texture};
use modkit_core::world_extension::WorldExtension;
use modkit_core::{BrushModel, Entity, World};

const CLEAR_GLASS: &str = "models/props_trainstation/trainstation_clock_glass001?opacity=0.3333";

/// The wall of room `a` the opening is in, the way out of the room through it, and the way to
/// the left of someone in the room who looks at it.
const WALLS: [(&str, Vec3, Vec3); 4] = [
    ("wall_max_x", Vec3::X, Vec3::Y),
    ("wall_min_x", Vec3::NEG_X, Vec3::NEG_Y),
    ("wall_max_y", Vec3::Y, Vec3::NEG_X),
    ("wall_min_y", Vec3::NEG_Y, Vec3::X),
];

/// Two 256-unit rooms with 8 units between them, `a` listing `openings` in its wall towards `b`.
fn rooms(wall: &str, towards: Vec3, openings: &str) -> String {
    let b = towards * 264.;
    format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "room.basic",
          "storeys": [{{ "storey_id": "g", "z": [0, 128], "rooms": [
            {{ "room_id": "a", "min": [0, 0], "max": [256, 256],
               "ceiling": {{ "fixtures": [{{ "fixture": "lamp.ceiling.dome" }}] }},
               "{wall}": {{ "openings": {openings} }} }},
            {{ "room_id": "b", "min": [{}, {}], "max": [{}, {}] }} ] }}] }}] }}"#,
        b.x,
        b.y,
        b.x + 256.,
        b.y + 256.
    )
}

/// A facade in the plane x = 0 that faces +x, `width` by 128 from y 0, with `opening`, and the
/// `rooms` behind it.
fn facade(opening: &str, width: i32, rooms: &str) -> String {
    format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "room.basic",
          "facades": [{{ "facade_id": "f", "corner": [0, 0, 0], "facing": 0, "width": {width}, "height": 128,
            "openings": [{opening}] }}],
          "storeys": [{{ "z": [0, 128], "rooms": {rooms} }}] }}] }}"#
    )
}

fn built(wall: &str, towards: Vec3, opening: &str) -> World {
    let map = rooms(wall, towards, &format!("[{opening}]"));
    let mut world = World::default();
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&map]).unwrap();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world
}

fn leaf<'a>(world: &'a World, class: &str) -> (&'a Entity, &'a BrushModel) {
    let entity = world.entities.iter().find(|e| e.class() == class).unwrap();
    let id: usize = entity.get("model").unwrap()[1..].parse().unwrap();
    let model = world.brush_models.iter().find(|m| m.id == id).unwrap();
    (entity, model)
}

/// Distances of the fittings from the middle of a leaf along one axis. Its other
/// faces all end at its thickness, including those of a metal door.
fn hardware(model: &BrushModel, normal: Vec3, axis: Vec3) -> (f32, f32) {
    let centre = (model.mins + model.maxs) / 2.;
    let half = (model.maxs - centre).dot(normal).abs();
    let points = model
        .surfaces
        .iter()
        .flat_map(|s| &s.vertices)
        .map(|v| v.position - centre);
    points
        .filter(|p| p.dot(normal).abs() > half + 0.001)
        .map(|p| p.dot(axis))
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), d| {
            (min.min(d), max.max(d))
        })
}

fn assert_depth(model: &BrushModel, normal: Vec3, min: f32, max: f32) {
    let (a, b) = hardware(model, normal, normal);
    assert!(
        (a - min).abs() < 1e-4 && (b - max).abs() < 1e-4,
        "hardware depth {a}..{b}"
    );
}

#[test]
fn paired_leaves_share_one_picture_and_hinge_at_the_jambs() {
    let descriptor = r#"{"id":"pair","use":"hinged","paired":true,
        "picture":{"material":"wood/test","texture_px":[512,512],"face_px":[384,64,128,512]}}"#;
    let map = facade(
        r#"{"opening":"pair","width":64,"height":112,"x":32,"to":"a","opens":"both"}"#,
        128,
        r#"[{"room_id":"a","min":[-144,0],"max":[-16,128]}]"#,
    );
    let mut descriptors = DESCRIPTORS.to_vec();
    descriptors.push(descriptor);
    let mut world = World::default();
    let ext = MapExtensions::parse(&descriptors, &[&map]).unwrap();
    ext.dark().extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let doors: Vec<_> = world
        .entities
        .iter()
        .filter(|e| e.class() == "func_door_rotating")
        .collect();
    assert_eq!(doors.len(), 2);
    for (i, e) in doors.iter().enumerate() {
        assert_eq!(e.get("slavename"), Some("f_0"));
        assert_eq!(e.get("targetname"), Some("f_0"));
        let origin = modkit_core::parse_vec3(e.get("origin").unwrap()).unwrap();
        assert_eq!(origin.y, [33., 95.][i]);
        let id: usize = e.get("model").unwrap()[1..].parse().unwrap();
        let model = world.brush_models.iter().find(|m| m.id == id).unwrap();
        let to_middle = [Vec3::Y, Vec3::NEG_Y][i];
        let (tip, plate) = hardware(model, Vec3::X, to_middle);
        assert!((7. ..8.).contains(&tip) && (14. ..15.).contains(&plate));
        assert_depth(model, Vec3::X, -3.85, 3.85);
        let mut count = 0;
        for v in model
            .surfaces
            .iter()
            .filter(|s| s.material == "wood/test")
            .flat_map(|s| &s.vertices)
        {
            let along = origin.y + v.position.y - 32.;
            assert!((v.uv.x - (0.75 - along / 128.)).abs() < 1e-5);
            count += 1;
        }
        assert!(count >= 8);
    }
}

/// The way a brush door goes: `movedir` as Source reads it (pitch down, then yaw).
fn movedir(entity: &Entity) -> Vec3 {
    let angles: Vec<f32> = (entity.get("movedir").unwrap().split(' '))
        .map(|a| a.parse::<f32>().unwrap().to_radians())
        .collect();
    Quat::from_euler(EulerRot::ZYX, angles[1], angles[0], 0.) * Vec3::X
}

#[test]
fn a_door_slides_the_way_seen_from_the_room_that_lists_it() {
    for (wall, out, left) in WALLS {
        let ways = [
            ("", left),
            (r#", "slide": "left""#, left),
            (r#", "slide": "right""#, -left),
            (r#", "slide": "up""#, Vec3::Z),
            (r#", "slide": "down""#, Vec3::NEG_Z),
        ];
        for (slide, way) in ways {
            let opening = format!(r#"{{ "opening": "door.sliding", "x": 104, "to": "b"{slide} }}"#);
            let world = built(wall, out, &opening);
            let (entity, model) = leaf(&world, "func_door");
            let got = movedir(entity);
            assert!(got.distance(way) < 1e-5, "{wall}{slide}: {got}");
            // It fills its 48 × 108 doorway, in the middle of the wall.
            let size = model.maxs - model.mins;
            let expected = out.abs() * 4. + left.abs() * 48. + Vec3::Z * 108.;
            assert!(size.distance(expected) < 1e-3, "{wall}: {size}");
            let half = size.dot(way.abs()) / 2.;
            let (near, far) = hardware(model, out, -way);
            assert!(near > half - 4. && far < half && near < far);
            assert_depth(model, out, -2.28, 2.28);
            let centre = Vec3::new(128., 128., 54.) + out * 132.;
            assert_eq!(
                entity.get("origin").unwrap(),
                format!("{} {} {}", centre.x, centre.y, centre.z)
            );
        }
    }
}

/// A leaf takes the width and height its opening gives, and stands `depth` into the wall from the
/// face it is listed on, which the hole in the wall follows.
#[test]
fn an_opening_sets_its_size_and_depth() {
    for (wall, out, left) in WALLS {
        let opening = r#"{ "opening": "door.sliding", "x": 100, "width": 64, "height": 96, "depth": 3, "to": "b" }"#;
        let world = built(wall, out, opening);
        let (entity, model) = leaf(&world, "func_door");
        let size = model.maxs - model.mins;
        let expected = out.abs() * 4. + left.abs() * 64. + Vec3::Z * 96.;
        assert!(size.distance(expected) < 1e-3, "{wall}: {size}");
        // 132 is the middle of a door that starts 100 from the left end of the 256-unit wall.
        let centre = Vec3::new(128., 128., 48.) + out * 131. + left * (128. - 132.);
        let origin = format!("{} {} {}", centre.x, centre.y, centre.z);
        assert_eq!(entity.get("origin").unwrap(), origin, "{wall}");
    }
    // From the street the same depth is behind the facade's face.
    let rooms = r#"[{ "room_id": "a", "min": [-216, 0], "max": [-16, 256] }]"#;
    let window = r#"{ "opening": "window.wood", "x": 32, "y": 16, "depth": 5, "to": "a" }"#;
    let map = facade(window, 256, rooms);
    let mut world = World::default();
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&map]).unwrap();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let (glass, _) = leaf(&world, "func_breakable");
    assert!(glass.get("origin").unwrap().starts_with("-5 "));
    // A leaf that slides has to stay inside the 8-unit wall.
    let shallow = r#"[{ "opening": "door.sliding", "x": 100, "depth": 1, "to": "b" }]"#;
    let map = self::rooms("wall_max_x", Vec3::X, shallow);
    let Err(e) = MapExtensions::parse(DESCRIPTORS, &[&map]) else {
        panic!("accepted");
    };
    assert!(e.contains("it fits from 2 to 6"), "{e}");
}

#[test]
fn a_sash_tilts_its_top_into_the_room_that_lists_it() {
    for (wall, out, _) in WALLS {
        let opening = r#"{ "opening": "window.tilting", "x": 100, "y": 40, "to": "b" }"#;
        let world = built(wall, out, opening);
        let (entity, model) = leaf(&world, "func_door_rotating");
        let flags: u32 = entity.get("spawnflags").unwrap().parse().unwrap();
        let degrees: f32 = entity.get("distance").unwrap().parse().unwrap();
        assert_eq!(degrees, 15.);
        let axis = match flags & (64 | 128) {
            64 => Vec3::X,
            128 => Vec3::Y,
            _ => panic!("{wall}: turns about {flags}"),
        };
        assert_eq!(axis.dot(out), 0.);
        let sign = if flags & 2 != 0 { -1. } else { 1. };
        let top = Quat::from_axis_angle(axis, sign * degrees.to_radians()) * (Vec3::Z * 56.);
        assert!(top.dot(-out) > 14., "{wall}: the top goes to {top}");
        // Hinged on its lower edge, which stands on the casing, half its thickness in.
        assert_eq!((model.mins.z, model.maxs.z), (-1., 55.));
        assert!(entity.get("origin").unwrap().ends_with(" 45"));
        // Its glass is a breakable pane of its own that moves with it, 4 units inside its edges.
        let (glass, pane) = leaf(&world, "func_breakable");
        assert_eq!(glass.get("parentname"), entity.get("targetname"));
        assert!(glass.get("origin").unwrap().ends_with(" 72"));
        let size = pane.maxs - pane.mins;
        let expected = out.abs() * 0.4 + out.cross(Vec3::Z).abs() * 40. + Vec3::Z * 48.;
        assert!(size.distance(expected) < 1e-3, "{wall}: {size}");
        // The casing fills the opening and does not move. Its stop stands behind the closed
        // sash, on the side it does not open to, and over its edges.
        let (_, casing) = leaf(&world, "func_brush");
        let size = casing.maxs - casing.mins;
        let expected = out.abs() * 8. + out.cross(Vec3::Z).abs() * 56. + Vec3::Z * 64.;
        assert!(size.distance(expected) < 1e-3, "{wall}: {size}");
        let solid = |p: Vec3| {
            let inside =
                |b: &modkit_core::Brush| b.planes.iter().all(|q| q.normal.dot(p) <= q.distance);
            casing.brushes.iter().any(inside)
        };
        let left_of = |x: f32| out.cross(Vec3::Z) * x;
        assert!(solid(left_of(27.)) && !solid(left_of(23.5)));
        assert!(solid(left_of(23.5) + out * 2.) && !solid(left_of(23.5) - out * 2.));
        assert!(!solid(Vec3::ZERO) && !solid(out * 2.));
    }
}

/// In a facade that faces +x the sash still tilts into the room behind, and the door slides as
/// seen from the street, where the file lists it: left is -y.
#[test]
fn a_leaf_in_a_facade_slides_as_seen_from_the_street() {
    let map = |opening: &str| {
        facade(
            opening,
            256,
            "[{ \"room_id\": \"a\", \"min\": [-216, 0], \"max\": [-16, 256] }]",
        )
    };
    let built = |opening: &str| {
        let mut world = World::default();
        let extensions = MapExtensions::parse(DESCRIPTORS, &[&map(opening)]).unwrap();
        extensions
            .dark()
            .extend("hl2", "m", &mut world, &crate::NO_MODELS);
        world
    };
    let world = built(r#"{ "opening": "door.sliding", "x": 104, "to": "a" }"#);
    let (door, _) = leaf(&world, "func_door");
    assert!(movedir(door).distance(Vec3::NEG_Y) < 1e-5);
    assert_eq!(door.get("origin"), Some("-8 128 54"));
    let world = built(r#"{ "opening": "window.tilting", "x": 100, "y": 40, "to": "a" }"#);
    let (sash, _) = leaf(&world, "func_door_rotating");
    // About +y, backwards: the top goes to -x, into the room.
    let flags: u32 = sash.get("spawnflags").unwrap().parse().unwrap();
    assert_eq!(flags & (2 | 64 | 128), 2 | 128);
}

/// A leaf listed with a size fills its opening at that size, and the wall keeps its material.
#[test]
fn a_leaf_takes_the_size_the_file_gives() {
    let window = r#"{ "opening": "window.tilting.narrow", "x": 32, "y": 16, "width": 64, "height": 96, "to": "a" }"#;
    let rooms = r#"[{ "room_id": "a", "min": [-216, 100], "max": [-16, 300] }]"#;
    let map = |opening: &str| facade(opening, 128, rooms).replace("[0, 0, 0]", "[0, 128, 0]");
    let mut world = World::default();
    let wall = Aabb {
        min: Vec3::new(-16., 0., 0.),
        max: Vec3::new(0., 384., 128.),
    };
    let texture = Texture::default();
    brush::add(&mut world, wall, &Sides::all("brick/wall", texture), 1);
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&map(window)]).unwrap();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let of = |class: &str| world.entities.iter().filter(|e| e.class() == class).count();
    assert_eq!((of("func_brush"), of("func_door_rotating")), (1, 1));
    // The window is 64 × 96, 16 above the ground: the frame fills it, the sash what
    // the frame leaves.
    let (frame, casing) = leaf(&world, "func_brush");
    assert_eq!(casing.maxs - casing.mins, Vec3::new(8., 64., 96.));
    assert_eq!(frame.get("origin"), Some("-8 192 64"));
    let (entity, model) = leaf(&world, "func_door_rotating");
    assert_eq!(model.maxs - model.mins, Vec3::new(2., 60., 92.));
    assert_eq!(entity.get("origin"), Some("-8 192 19"));
    // Its room is behind this facade, on the -x side.
    assert_depth(model, Vec3::X, -3.2, -1.18);
    assert!(world.surfaces.iter().any(|s| s.material == "brick/wall"));

    let refused = |from: &str, to: &str| {
        let map = map(&window.replace(from, to));
        match MapExtensions::parse(DESCRIPTORS, &[&map]) {
            Ok(_) => panic!("accepted: {map}"),
            Err(e) => e,
        }
    };
    let e = refused("window.tilting.narrow", "nope");
    assert!(
        e.contains("b/facades/f/openings/0: unknown opening nope"),
        "{e}"
    );
    let e = refused(r#""width": 64,"#, "");
    assert!(e.contains("needs a width and a height"), "{e}");
    let e = refused(r#""width": 64"#, r#""width": 8"#);
    assert!(e.contains("does not fit 8 by 96"), "{e}");
    let e = refused("window.tilting.narrow", "door.plain");
    assert!(
        e.contains("models, which keep their size: 48 wide and 108 high"),
        "{e}"
    );
    for depth in ["-1", "17"] {
        let e = refused(r#""y": 16"#, &format!(r#""y": 16, "depth": {depth}"#));
        assert!(e.contains("it fits from 0 to 16"), "{e}");
    }
}

/// A sash is four solid bars around a pane one can see and not walk through.
#[test]
fn a_sash_is_a_frame_around_glass() {
    let opening = r#"{ "opening": "window.tilting", "x": 100, "y": 40, "to": "b" }"#;
    let world = built("wall_max_x", Vec3::X, opening);
    let (_, model) = leaf(&world, "func_door_rotating");
    let contents: Vec<u32> = model.brushes.iter().map(|b| b.contents).collect();
    assert_eq!(contents, [1, 1, 1, 1]);
    let (_, glass) = leaf(&world, "func_breakable");
    assert_eq!(glass.brushes[0].contents, 0x1000_0002);
    let area = |model: &BrushModel, material: &str| -> f32 {
        (model
            .surfaces
            .iter()
            .filter(|s| s.material.starts_with(material)))
        .flat_map(|s| s.indices.chunks(3).map(move |t| (s, t)))
        .map(|(s, t)| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| s.vertices[i as usize].position);
            (b - a).cross(c - a).length() / 2.
        })
        .sum()
    };
    // Two panes of 40 × 48; the frame's faces around them, its outer and its inner edges.
    assert!((area(glass, CLEAR_GLASS) - 2. * 40. * 48.).abs() < 0.1);
    let frame = 2. * (48. * 56. - 40. * 48.) + 2. * 2. * (48. + 56.) + 2. * 2. * (40. + 48.);
    assert!((area(model, "wood/") - frame).abs() < 0.1);
    // Wound clockwise seen from the front, as compiled faces are.
    for s in &model.surfaces {
        for t in s.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| s.vertices[i as usize].position);
            let normal = s.vertices[t[0] as usize].normal;
            assert!((b - a).cross(c - a).dot(normal) < 0., "a face looks inward");
        }
    }
}

/// The picture on a sliding door is upright and reads left to right on both sides.
#[test]
fn a_picture_is_upright_and_unmirrored_on_both_sides() {
    for (wall, out, _) in WALLS {
        let opening = r#"{ "opening": "door.sliding", "x": 104, "to": "b" }"#;
        let world = built(wall, out, opening);
        let (_, model) = leaf(&world, "func_door");
        let pictured = model
            .surfaces
            .iter()
            .filter(|s| s.material.contains("door"));
        let mut sides = 0;
        for face in pictured {
            sides += 1;
            let right = (-face.vertices[0].normal).cross(Vec3::Z);
            for v in &face.vertices {
                let (u, top) = (v.position.dot(right) > 0., v.position.z > 0.);
                let expected = [
                    if u { 208.5 } else { 15.5 } / 256.,
                    if top { 80. } else { 512. } / 512.,
                ];
                assert!(v.uv.distance(expected.into()) < 1e-4, "{wall}: {:?}", v.uv);
            }
        }
        assert_eq!(sides, 2);
    }
}

/// A leaf is lit where it stands closed: its side to the lamp's room is brighter than the one
/// to the dark room, and the room's own faces are left as they were.
#[test]
fn a_leaf_is_lit_with_the_rooms() {
    let opening = r#"{ "opening": "door.sliding", "x": 104, "to": "b" }"#;
    let world = built("wall_max_x", Vec3::X, opening);
    let (_, model) = leaf(&world, "func_door");
    assert!(model.surfaces.iter().all(|s| s.lightmap.is_some()));
    let side = |sign: f32| {
        let mut faces = model.surfaces.iter();
        faces.find(|s| s.vertices[0].normal.x == sign).unwrap()
    };
    let spot = |sign: f32| {
        side(sign)
            .vertices
            .iter()
            .map(|v| v.light_uv)
            .collect::<Vec<_>>()
    };
    assert_ne!(spot(-1.), spot(1.));
    let doors = |s: &&modkit_core::Surface| s.material.contains("metaldoor");
    assert_eq!(world.surfaces.iter().filter(doors).count(), 0);
}

/// A pane is lit as a compiled one is, so that it looks the same after a load and a live change.
#[test]
fn a_pane_is_lit_with_the_rooms() {
    let opening = r#"{ "opening": "door.sliding", "x": 104, "to": "b",
        "windows": [{ "x": 16, "y": 60, "width": 12, "height": 20, "glass": "glass.window" }] }"#;
    let world = built("wall_max_x", Vec3::X, opening);
    let (_, pane) = leaf(&world, "func_breakable");
    assert_eq!(pane.surfaces.len(), 2);
    assert!(pane.surfaces.iter().all(|s| s.lightmap.is_some()));
}

#[test]
fn a_layout_cannot_slide_a_door_where_it_does_not_fit() {
    let error = |openings: &str| {
        let map = rooms("wall_max_x", Vec3::X, openings);
        match MapExtensions::parse(DESCRIPTORS, &[&map]) {
            Ok(_) => panic!("accepted: {openings}"),
            Err(e) => e,
        }
    };
    let e = error(r#"[{ "opening": "door.plain", "x": 104, "to": "b", "slide": "up" }]"#);
    assert!(e.contains("has no leaf that slides"), "{e}");
    let e = error(r#"[{ "opening": "door.sliding", "x": 32, "to": "b" }]"#);
    assert!(e.contains("slides out of the 256-unit wall"), "{e}");
    let e = error(
        r#"[{ "opening": "door.sliding", "x": 132, "to": "b" }, { "opening": "door.plain", "x": 72, "to": "b" }]"#,
    );
    assert!(
        e.ends_with("slides into b/g/a/wall_max_x/openings/1"),
        "{e}"
    );
}

/// Up and down reach the next storeys: not into a doorway there, nor into a room that lies
/// across the wall's line, but fine where the wall goes on.
#[test]
fn a_door_cannot_slide_into_the_next_storey() {
    let result = |upper: &str| {
        let door = r#"[{ "opening": "door.sliding", "x": 104, "to": "b", "slide": "up" }]"#;
        let map = rooms("wall_max_x", Vec3::X, door);
        let ground = map.strip_suffix("] }] }").unwrap();
        let storey = format!(r#"{{ "storey_id": "u", "z": [136, 264], "rooms": {upper} }}"#);
        let map = format!("{ground}, {storey} ] }}] }}");
        MapExtensions::parse(DESCRIPTORS, &[&map]).map(|_| ())
    };
    let (c, d) = (
        r#"{ "room_id": "c", "min": [0, 0], "max": [256, 256]"#,
        r#"{ "room_id": "d", "min": [264, 0], "max": [520, 256] }"#,
    );
    assert_eq!(result(&format!("[{c} }}, {d}]")), Ok(()));
    let doorway =
        r#""wall_max_x": { "openings": [{ "opening": "door.plain", "x": 104, "to": "d" }] }"#;
    let e = result(&format!("[{c}, {doorway} }}, {d}]")).unwrap_err();
    assert!(
        e.ends_with("slides into b/u/c/wall_max_x/openings/0"),
        "{e}"
    );
    let wide = r#"[{ "room_id": "c", "min": [0, 0], "max": [520, 256] }]"#;
    let e = result(wide).unwrap_err();
    assert!(e.ends_with("slides into the room c"), "{e}");
}

/// A door or a window turns about any edge, as seen from where it is listed, and its opposite edge
/// comes into the room that lists it, as far as the file says.
#[test]
fn a_leaf_turns_about_the_edge_the_file_names() {
    for (wall, out, left) in WALLS {
        for (kit, inset) in [("door.hinged", 0.), ("window.tilting", 4.)] {
            for (hinge, to_hinge) in [
                ("left", left),
                ("right", -left),
                ("bottom", Vec3::NEG_Z),
                ("top", Vec3::Z),
            ] {
                let opening = format!(
                    r#"{{ "opening": "{kit}", "x": 100, "y": 10, "width": 40, "height": 100, "to": "b", "hinge": "{hinge}", "turn": 60 }}"#
                );
                let world = built(wall, out, &opening);
                let (entity, model) = leaf(&world, "func_door_rotating");
                let what = format!("{wall} {kit} {hinge}");
                let size = model.maxs - model.mins;
                let (width, height) = (40. - 2. * inset, 100. - 2. * inset);
                let expected = out.abs() * 2. + left.abs() * width + Vec3::Z * height;
                assert!(size.distance(expected) < 1e-3, "{what}: {size}");
                // The middle of the opening is 120 from the left end of the 256-unit wall.
                let origin = modkit_core::parse_vec3(entity.get("origin").unwrap()).unwrap();
                let middle = origin + (model.mins + model.maxs) / 2.;
                let expected = Vec3::new(128., 128., 60.) + out * 132. + left * (128. - 120.);
                assert!(middle.distance(expected) < 1e-3, "{what}: {middle}");
                let long = size.dot(to_hinge.abs());
                let (near, far) = hardware(model, out, -to_hinge);
                if kit == "window.tilting" {
                    // The grip reaches 4.5 inward from a plate 2 units from the free edge.
                    assert!((near - (long / 2. - 6.5)).abs() < 1e-4);
                    assert!((far - (long / 2. - 1.2)).abs() < 1e-4);
                    assert_depth(model, out, -3.2, -1.18);
                } else {
                    assert!(near > far, "painted door has extra hardware");
                }
                let line = expected + to_hinge * (long / 2. - 1.);
                assert!(origin.distance(line) < 1e-3, "{what}: {origin}");

                let flags: u32 = entity.get("spawnflags").unwrap().parse().unwrap();
                assert_eq!(flags & !(2 | 64 | 128), 304);
                assert_eq!(entity.get("distance"), Some("60"));
                let axis = match flags & (64 | 128) {
                    64 => Vec3::X,
                    128 => Vec3::Y,
                    _ => Vec3::Z,
                };
                let way = if flags & 2 != 0 { -1f32 } else { 1. };
                let open = Quat::from_axis_angle(axis, way * 60f32.to_radians());
                let free = open * -to_hinge;
                let expected = -to_hinge * 0.5 - out * 60f32.to_radians().sin();
                assert!(free.distance(expected) < 1e-3, "{what}: {free}");
            }
        }
    }
}

/// A turning leaf opens into the room that lists it by default, out of it with "out", and
/// away from its opener with "both".
#[test]
fn a_leaf_turns_in_out_or_away_from_whoever_opens_it() {
    for (wall, out, left) in WALLS {
        for (hinge, to_hinge) in [
            ("left", left),
            ("right", -left),
            ("bottom", Vec3::NEG_Z),
            ("top", Vec3::Z),
        ] {
            let leaf_opening = |opens: &str| {
                let opening = format!(
                    r#"{{ "opening": "door.hinged", "x": 100, "y": 10, "width": 40, "height": 100, "to": "b", "hinge": "{hinge}", "turn": 60, "opens": "{opens}" }}"#
                );
                let world = built(wall, out, &opening);
                let (entity, _) = leaf(&world, "func_door_rotating");
                let flags: u32 = entity.get("spawnflags").unwrap().parse().unwrap();
                let axis = match flags & (64 | 128) {
                    64 => Vec3::X,
                    128 => Vec3::Y,
                    _ => Vec3::Z,
                };
                let way = if flags & 2 != 0 { -1f32 } else { 1. };
                let open = Quat::from_axis_angle(axis, way * 60f32.to_radians());
                let away = entity.get("opens_away").map(str::to_owned);
                (open * -to_hinge, flags, away)
            };
            let (inside, in_flags, _) = leaf_opening("in");
            let (outside, out_flags, away) = leaf_opening("out");
            assert!(inside.dot(out) < 0., "{wall} {hinge}: {inside}");
            assert!(outside.dot(out) > 0., "{wall} {hinge}: {outside}");
            assert_ne!(in_flags & 2, out_flags & 2, "{wall} {hinge}");
            assert_eq!(away, None, "{wall} {hinge}");
            let (_, flags, away) = leaf_opening("both");
            assert_eq!(away.as_deref(), Some("1"), "{wall} {hinge}");
            assert_eq!(flags & 16, 0, "{wall} {hinge}");
            assert_eq!(flags & 2, 0, "{wall} {hinge}");
        }
    }
}

/// Its handle is painted across from its hinges, on both faces.
#[test]
fn a_hinged_door_has_its_handle_across_from_the_hinges() {
    for (wall, out, left) in WALLS {
        for (hinge, to_hinge) in [("left", left), ("right", -left)] {
            let opening = format!(
                r#"{{ "opening": "door.hinged", "x": 100, "to": "b", "hinge": "{hinge}" }}"#
            );
            let world = built(wall, out, &opening);
            let (_, model) = leaf(&world, "func_door_rotating");
            let faces = model.surfaces.iter();
            let faces = faces.filter(|s| s.vertices[0].normal.dot(out).abs() > 0.9);
            let mut seen = 0;
            for face in faces {
                let u = |towards: Vec3| {
                    let along = |v: &modkit_core::Vertex| v.position.dot(towards);
                    let far = face.vertices.iter();
                    let far = far.max_by(|a, b| along(a).total_cmp(&along(b)));
                    far.unwrap().uv.x
                };
                // The picture has its handle on the right.
                assert!(u(-to_hinge) > u(to_hinge), "{wall} {hinge}");
                seen += 1;
            }
            assert_eq!(seen, 2);
        }
    }
}

/// Panes stand where the file says, from the door's bottom left corner as seen from where it is
/// listed: each breaks on its own and moves with the door, whose picture goes on around them.
#[test]
fn a_door_has_the_windows_the_file_lists() {
    for (wall, out, left) in WALLS {
        let opening = r#"{ "opening": "door.hinged", "x": 100, "width": 40, "height": 100, "to": "b", "windows": [
            { "x": 4, "y": 50, "width": 10, "height": 30 },
            { "x": 20, "y": 60, "width": 12, "height": 20, "glass": "glass.frosted" } ] }"#;
        let world = built(wall, out, opening);
        let (door, model) = leaf(&world, "func_door_rotating");
        let corner = Vec3::new(128., 128., 0.) + out * 132. + left * (128. - 100.);
        let panes: Vec<_> = (world.entities.iter())
            .filter(|e| e.class() == "func_breakable")
            .collect();
        let expected = [
            (Vec2::new(9., 65.), Vec2::new(10., 30.), CLEAR_GLASS),
            (
                Vec2::new(26., 70.),
                Vec2::new(12., 20.),
                "models/props_c17/frostedglass_01a",
            ),
        ];
        assert_eq!(panes.len(), 2);
        assert_ne!(panes[0].get("targetname"), panes[1].get("targetname"));
        for (pane, (at, size, material)) in panes.iter().zip(expected) {
            assert_eq!(pane.get("parentname"), door.get("targetname"));
            let origin = modkit_core::parse_vec3(pane.get("origin").unwrap()).unwrap();
            let middle = corner - left * at.x + Vec3::Z * at.y;
            assert!(origin.distance(middle) < 1e-3, "{wall}: {origin}");
            let id: usize = pane.get("model").unwrap()[1..].parse().unwrap();
            let glass = world.brush_models.iter().find(|m| m.id == id).unwrap();
            let expected = out.abs() * 0.4 + left.abs() * size.x + Vec3::Z * size.y;
            assert!((glass.maxs - glass.mins).distance(expected) < 1e-3);
            assert_eq!(glass.surfaces[0].material, material);
        }
        // One can see through the panes and not through the rest.
        let origin = modkit_core::parse_vec3(door.get("origin").unwrap()).unwrap();
        let solid = |x: f32, y: f32| {
            let p = corner - left * x + Vec3::Z * y - origin;
            let inside =
                |b: &modkit_core::Brush| b.planes.iter().all(|q| q.normal.dot(p) <= q.distance);
            model.brushes.iter().any(inside)
        };
        assert!(!solid(9., 65.) && !solid(26., 70.));
        assert!(solid(17., 65.) && solid(26., 55.) && solid(2., 65.) && solid(9., 90.));
        // The picture is one over all the parts of a face.
        let parts = (model.surfaces.iter()).filter(|s| s.material.contains("door"));
        let mut seen = 0;
        for v in parts
            .filter(|s| s.vertices[0].normal.dot(out) < 0.)
            .flat_map(|s| &s.vertices)
        {
            let x = (corner - origin - v.position).dot(left);
            let expected = Vec2::new(
                (18. + x / 40. * 188.) / 256.,
                (512. - (v.position.z + origin.z) / 100. * 428.) / 512.,
            );
            assert!(
                v.uv.distance(expected) < 1e-3,
                "{wall}: {:?} {expected}",
                v.uv
            );
            seen += 1;
        }
        assert!(seen > 4);
    }
}

#[test]
fn a_leaf_takes_only_what_fits_it() {
    let parse = |opening: &str, key: &str| {
        let o = format!(r#"[{{ "opening": "{opening}", "x": 104, "to": "b", {key} }}]"#);
        MapExtensions::parse(DESCRIPTORS, &[&rooms("wall_max_x", Vec3::X, &o)])
    };
    let window = |x: f32, width: f32, more: &str| {
        format!(r#"{{ "x": {x}, "y": 20, "width": {width}, "height": 20{more} }}"#)
    };
    let windows = |list: &str| format!(r#""windows": [{list}]"#);
    assert!(parse("door.hinged", r#""turn": 45, "hinge": "top""#).is_ok());
    assert!(parse("door.sliding", &windows(&window(10., 20., ""))).is_ok());
    let two = format!("{}, {}", window(10., 20., ""), window(25., 10., ""));
    for (opening, key, expected) in [
        (
            "door.hinged",
            r#""turn": 0"#,
            "turn 0: it opens by up to 90",
        ),
        (
            "window.tilting",
            r#""turn": 91"#,
            "turn 91: it opens by up to 90",
        ),
        ("door.hinged", r#""slide": "up""#, "has no leaf that slides"),
        (
            "door.sliding",
            r#""hinge": "left""#,
            "has no leaf that turns",
        ),
        ("door.plain", r#""turn": 45"#, "has no leaf that turns"),
        ("door.plain", r#""opens": "in""#, "has no leaf that turns"),
        (
            "door.plain",
            &windows(&window(10., 20., "")),
            "has no leaf to put a window in",
        ),
        ("window.tilting", r#""windows": []"#, "has panes of its own"),
        (
            "door.hinged",
            r#""glass": "glass.frosted""#,
            "is not a window",
        ),
        ("door.plain", r#""angle": 90"#, "is not a window"),
        ("window.tilting", r#""glass": "nope""#, "unknown glass nope"),
        (
            "door.hinged",
            &windows(&window(30., 20., "")),
            "does not fit inside the leaf, 48 by 108",
        ),
        ("door.hinged", &windows(&two), "lies over another"),
        (
            "door.hinged",
            &windows(&window(10., 20., r#", "glass": "nope""#)),
            "unknown glass nope",
        ),
    ] {
        let e = parse(opening, key).err().expect("refused");
        assert!(e.contains(expected), "{e}");
    }
}

/// An angle turns the glass of one pane clockwise as seen from where it is listed, and the ribs of
/// its two faces run the same way.
#[test]
fn the_glass_of_a_pane_turns_by_degrees() {
    for (wall, out, left) in WALLS {
        // Ribs stand along v: which way is that, from the side that lists the door?
        for (angle, ribs) in [
            (0., [0., 1.]),
            (90., [1., 0.]),
            (30., [0.5, 0.75_f32.sqrt()]),
        ] {
            let opening = format!(
                r#"{{ "opening": "door.hinged", "x": 100, "width": 40, "height": 100, "to": "b", "windows": [
                {{ "x": 4, "y": 20, "width": 20, "height": 60, "angle": {angle} }} ] }}"#
            );
            let world = built(wall, out, &opening);
            let (_, pane) = leaf(&world, "func_breakable");
            let along = -left * ribs[0] + Vec3::Z * ribs[1];
            assert_eq!(pane.surfaces.len(), 2);
            for face in &pane.surfaces {
                // How u changes along the ribs, by the face's two edges from one corner.
                let [a, b, c] = [0, 1, 2].map(|i| &face.vertices[face.indices[i] as usize]);
                let (e, f) = (b.position - a.position, c.position - a.position);
                let (ee, ef, ff) = (e.dot(e), e.dot(f), f.dot(f));
                let (de, df) = (along.dot(e), along.dot(f));
                let across = ee * ff - ef * ef;
                let (s, t) = ((de * ff - df * ef) / across, (df * ee - de * ef) / across);
                let u = (b.uv.x - a.uv.x) * s + (c.uv.x - a.uv.x) * t;
                assert!(u.abs() < 1e-4, "{wall} {angle}: {u}");
            }
        }
    }
}

#[test]
fn only_handle_faces_change_and_they_are_lit_with_the_leaf() {
    let build = |extra: &str| {
        built(
            "wall_max_x",
            Vec3::X,
            &format!(r#"{{"opening":"door.hinged","x":104,"to":"b"{extra}}}"#),
        )
    };
    let paint = build("");
    let off = build(r#","handle":false"#);
    let on = build(r#","handle":true"#);
    let (before, bare) = leaf(&off, "func_door_rotating");
    let (_, original) = leaf(&paint, "func_door_rotating");
    let (after, fitted) = leaf(&on, "func_door_rotating");
    assert_eq!(
        serde_json::to_value(original).unwrap(),
        serde_json::to_value(bare).unwrap()
    );
    assert_eq!(before.properties, after.properties);
    assert_eq!(bare.mins, fitted.mins);
    assert_eq!(bare.maxs, fitted.maxs);
    assert_eq!(
        serde_json::to_value(&bare.brushes).unwrap(),
        serde_json::to_value(&fitted.brushes).unwrap()
    );
    let extra = &fitted.surfaces[bare.surfaces.len()..];
    assert!(!extra.is_empty());
    assert!(extra.iter().all(|s| s.lightmap.is_some()));
}

#[test]
fn a_placement_overrides_only_the_handle_fields_it_names() {
    let mut kits = DESCRIPTORS.to_vec();
    kits.push(r#"{"id":"turn","use":"hinged","handle":{"at":22,"sides":"room","inset":4}}"#);
    kits.push(r#"{"id":"swing","kind":"opening","leaf":"turn","width":48,"height":108,"handle":{"angle":90}}"#);
    let map = rooms(
        "wall_max_x",
        Vec3::X,
        r#"[{"opening":"swing","x":104,"to":"b","handle":{"at":44}}]"#,
    );
    let mut world = World::default();
    MapExtensions::parse(&kits, &[&map]).unwrap().dark().extend(
        "hl2",
        "m",
        &mut world,
        &crate::NO_MODELS,
    );
    let (_, model) = leaf(&world, "func_door_rotating");
    assert_depth(model, Vec3::X, -3.85, -1.22);
    // Right edge, four units in. Clockwise from left is up.
    let (a, b) = hardware(model, Vec3::X, Vec3::Y);
    assert!((a + 22.4).abs() < 1e-4 && (b + 17.6).abs() < 1e-4);
    let (a, b) = hardware(model, Vec3::X, Vec3::Z);
    assert!((a + 11.2).abs() < 1e-4 && (b + 4.2).abs() < 1e-4);
}

#[test]
fn a_handle_needs_a_moving_leaf_and_model_hardware_has_no_placement() {
    for (id, choice, why) in [
        ("passage", "true", "moving leaf"),
        ("glass.window", "false", "moving leaf"),
        ("window.arched", "true", "moving leaf"),
        ("door.plain", r#"{"at":44}"#, "position"),
        ("door.plain", r#""handle.knob""#, "push_bar"),
        ("door.hinged", r#"{"at":113}"#, "at"),
        ("door.hinged", r#"{"inset":-1}"#, "inset"),
        ("door.hinged", r#"{"fixture":"armchair"}"#, "boxes"),
        ("door.hinged", r#"{"fixture":"bad"}"#, "unknown handle"),
        ("door.hinged", r#"{"angel":0}"#, "angel"),
    ] {
        let opening = format!(
            r#"[{{"opening":"{id}","width":48,"height":108,"x":104,"to":"b","handle":{choice}}}]"#
        );
        let map = rooms("wall_max_x", Vec3::X, &opening);
        let Err(e) = MapExtensions::parse(DESCRIPTORS, &[&map]) else {
            panic!("accepted {opening}")
        };
        assert!(e.contains(why), "{opening}: {e}");
    }
}

#[test]
#[ignore = "needs the owned installation"]
fn model_handle_selects_the_installed_body_on_every_leaf() {
    use source_assets::{install, models, vpk::Vfs};
    let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
    for (id, count) in [("door.plain", 1), ("door.frosted", 2)] {
        for (value, expected) in [("false", 0), (r#""lever""#, 1), (r#""push_bar""#, 2)] {
            let opening = format!(r#"{{"opening":"{id}","x":96,"to":"b","handle":{value}}}"#);
            let world = built("wall_max_x", Vec3::X, &opening);
            let doors = world
                .entities
                .iter()
                .filter(|e| e.class() == "prop_door_rotating");
            assert_eq!(doors.clone().count(), count);
            for e in doors {
                let path = e.get("model").unwrap();
                assert_eq!(
                    models::entity_body(&vfs, e, 0, path),
                    expected,
                    "{id} {value}"
                );
            }
        }
    }
}
