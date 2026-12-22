//! A material's look in map files, descriptors and edits, from the file to the map.

use crate::{Catalog, DESCRIPTORS, MapExtensions, NO_MODELS};
use modkit_core::{World, world_extension::WorldExtension};
use serde_json::{Value, json};

fn built(map: &Value) -> Result<World, String> {
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&map.to_string()])?;
    let mut world = World::default();
    extensions.extend("hl2", "m", &mut world, &NO_MODELS);
    let report = extensions.take_report();
    match report.iter().all(|line| line.starts_with("map_ext: ")) {
        true => Ok(world),
        false => Err(report.join("\n")),
    }
}

/// A room of 256 with `wall` as its wall at the lowest x, in a building at `pose`.
fn room(pose: [i32; 3], descriptors: &Value, wall: &Value) -> Value {
    json!({ "game": "hl2", "map": "m", "descriptors": descriptors, "buildings": [{
        "building_id": "b", "kit": "room.basic", "pose": pose,
        "storeys": [{ "z": [0, 128], "rooms": [{ "room_id": "a", "min": [0, 0], "max": [256, 256],
            "wall_min_x": wall }] }] }] })
}

fn glass(id: &str, material: Value) -> Value {
    json!({ "id": id, "kind": "glass", "classname": "func_breakable", "material": material,
        "thickness": 0.4, "keyvalues": {} })
}

fn shown(world: &World) -> Vec<&str> {
    let models = world.brush_models.iter().flat_map(|m| &m.surfaces);
    let all = world.surfaces.iter().chain(models);
    all.filter(|s| !s.indices.is_empty())
        .map(|s| s.material.as_str())
        .collect()
}

#[test]
fn every_place_of_a_material_takes_a_look() {
    let look = |base: &str| json!({ "base": base, "tint": [160, 60, 50], "gloss": 0.2 });
    let name = |base: &str| format!("{base}?tint=160,60,50&gloss=0.2");
    let descriptors = json!([
        { "id": "p", "use": "plaster", "material": look("a/panel") },
        glass("g", look("a/glass")),
        { "id": "d", "kind": "opening", "width": 48, "height": 108, "leaf": "d.leaf" },
        { "id": "d.leaf", "use": "hinged",
          "picture": { "material": look("a/picture"), "texture_px": [64, 64], "face_px": [0, 0, 64, 64] } },
        { "id": "f", "kind": "fixture", "parts": [
            { "min": [0, 0, 0], "max": [8, 8, 2], "material": look("a/part"), "sides": { "+z": look("a/side") } },
            { "min": [20, 0, 0], "max": [28, 8, 2], "material": "a/back",
              "picture": { "material": look("a/shown"), "texture_px": [64, 64], "face_px": [0, 0, 64, 64] } } ] }
    ]);
    let wall = json!({ "panel": "p", "fixtures": [{ "fixture": "f", "x": 200, "y": 40 }] });
    let mut map = room([0, 0, 0], &descriptors, &wall);
    map["buildings"][0]["storeys"][0]["rooms"][0]["wall_max_x"] = json!({ "openings": [{ "opening": "d", "x": 100, "to": "n", "windows":
            [{ "x": 16, "y": 60, "width": 12, "height": 20, "glass": "g" }] }] });
    let rooms = map["buildings"][0]["storeys"][0]["rooms"].as_array_mut();
    rooms
        .unwrap()
        .push(json!({ "room_id": "n", "min": [264, 0], "max": [400, 256] }));
    map["brushes"] = json!([
        { "op": "add", "min": [600, 0, 0], "max": [664, 64, 64], "material": look("a/add"),
          "sides": { "+z": look("a/top") } },
        { "op": "paint", "brush": [[600, 0, 0], [664, 64, 64]], "side": "-z", "material": look("a/paint") },
        { "op": "cut", "brush": [[600, 0, 0], [664, 64, 64]], "hole": [[616, 16, 0], [632, 32, 64]],
          "material": look("a/cut") }
    ]);
    let world = built(&map).unwrap();
    let shown = shown(&world);
    for base in [
        "a/panel",
        "a/glass",
        "a/picture",
        "a/part",
        "a/side",
        "a/shown",
        "a/add",
        "a/top",
        "a/paint",
        "a/cut",
    ] {
        assert!(shown.contains(&name(base).as_str()), "{base}: {shown:?}");
        assert!(!shown.contains(&base), "{base} without its look");
    }
}

/// A pane with a look of its own leaves the other panes of the same glass as they were.
#[test]
fn one_window_can_be_tinted_while_the_others_are_not() {
    let descriptors = json!([
        glass("red", json!({ "base": "a/clear", "tint": [255, 0, 0] })),
        glass("clear", json!("a/clear")),
        { "id": "d", "kind": "opening", "width": 48, "height": 108, "leaf": "d.leaf" },
        { "id": "d.leaf", "use": "hinged" }
    ]);
    let wall = json!({ "openings": [{ "opening": "d", "x": 100, "to": "n", "windows": [
        { "x": 8, "y": 60, "width": 12, "height": 20, "glass": "red" },
        { "x": 28, "y": 60, "width": 12, "height": 20, "glass": "clear" }] }] });
    let mut map = room([0, 0, 0], &descriptors, &wall);
    let rooms = map["buildings"][0]["storeys"][0]["rooms"].as_array_mut();
    rooms
        .unwrap()
        .push(json!({ "room_id": "n", "min": [-264, 0], "max": [-8, 256] }));
    let world = built(&map).unwrap();
    let shown = shown(&world);
    assert!(shown.contains(&"a/clear?tint=255,0,0") && shown.contains(&"a/clear"));
}

