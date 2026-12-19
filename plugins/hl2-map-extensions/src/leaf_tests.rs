//! Moving leaves: which way they slide and tilt on every wall, what a layout may not ask of
//! them, how they are built and how they are lit.

use crate::geometry::Aabb;
use crate::{DESCRIPTORS, MapExtensions};
use glam::{EulerRot, Quat, Vec3};
use hl2_map_edit::brush::{self, Sides, Texture};
use modkit_core::world_extension::WorldExtension;
use modkit_core::{BrushModel, Entity, World};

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
    extensions.extend("hl2", "m", &mut world);
    world
}

fn leaf<'a>(world: &'a World, class: &str) -> (&'a Entity, &'a BrushModel) {
    let entity = world.entities.iter().find(|e| e.class() == class).unwrap();
    let id: usize = entity.get("model").unwrap()[1..].parse().unwrap();
    let model = world.brush_models.iter().find(|m| m.id == id).unwrap();
    (entity, model)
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
    extensions.extend("hl2", "m", &mut world);
    let (glass, _) = leaf(&world, "func_breakable");
    assert!(glass.get("origin").unwrap().starts_with("-5 "));
    // A leaf that slides has to stay inside the 8-unit wall.
    let shallow = r#"[{ "opening": "door.sliding", "x": 100, "depth": 1, "to": "b" }]"#;
    let map = self::rooms("wall_max_x", Vec3::X, shallow);
    let Err(e) = MapExtensions::parse(DESCRIPTORS, &[&map]) else {
        panic!("accepted");
    };
    assert!(e.contains("only from 2 to 6"), "{e}");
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
        // Hinged on its lower edge, which stands on the casing.
        assert_eq!((model.mins.z, model.maxs.z), (0., 56.));
        assert!(entity.get("origin").unwrap().ends_with(" 44"));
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

/// An opening may set how far its window tilts; only one that tilts takes an angle.
#[test]
fn a_window_tilts_as_far_as_the_file_says() {
    let set = |opening: &str, tilt: &str| {
        let opening =
            format!(r#"{{ "opening": "{opening}", "x": 104, "to": "b", "tilt": {tilt} }}"#);
        rooms("wall_max_x", Vec3::X, &format!("[{opening}]"))
    };
    let parse = |map: &str| MapExtensions::parse(DESCRIPTORS, &[map]);
    let extensions = parse(&set("window.tilting", "10")).unwrap();
    let mut world = World::default();
    extensions.extend("hl2", "m", &mut world);
    let (entity, _) = leaf(&world, "func_door_rotating");
    assert_eq!(entity.get("distance").unwrap(), "10");
    for (opening, tilt, expected) in [
        (
            "window.tilting",
            "0",
            "tilt 0: it opens by up to 90 degrees",
        ),
        (
            "window.tilting",
            "91",
            "tilt 91: it opens by up to 90 degrees",
        ),
        ("door.sliding", "10", "door.sliding has no leaf that tilts"),
    ] {
        let Err(e) = parse(&set(opening, tilt)) else {
            panic!("accepted {opening} at {tilt}");
        };
        assert!(e.contains(expected), "{e}");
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
        extensions.extend("hl2", "m", &mut world);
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
    let window = r#"{ "opening": "window.tilting.narrow.sash", "x": 32, "y": 16, "width": 64, "height": 96, "to": "a" }"#;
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
    extensions.extend("hl2", "m", &mut world);
    let of = |class: &str| world.entities.iter().filter(|e| e.class() == class).count();
    assert_eq!((of("func_brush"), of("func_door_rotating")), (1, 1));
    // The window is 64 × 96, 16 above the ground: the frame fills it, the sash what
    // the frame leaves.
    let (frame, casing) = leaf(&world, "func_brush");
    assert_eq!(casing.maxs - casing.mins, Vec3::new(8., 64., 96.));
    assert_eq!(frame.get("origin"), Some("-8 192 64"));
    let (entity, model) = leaf(&world, "func_door_rotating");
    assert_eq!(model.maxs - model.mins, Vec3::new(2., 60., 92.));
    assert_eq!(entity.get("origin"), Some("-8 192 18"));
    assert!(world.surfaces.iter().any(|s| s.material == "brick/wall"));

    let refused = |from: &str, to: &str| {
        let map = map(&window.replace(from, to));
        match MapExtensions::parse(DESCRIPTORS, &[&map]) {
            Ok(_) => panic!("accepted: {map}"),
            Err(e) => e,
        }
    };
    let e = refused("window.tilting.narrow.sash", "nope");
    assert!(
        e.contains("b/facades/f/openings/0: unknown opening nope"),
        "{e}"
    );
    let e = refused(r#""width": 64,"#, "");
    assert!(e.contains("needs a width and a height"), "{e}");
    let e = refused(r#""width": 64"#, r#""width": 8"#);
    assert!(e.contains("does not fit 8 by 96"), "{e}");
    let e = refused("window.tilting.narrow.sash", "door.plain");
    assert!(
        e.contains("models, which keep their size: 48 wide and 108 high"),
        "{e}"
    );
    for depth in ["-1", "17"] {
        let e = refused(r#""y": 16"#, &format!(r#""y": 16, "depth": {depth}"#));
        assert!(e.contains("is not in the wall, 16 units thick"), "{e}");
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
    assert_eq!(glass.brushes[0].contents, 2);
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
    assert!((area(glass, "glass/") - 2. * 40. * 48.).abs() < 0.1);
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
