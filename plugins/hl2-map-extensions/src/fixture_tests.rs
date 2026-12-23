//! Fixtures look the same on every wall, the shared ones stay shared, and a misspelt key is
//! refused wherever a file can have one.

use crate::format::Descriptor;
use crate::{Catalog, DESCRIPTORS, MAPS, MapExtensions, json, variants};
use glam::{Vec2, Vec3};
use modkit_core::{World, world_extension::WorldExtension};
use serde_json::{Value, json};

/// What a built-in map file keeps to itself: only what is fitted to one place of its map.
const PRIVATE: &[(&str, &str)] = &[
    (
        "tv.screen.whole",
        "shows one picture on this map's plasma screen",
    ),
    ("entry.tile", "caps the street just inside one doorway"),
    ("door.square", "shows the door painted on one facade"),
    (
        "handle.square.painted",
        "covers the handles painted on that door",
    ),
    ("glass.poplar", "shows its share of one decal of the map"),
];

#[test]
fn only_what_fits_one_place_is_private_to_a_map_file() {
    let mut kept = Vec::new();
    for map in MAPS {
        let map: Value = json::parse(map).unwrap();
        for d in map["descriptors"].as_array().into_iter().flatten() {
            kept.push(d["id"].as_str().expect("an id").to_owned());
        }
    }
    for id in &kept {
        assert!(
            PRIVATE.iter().any(|(known, _)| known == id),
            "{id} is private to a map file: move it to entities/interiors.json, so that every map can use it"
        );
    }
    for (id, why) in PRIVATE {
        assert!(
            kept.iter().any(|k| k == id),
            "{id} ({why}) is no longer private"
        );
    }
}

/// A 256-unit room with `fixture` at `(x, y)` of the wall `key`.
fn room(key: &str, fixture: &str, [x, y]: [f32; 2]) -> World {
    let map = json!({ "game": "hl2", "map": "m", "buildings": [{
        "building_id": "b", "kit": "room.basic",
        "storeys": [{ "z": [0, 128], "rooms": [{
            "room_id": "a", "min": [0, 0], "max": [256, 256],
            key: { "fixtures": [{ "fixture": fixture, "x": x, "y": y }] } }] }] }] });
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&map.to_string()]).unwrap();
    let mut world = World::default();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world
}

/// Each wall of that room, with the direction it faces into the room and its bottom left corner
/// for someone who looks at it.
const WALLS: [(&str, Vec3, Vec3); 4] = [
    ("wall_min_x", Vec3::X, Vec3::ZERO),
    ("wall_max_x", Vec3::NEG_X, Vec3::new(256., 256., 0.)),
    ("wall_min_y", Vec3::Y, Vec3::new(256., 0., 0.)),
    ("wall_max_y", Vec3::NEG_Y, Vec3::new(0., 256., 0.)),
];

/// Where a point is from a place on a wall: to the right and up as seen from the room, and out.
fn seen(p: Vec3, (out, corner): (Vec3, Vec3), at: [f32; 2]) -> Vec3 {
    // Whoever looks along -out, with their head up, has this on their right.
    let right = (-out).cross(Vec3::Z);
    let p = p - corner;
    Vec3::new(p.dot(right) - at[0], p.z - at[1], p.dot(out))
}

/// The bounds of all faces of one material, as `seen`, and each corner with what it shows.
fn faces(world: &World, material: &str, seen: impl Fn(Vec3) -> Vec3) -> (Vec3, Vec3, Vec<Corner>) {
    let shown = world.surfaces.iter().filter(|s| s.material == material);
    let corners: Vec<Corner> = shown
        .flat_map(|s| &s.vertices)
        .map(|v| (seen(v.position), v.uv))
        .collect();
    assert!(!corners.is_empty(), "nothing shows {material}");
    let places = corners.iter().map(|(p, _)| *p);
    let min = places.clone().fold(Vec3::INFINITY, Vec3::min);
    (min, places.fold(Vec3::NEG_INFINITY, Vec3::max), corners)
}
type Corner = (Vec3, Vec2);

fn close(a: Vec3, b: [f32; 3]) -> bool {
    (a - Vec3::from(b)).abs().max_element() < 1e-3
}

#[test]
fn the_tv_shows_the_same_picture_upright_on_every_wall() {
    for (key, out, corner) in WALLS {
        for at in [[60., 45.], [131., 20.]] {
            let world = room(key, "tv.plasma", at);
            let seen = |p| seen(p, (out, corner), at);
            let picture = "vgui/appchooser/background_hl2_widescreen?gloss=0.7&glow=0.9";
            let (min, max, corners) = faces(&world, picture, seen);
            assert!(close(min, [-52., 2., 3.5]), "{key} {at:?}: {min}");
            assert!(close(max, [52., 61., 3.5]), "{key} {at:?}: {max}");
            for (p, uv) in corners {
                let right = (p.x + 52.) / 104.;
                let down = (61. - p.y) / 59.;
                let shown = Vec2::new(right, (256. + down * 581.) / 1024.);
                assert!(
                    (uv - shown).length() < 1e-4,
                    "{key} {at:?}: {uv} not {shown}"
                );
            }
            let light = world.entities.iter();
            let mut light = light.filter(|e| e.get("classname") == Some("light"));
            let origin = seen(light.next().expect("its light").origin());
            assert!(close(origin, [0., 31., 30.]), "{key} {at:?}: {origin}");
        }
    }
}