/// A glow is in the name of the side, so turning the building takes nothing from it.
#[test]
fn a_part_keeps_its_glow_in_a_turned_building() {
    let descriptors = json!([{ "id": "f", "kind": "fixture", "parts": [{ "min": [0, 0, 0],
        "max": [8, 8, 2], "material": "a/part", "sides": { "+z": { "base": "a/side", "glow": 0.6 } } }] }]);
    let wall = json!({ "fixtures": [{ "fixture": "f", "x": 100, "y": 40 }] });
    for yaw in [0, 90, 33] {
        let world = built(&room([40, 20, yaw], &descriptors, &wall)).unwrap();
        let glowing = world.surfaces.iter();
        let glowing: Vec<_> = glowing
            .filter(|s| s.material == "a/side?glow=0.6" && !s.indices.is_empty())
            .collect();
        assert_eq!(glowing.len(), 1, "yaw {yaw}");
        let turned = glam::Quat::from_rotation_z((yaw as f32).to_radians()) * glam::Vec3::X;
        let normal = glowing[0].vertices[0].normal;
        assert!((normal - turned).length() < 1e-3, "yaw {yaw}: {normal}");
    }
}

/// A look one sees through is refused where nothing is behind, by the name of the place.
#[test]
fn opacity_is_refused_where_nothing_is_behind() {
    let descriptors =
        json!([{ "id": "thin", "use": "plaster", "material": { "base": "a/b", "opacity": 0.5 } }]);
    let refused = |map: &Value, place: &str| {
        let error = report(map);
        assert!(
            error.contains("opacity") && error.contains(place),
            "{place}: {error}"
        );
    };
    refused(
        &room([0, 0, 0], &descriptors, &json!({ "panel": "thin" })),
        "thin",
    );
    let mut styled = room([0, 0, 0], &descriptors, &json!({}));
    styled["buildings"][0]["style"] = json!({ "floor": "thin" });
    refused(&styled, "thin");
    let kit = json!({ "id": "k", "kind": "room", "floor": "thin", "ceiling": "thin", "walls": "thin", "reveal": "thin" });
    let all: Vec<String> = [descriptors[0].to_string(), kit.to_string()].into();
    let all: Vec<&str> = DESCRIPTORS
        .iter()
        .copied()
        .chain(all.iter().map(String::as_str))
        .collect();
    let error = Catalog::parse(&all).err().unwrap();
    assert!(error.contains("opacity"), "{error}");
    let brush = json!([[0, 0, 0], [8, 8, 8]]);
    let thin = json!({ "base": "a/b", "opacity": 0.5 });
    for edit in [
        json!({ "op": "paint", "brush": brush, "side": "+z", "material": thin }),
        json!({ "op": "cut", "brush": brush, "hole": [[0, 0, 0], [4, 4, 8]], "material": thin }),
    ] {
        refused(
            &json!({ "game": "hl2", "map": "m", "brushes": [edit] }),
            "a/b",
        );
    }
}

/// What is wrong with a map file, at parsing or when it is built.
fn report(map: &Value) -> String {
    let extensions = match MapExtensions::parse(DESCRIPTORS, &[&map.to_string()]) {
        Ok(extensions) => extensions,
        Err(e) => return e,
    };
    extensions.extend("hl2", "m", &mut World::default(), &NO_MODELS);
    extensions.take_report().join("\n")
}

/// A misspelt or impossible value of a look is an error that names it.
#[test]
fn a_wrong_look_in_a_file_is_refused() {
    for (look, says) in [
        (json!({ "base": "a/b", "shine": 1 }), "shine"),
        (json!({ "tint": [1, 2, 3] }), "base"),
        (json!({ "base": "a/b", "tint": [1, 2] }), "tint"),
        (json!({ "base": "a/b", "opacity": 2 }), "opacity"),
    ] {
        let map = json!({ "game": "hl2", "map": "m", "brushes": [{ "op": "add",
            "min": [0, 0, 0], "max": [8, 8, 8], "material": look }] });
        let error = report(&map);
        // The parser words a wrong length its own way.
        let says = if says == "tint" {
            "invalid length 2"
        } else {
            says
        };
        assert!(error.contains(says), "{error}");
    }
}

/// The surface property of a look's base is the look's, on a loaded map: what footsteps,
/// impacts and friction follow from.
#[test]
#[ignore = "needs the owned installation"]
fn owned_a_tinted_wall_keeps_its_surface_property() {
    use source_assets::{install, vpk::Vfs};
    let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
    for base in [
        "wood/woodfloor005a",
        "metal/metalwall048a",
        "tile/tilefloor011a",
    ] {
        let of = |name: &str| vfs.material_value(name, "$surfaceprop").unwrap();
        let plain = of(base);
        assert!(plain.is_some(), "{base}");
        assert_eq!(of(&format!("{base}?tint=1,2,3&glow=0.5")), plain);
    }
}
