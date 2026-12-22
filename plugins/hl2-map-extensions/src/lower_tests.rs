//! The building tree: the style cascade, facade binding, and load errors naming their path.

use crate::{Catalog, format, lower, plan};
use glam::{Vec2, Vec3};

const DESCRIPTORS: &[&str] = &[
    include_str!("../entities/handles.json"),
    r#"{ "id":"pane", "kind":"glass", "classname":"func_breakable", "material":"glass/pane", "thickness":0.4 }"#,
    r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "brick", "kind": "panel", "material": "brick/b", "thickness": 4, "repeat": 128 }"#,
    r#"{ "id": "tile", "kind": "panel", "material": "tile/t", "thickness": 2, "repeat": 64 }"#,
    r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#,
    r#"{ "id": "leaf", "kind": "leaf", "classname": "func_door_rotating", "thickness": 2, "edge": "w",
        "motion": { "turn": { "hinge": "left", "degrees": 90 } } }"#,
    r#"{ "id": "cased", "kind": "window", "glass": "pane", "frame": { "panel": "w", "width": 4, "depth": 2 },
        "casing": { "panel": "w", "width": 2, "depth": 5, "stop": 1 },
        "motion": { "turn": { "hinge": "left", "degrees": 90 } } }"#,
    r#"{ "id": "arched", "kind": "window", "shape": { "arch": { "rise": 12 } }, "glass": "pane",
        "frame": { "panel": "w", "width": 1.5, "depth": 2 }, "grid": { "columns": 3, "rows": 3 } }"#,
    r#"{ "id": "d", "kind": "opening", "width": 48, "height": 100 }"#,
    r#"{ "id": "e", "kind": "entity", "classname": "prop_dynamic", "offset": [0, 0, 0] }"#,
    r#"{ "id": "door", "kind": "opening", "width": 48, "height": 100, "entities": ["e"] }"#,
];

/// A building with `facades` and one storey of `rooms` (JSON arrays), `style` on the building.
fn map(style: &str, facades: &str, rooms: &str) -> String {
    format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "r", "style": {style},
            "facades": {facades}, "storeys": [{{ "storey_id": "g", "z": [0, 128], "rooms": {rooms} }}] }}] }}"#
    )
}

fn lowered(text: &str) -> Result<plan::Building, String> {
    let file: format::MapExtension = crate::json::parse(text).map_err(|e| e.to_string())?;
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    lower::building(&file.buildings, file.buildings.len() - 1, &catalog)
}

fn error(text: &str) -> String {
    match lowered(text) {
        Ok(_) => panic!("accepted: {text}"),
        Err(e) => e,
    }
}

const ROOM: &str = r#"{ "room_id": "a", "min": [0, 0], "max": [64, 64] }"#;

#[test]
fn styles_cascade_and_a_surface_overrides_them() {
    let rooms = r#"[
      { "room_id": "a", "min": [0, 0], "max": [64, 64], "style": { "floor": "tile" },
        "wall_max_x": { "panel": "w", "thickness": 16 } },
      { "room_id": "c", "min": [100, 0], "max": [164, 64], "ceiling": { "panel": "tile" } } ]"#;
    let b = lowered(&map(r#"{ "walls": "brick", "thickness": 6 }"#, "[]", rooms)).unwrap();
    let [a, c] = &b.storeys[0].rooms[..] else {
        panic!("two rooms")
    };
    // The kit's floor and ceiling, the building's walls and thickness; the room's floor style
    // and its own +x wall.
    assert_eq!(
        (a.panels.floor.as_str(), a.panels.ceiling.as_str()),
        ("tile", "w")
    );
    assert_eq!(a.panels.wall(0, true), &("brick".to_owned(), 6.));
    assert_eq!(a.panels.wall(0, false), &("w".to_owned(), 16.));
    assert_eq!(
        (c.panels.floor.as_str(), c.panels.ceiling.as_str()),
        ("w", "tile")
    );
    // Without a thickness anywhere a wall takes its panel's.
    let b = lowered(&map(r#"{ "walls": "brick" }"#, "[]", &format!("[{ROOM}]"))).unwrap();
    assert_eq!(
        b.storeys[0].rooms[0].panels.wall(1, true),
        &("brick".to_owned(), 4.)
    );
}

/// On every side of a building, a facade's `x` runs to the right and up from its bottom left
/// corner as the street sees it, and its opening ends at the wall of the room it names.
#[test]
fn facade_openings_are_measured_from_the_street_on_every_side() {
    // Facing, corner, and where a 10-unit step to the right from the corner leads.
    let sides = [
        (0, [72, 0, 0], [72., 10.]),
        (90, [64, 72, 0], [54., 72.]),
        (180, [-8, 64, 0], [-8., 54.]),
        (270, [0, -8, 0], [10., -8.]),
    ];
    for (facing, corner, [x, y]) in sides {
        let facade = format!(
            r#"[{{ "facade_id": "f", "corner": {corner:?}, "facing": {facing}, "width": 64, "height": 128,
                "thickness": 8, "openings": [{{ "opening": "d", "x": 10, "y": 5, "to": "a" }}] }}]"#
        );
        let b = lowered(&map("{}", &facade, &format!("[{ROOM}]"))).unwrap();
        let f = &b.facades[0];
        // The door's middle, 24 further to the right than its left edge.
        let along = 1 - f.facing.axis;
        let edge = [x, y][along];
        let right = (edge - corner[along] as f32) / 10.;
        assert_eq!(f.placed[0].at, [edge + right * 24., 5.], "{facing}");
        assert_eq!((f.face - f.inner).abs(), 8., "{facing}");
    }
}

