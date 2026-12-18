//! The building tree: the style cascade, facade binding, and load errors naming their path.

use crate::{Catalog, format, lower, plan};

const DESCRIPTORS: &[&str] = &[
    r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "brick", "kind": "panel", "material": "brick/b", "thickness": 4, "repeat": 128 }"#,
    r#"{ "id": "tile", "kind": "panel", "material": "tile/t", "thickness": 2, "repeat": 64 }"#,
    r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#,
    r#"{ "id": "d", "kind": "opening", "width": 48, "height": 100 }"#,
];

/// A building with `facades` and one storey of `rooms` (JSON arrays), `style` on the building.
fn map(style: &str, facades: &str, rooms: &str) -> String {
    format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "r", "style": {style},
            "facades": {facades}, "storeys": [{{ "storey_id": "g", "z": [0, 128], "rooms": {rooms} }}] }}] }}"#
    )
}

fn lowered(text: &str) -> Result<plan::Building, String> {
    let file: format::MapExtension = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    lower::building(&file.buildings[0], &catalog)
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

/// Two facades on one plane: a wall opening goes to the one whose cut holds it, in world terms.
#[test]
fn wall_openings_bind_to_the_facade_that_holds_them() {
    let facade = |id: &str, z0: i32, z1: i32| {
        format!(
            r#"{{ "facade_id": "{id}", "material": "m", "face_box": [[64, 0, {z0}], [72, 64, {z1}]],
                "normal": "+x", "cut_brushes": [[[64, 0, {z0}], [72, 64, {z1}]]] }}"#
        )
    };
    let facades = format!("[{}, {}]", facade("low", 0, 64), facade("high", 64, 128));
    let rooms = r#"[{ "room_id": "a", "min": [0, 0], "max": [64, 64],
        "wall_max_x": { "openings": [{ "opening": "d", "at": 32, "sill": 0 }] } }]"#;
    let b = lowered(&map("{}", &facades, rooms)).unwrap();
    // The door's centre is 50 up: in the low facade's cut.
    assert_eq!(b.facades[0].placed.len(), 1);
    assert_eq!(b.facades[0].placed[0].at, [32., 0.]);
    assert!(b.facades[1].placed.is_empty());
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
            opening(r#"{ "opening": "d", "at": 32 }"#),
            "b/g/a/wall_min_y/openings/0: no facade on this wall holds it",
        ),
        (
            opening(r#"{ "opening": "d", "at": 60, "to": "x" }"#),
            "b/g/a/wall_min_y/openings/0: 48 wide at 60 does not fit",
        ),
        (
            opening(r#"{ "opening": "d", "at": 32, "to": "x" }"#),
            "b/g/a/wall_min_y/openings/0: unknown room x",
        ),
        (
            r#"[{ "room_id": "a", "min": [0, 0], "max": [64, 64], "links": [{ "link_id": "up", "link": "d", "at": [0, 0] }] }]"#.to_owned(),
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
        "wall_max_y": { "openings": [{ "opening": "d", "at": 32, "to": "c" }] } },
      { "room_id": "c", "min": [0, 72], "max": [64, 136],
        "wall_min_y": { "openings": [{ "opening": "d", "at": 32, "to": "a" }] } } ]"#;
    assert!(error(&map("{}", "[]", rooms)).contains("declared from both rooms"));
    let once = rooms.replace(r#"{ "opening": "d", "at": 32, "to": "a" }"#, "");
    let b = lowered(&map("{}", "[]", &once)).unwrap();
    assert_eq!(
        b.storeys[0].doors[0].rooms,
        ["a".to_owned(), "c".to_owned()]
    );
    assert_eq!(b.storeys[0].doors[0].at, 32.);
}

#[test]
fn unknown_and_outdated_keys_are_refused() {
    // A misspelt key, and the storey-level `doors` of the earlier format.
    let typo = map("{}", "[]", &format!("[{ROOM}]")).replace(r#""min""#, r#""mni": [0, 0], "min""#);
    assert!(error(&typo).contains("unknown field `mni`"));
    let old = map("{}", "[]", &format!("[{ROOM}]")).replace(r#""z""#, r#""doors": [], "z""#);
    assert!(error(&old).contains("unknown field `doors`"));
}