#[test]
fn the_clock_and_the_thermometer_are_not_mirrored_on_any_wall() {
    for (key, out, corner) in WALLS {
        for at in [[79., 93.], [180., 60.]] {
            let seen = |p| seen(p, (out, corner), at);
            // Three o'clock: the long hand up, the short one to the right.
            let world = room(key, "clock.wall", at);
            let (min, max, _) = faces(&world, "tools/toolsblack", seen);
            assert!(close(min, [-0.4, -0.4, 1.3]), "{key} {at:?}: {min}");
            assert!(close(max, [3.8, 5.4, 1.5]), "{key} {at:?}: {max}");
            let face = "models/props_trainstation/trainstation_clock001.mdl";
            let mut models = world.entities.iter();
            let model = models.find(|e| e.get("model") == Some(face));
            assert!(close(
                seen(model.expect("its face").origin()),
                [0., 0., 0.6]
            ));
            // The marks are right of the red column.
            let world = room(key, "thermometer", at);
            let (min, max, _) = faces(&world, "tools/toolsblack", seen);
            assert!(close(min, [0.4, -4., 0.8]), "{key} {at:?}: {min}");
            assert!(close(max, [1.3, 6.2, 0.9]), "{key} {at:?}: {max}");
        }
    }
}

#[test]
fn a_misspelt_key_of_any_descriptor_is_refused_by_name() {
    let sources: Vec<String> = DESCRIPTORS.iter().map(|s| (*s).to_owned()).collect();
    let refused = |id: &str, entry: &Value| {
        let mut sources = sources.clone();
        variants::replace(&mut sources, id, entry).unwrap();
        let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
        let error = Catalog::parse(&sources).expect_err(id);
        assert!(error.contains(id) && error.contains("typo"), "{error}");
    };
    let mut kinds = std::collections::BTreeSet::new();
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    for source in DESCRIPTORS {
        let source: Value = json::parse(source).unwrap();
        let single = source.get("id").map(|_| vec![source.clone()]);
        let entries = single.or_else(|| source["descriptors"].as_array().cloned());
        for entry in entries.into_iter().flatten() {
            let id = entry["id"].as_str().unwrap();
            // One of each kind will do, and each lamp for its light.
            let kind = std::mem::discriminant(&catalog.descriptors[id]);
            let lamp =
                matches!(&catalog.descriptors[id], Descriptor::Fixture(f) if f.light.is_some());
            if kinds.insert(format!("{kind:?}")) {
                let mut wrong = entry.clone();
                wrong["typo"] = 1.into();
                refused(id, &wrong);
            }
            if lamp && kinds.insert("light".to_owned()) {
                let mut wrong = entry.clone();
                wrong["light"]["typo"] = 1.into();
                refused(id, &wrong);
            }
        }
    }
    assert_eq!(kinds.len(), 11, "{kinds:?}");
}

#[test]
fn a_misspelt_key_of_any_brush_edit_is_refused_by_name() {
    let edits = [
        json!({ "op": "add", "min": [0, 0, 0], "max": [8, 8, 8], "material": "a" }),
        json!({ "op": "remove", "brush": [[0, 0, 0], [8, 8, 8]] }),
        json!({ "op": "reshape", "brush": [[0, 0, 0], [8, 8, 8]], "min": [0, 0, 0], "max": [8, 8, 4] }),
        json!({ "op": "cut", "brush": [[0, 0, 0], [8, 8, 8]], "hole": [[0, 0, 0], [8, 8, 4]], "material": "a" }),
        json!({ "op": "paint", "brush": [[0, 0, 0], [8, 8, 8]], "side": "+z", "material": "a" }),
    ];
    let parse = |edit: &Value| {
        let map = json!({ "game": "hl2", "map": "m", "brushes": [edit] }).to_string();
        MapExtensions::parse(DESCRIPTORS, &[&map]).map(drop)
    };
    for edit in edits {
        assert_eq!(parse(&edit), Ok(()), "{edit}");
        let mut wrong = edit.clone();
        wrong["typo"] = 1.into();
        assert!(parse(&wrong).unwrap_err().contains("typo"), "{edit}");
        if edit["op"] != "remove" {
            let mut wrong = edit.clone();
            wrong["texture"] = json!({ "typo": 1 });
            assert!(parse(&wrong).unwrap_err().contains("typo"), "{edit}");
        }
    }
}

#[test]
fn a_picture_that_cannot_be_shown_is_refused() {
    let part = |more: &str, picture: &str| {
        let fixture = format!(
            r#"{{ "id": "poster", "kind": "fixture", "parts": [{{ "min": [0, 0, 0], "max": [8, 8, 1],
              "material": "a" {more}, "picture": {{ "material": "b", {picture} }} }}] }}"#
        );
        Catalog::parse(&[&fixture]).map(drop)
    };
    let whole = r#""texture_px": [64, 64], "face_px": [0, 0, 64, 64]"#;
    assert_eq!(part("", whole), Ok(()));
    for (more, picture) in [
        (r#", "sides": { "+z": "c" }"#, whole.to_owned()),
        ("", format!(r#"{whole}, "painted_handle": "left""#)),
        ("", whole.replace("[64, 64]", "[64, 0]")),
        ("", whole.replace("[0, 0, 64, 64]", "[0, 9, 64, 9]")),
    ] {
        let error = part(more, &picture).expect_err(&picture);
        assert!(error.contains("poster part 0: "), "{error}");
        assert!(error.contains("picture"), "{error}");
    }
}