#[test]
fn faceted_arch_keeps_glass_and_collision_on_the_same_three_planes() {
    let facade = r#"[{"facade_id":"f","corner":[-16,64,0],"facing":180,
        "width":64,"height":128,"thickness":16,"profile":[[0,10],[20,1],[44,1],[64,6]],
        "openings":[{"opening":"arched","width":60,"height":80,"x":2,"y":20,
        "depth":1.4,"to":"a"}]}]"#;
    let text = map("{}", facade, &format!("[{ROOM}]"));
    let b = lowered(&text).unwrap();
    let f = &b.facades[0];
    let mut world = modkit_core::World::default();
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    crate::placed::place(f, &catalog, &mut world, &mut Vec::new());
    assert_eq!(world.brush_models.len(), 9);
    for (i, model) in world.brush_models.iter().enumerate() {
        let face = &model.surfaces[0];
        let delta = face.vertices[1].position.x - face.vertices[0].position.x;
        match i % 3 {
            0 => assert!(delta < -2.),
            1 => assert!(delta.abs() < 1e-4),
            _ => assert!(delta > 5.),
        }
        for v in model.surfaces.iter().flat_map(|s| &s.vertices) {
            assert!(v.position.cmpge(model.mins - 1e-4).all());
            assert!(v.position.cmple(model.maxs + 1e-4).all());
            for plane in &model.brushes[0].planes {
                assert!(plane.normal.dot(v.position) <= plane.distance + 1e-4);
            }
        }
    }
    for v in world.surfaces.iter().flat_map(|s| &s.vertices) {
        assert!(v.position.x > f.placed[0].wall.front.at(Vec2::new(v.position.y, 0.)));
    }
    assert!(error(&text.replace("1.4", "0.9")).contains("sticks out of the wall"));
}

#[test]
fn profile_checks_both_edges_of_a_recessed_frame() {
    let facade = r#"[{"facade_id":"f","corner":[-8,64,0],"facing":180,
        "width":64,"height":128,"thickness":8,"profile":[[0,7],[32,0],[64,6]],
        "openings":[{"opening":"door","x":8,"y":5,"depth":6,"to":"a"}]}]"#;
    let text = map("{}", facade, &format!("[{ROOM}]"));
    assert!(lowered(&text).is_ok());
    let shallow = text.replace(r#""depth":6"#, r#""depth":5"#);
    assert!(
        error(&shallow)
            .contains("depth 5: it sticks out of the wall, where it fits from 5.25 to 8")
    );
    assert!(
        error(
            &shallow
                .replace("[0,7]", "[0,6]")
                .replace("[64,6]", "[64,7]")
        )
        .contains("where it fits from 5.25 to 8")
    );
    // One that bends both ways is refused only where it reaches the back of the wall.
    let both = text.replace("[32,0]", "[20,0],[40,5]");
    assert!(lowered(&both).is_ok());
    let through = both.replace("[40,5]", "[40,8]");
    assert!(error(&through).contains("the front of the wall reaches its back"));
    // What turns has its thickness, or its casing's: 11 deep, 5.25 of it in front of the wall.
    let deep = text.replace("[-8,64,0]", "[-11,64,0]");
    let deep = deep.replace(r#""thickness":8"#, r#""thickness":11"#);
    for (leaf, fits) in [("leaf", "from 6.25 to 10"), ("cased", "from 7.75 to 8.5")] {
        let own = format!(r#""opening":"{leaf}","width":48,"height":100"#);
        let listed = deep.replace(r#""opening":"door""#, &own);
        let shallow = listed.replace(r#""depth":6"#, r#""depth":4"#);
        assert!(error(&shallow).contains(fits), "{}", error(&shallow));
        let within = listed.replace(r#""depth":6"#, r#""depth":8"#);
        assert!(lowered(&within).is_ok(), "{leaf}");
    }
    // Nothing stands in a passage, so only the wall itself counts.
    let passage = shallow.replace("door", "d");
    assert!(lowered(&passage).is_ok());
}

#[test]
fn a_hollow_wall_is_lined_up_to_its_faces() {
    let facade = r#"[{"facade_id":"f","corner":[-16,64,0],"facing":180,
        "width":64,"height":128,"thickness":16,"profile":[[0,0],[32,8],[64,0]],
        "openings":[{"opening":"door","x":8,"y":5,"to":"a"}]}]"#;
    let b = lowered(&map("{}", facade, &format!("[{ROOM}]"))).unwrap();
    let slot = &b.facades[0].placed[0];
    let (wall, hole) = (&slot.wall, slot.hole());
    let panel = Catalog::parse(DESCRIPTORS).unwrap();
    let sides = wall.sides(hole, |_| panel.panel("w").unwrap());
    // The floor of the hole: 14 deep at its ends, 8 in the middle, where the wall bends.
    let floor = sides.iter().find(|s| s.vertices[0].normal == Vec3::Z);
    let floor = floor.unwrap();
    let corners = |t: &[u32; 3]| t.map(|i| floor.vertices[i as usize].position);
    let triangles = floor.indices.as_chunks::<3>().0.iter().map(corners);
    let area: f32 = triangles.map(hl2_map_edit::polygon::area).sum();
    assert!((area - 48. * 11.).abs() < 0.01, "{area}");
    // The door is flat, halfway between the deepest of the front and the back.
    assert_eq!(slot.middle, crate::wall::sides::Line::flat(-4.));
}

/// A door from the street stands across a corner of an outlined room's wall; its room side is
/// that wall, and so is that of one between two rooms.
#[test]
fn an_opening_follows_the_outline_of_the_room_behind_a_facade() {
    let facade = r#"[{"facade_id":"f","corner":[-16,64,0],"facing":180,
        "width":64,"height":128,"thickness":16,
        "openings":[{"opening":"d","x":8,"y":5,"to":"a"}]}]"#;
    // The wall is straight from y 0 to `end`; the door is from 8 to 56.
    let outlined = |facades: &str, rooms: String, end: f32| {
        let outline =
            format!(r#""outline": [[0,0], [64,0], [64,64], [1,64], [0,{end}]], "max": [64, 64]"#);
        map(
            "{}",
            facades,
            &rooms.replace(r#""max": [64, 64]"#, &outline),
        )
    };
    for (end, flat) in [(56., true), (55., false)] {
        let b = lowered(&outlined(facade, format!("[{ROOM}]"), end)).unwrap();
        assert_eq!(b.facades[0].placed[0].wall.back.is_flat(), flat, "{end}");
    }
    let next = r#"{ "room_id": "b", "min": [-72, 0], "max": [-8, 60],
        "wall_max_x": { "openings": [{ "opening": "d", "x": 8, "to": "a" }] } }"#;
    let doors = |end| outlined("[]", format!("[{ROOM}, {next}]"), end);
    for (end, flat) in [(56., true), (40., false)] {
        let b = lowered(&doors(end)).unwrap();
        let wall = &b.storeys[0].doors[0].placed.wall;
        assert!(wall.front.is_flat(), "the room that lists it is a box");
        assert_eq!(wall.back.is_flat(), flat, "{end}");
    }
}

#[test]
fn rooms_start_behind_the_thickness_of_their_facade() {
    let lower = |keys: &str| {
        let facade = format!(
            r#"[{{ "facade_id": "f", "corner": [72, 0, 0], "facing": 0, "width": 128, "height": 128{keys},
                "openings": [{{ "opening": "d", "x": 8, "to": "a" }}] }}]"#
        );
        let other = ROOM
            .replace(r#""a""#, r#""other""#)
            .replace("[64, 64]", "[60, 64]");
        lowered(&map("{}", &facade, &format!("[{ROOM}, {other}]")))
    };
    for (keys, back) in [("", 56.), (r#", "thickness": 20"#, 52.)] {
        let b = lower(keys).unwrap();
        assert_eq!(b.facades[0].inner, back);
        let rooms = &b.storeys[0].rooms;
        assert_eq!((rooms[0].max[0], rooms[0].min[0]), (back, 0.));
        assert_eq!(rooms[1].max[0], 60., "the facade does not open into it");
    }
    let e = lower(r#", "thickness": 0"#).err().unwrap();
    assert!(e.starts_with("b/facades/f: thickness 0: over 0"), "{e}");
}

#[test]
fn a_facade_that_cannot_be_built_names_why() {
    let facade = |facing: &str, opening: &str| {
        format!(
            r#"[{{ "facade_id": "f", "corner": [72, 0, 0], "facing": {facing}, "width": 64, "height": 128,
                "openings": [{{ "opening": "d", {opening} }}] }}]"#
        )
    };
    let cases = [
        (
            "45",
            r#""x": 0, "to": "a""#,
            ": facing 45: only walls along x or y",
        ),
        (
            "0",
            r#""x": 0"#,
            "/openings/0: it needs `to`, the room behind it",
        ),
        (
            "0",
            r#""x": 20, "to": "a""#,
            "/openings/0: 48 wide at x 20 does not fit",
        ),
        (
            "0",
            r#""x": 0, "y": 40, "to": "a""#,
            "/openings/0: 100 high at y 40 does not fit",
        ),
        ("0", r#""x": 0, "to": "z""#, "/openings/0: unknown room z"),
        (
            "180",
            r#""x": 0, "to": "a""#,
            "/openings/0: the wall of a is",
        ),
    ];
    for (facing, opening, expected) in cases {
        let corner = if facing == "180" {
            "[72, 64, 0]"
        } else {
            "[72, 0, 0]"
        };
        let facade = facade(facing, opening).replace("[72, 0, 0]", corner);
        let e = error(&map("{}", &facade, &format!("[{ROOM}]")));
        assert!(e.starts_with(&format!("b/facades/f{expected}")), "{e}");
    }
}

#[test]
fn errors_name_the_path_of_what_is_wrong() {
    let opening = |o: &str| {
        format!(
            r#"[{{ "room_id": "a", "min": [0, 0], "max": [64, 64], "wall_min_y": {{ "openings": [{o}] }} }}]"#
        )
    };
    let cases = [
        (
            opening(r#"{ "opening": "d", "x": 8 }"#),
            "b/g/a/wall_min_y/openings/0: it needs `to`, the room behind it; a street door goes on a facade",
        ),
        (
            opening(r#"{ "opening": "d", "x": 36, "to": "x" }"#),
            "b/g/a/wall_min_y/openings/0: 48 wide at x 36 does not fit",
        ),
        (
            opening(r#"{ "opening": "d", "x": 8, "to": "x" }"#),
            "b/g/a/wall_min_y/openings/0: unknown room x",
        ),
        (
            r#"[{ "room_id": "a", "min": [0, 0], "max": [64, 64], "links": [{ "link_id": "up", "link": "d", "x": 0, "y": 0 }] }]"#.to_owned(),
            "b/g/a/links/up: unknown stairs or ladder d",
        ),
        (
            r#"[{ "room_id": "a", "min": [0, 0], "max": [64, 64], "style": { "walls": "nope" } }]"#.to_owned(),
            "b/g/a: unknown panel nope",
        ),
    ];
    for (rooms, expected) in cases {
        let e = error(&map("{}", "[]", &rooms));
        assert!(e.starts_with(expected), "{e}\n  expected {expected}");
    }
}

#[test]
fn an_opening_between_rooms_is_declared_once() {
    let rooms = r#"[
      { "room_id": "a", "min": [0, 0], "max": [64, 64],
        "wall_max_y": { "openings": [{ "opening": "d", "x": 8, "to": "c" }] } },
      { "room_id": "c", "min": [0, 72], "max": [64, 136],
        "wall_min_y": { "openings": [{ "opening": "d", "x": 8, "to": "a" }] } } ]"#;
    assert!(error(&map("{}", "[]", rooms)).contains("declared from both rooms"));
    let once = rooms.replace(r#"{ "opening": "d", "x": 8, "to": "a" }"#, "");
    let b = lowered(&map("{}", "[]", &once)).unwrap();
    assert_eq!(
        b.storeys[0].doors[0].rooms,
        ["a".to_owned(), "c".to_owned()]
    );
    assert_eq!(b.storeys[0].doors[0].placed.at[0], 32.);
}

#[test]
fn unknown_and_outdated_keys_are_refused() {
    // A misspelt key, and the storey-level `doors` of the earlier format.
    let typo = map("{}", "[]", &format!("[{ROOM}]")).replace(r#""min""#, r#""mni": [0, 0], "min""#);
    assert!(error(&typo).contains("unknown field `mni`"));
    let old = map("{}", "[]", &format!("[{ROOM}]")).replace(r#""z""#, r#""doors": [], "z""#);
    assert!(error(&old).contains("unknown field `doors`"));
}
