//! The live set: pushed JSON and folder loads swap it, checked as a whole; a bad change is
//! reported and the previous set kept.

use crate::MapExtensions;
use crate::command::{Op, parse};
use modkit_core::World;
use modkit_core::world_extension::WorldExtension;
use std::path::PathBuf;

const PANEL: &str =
    r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#;
const KIT: &str =
    r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#;
/// A building of one room with no facade: six faces on an empty map.
const MAP: &str = r#"{ "game": "hl2", "map": "m", "buildings": [{ "building_id": "b", "kit": "r",
    "storeys": [{ "z": [0, 128], "rooms": [{ "room_id": "a", "min": [0, 0], "max": [64, 64] }] }] }] }"#;

fn materials(extensions: &MapExtensions) -> Vec<String> {
    let mut world = World::default();
    extensions.extend("hl2", "m", &mut world);
    world.surfaces.into_iter().map(|s| s.material).collect()
}

/// A temporary folder with `entities/` and `maps/` holding the given files.
fn folder(name: &str, entities: &[(&str, &str)], maps: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hl2rs-map-ext-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (dir, files) in [("entities", entities), ("maps", maps)] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        for (file, text) in files {
            std::fs::write(root.join(dir).join(file), text).unwrap();
        }
    }
    root
}

#[test]
fn pushed_descriptors_replace_by_id_and_bad_pushes_keep_the_set() {
    let extensions = MapExtensions::parse(&[PANEL, KIT], &[MAP]).unwrap();
    assert!(materials(&extensions).iter().all(|m| m == "plaster/wall"));
    let wood = PANEL.replace("plaster/wall", "wood/floor");
    assert!(extensions.push(&wood).unwrap().contains("descriptor w"));
    assert!(materials(&extensions).iter().all(|m| m == "wood/floor"));
    // A kit naming a missing panel fails the whole-set check: nothing changes.
    let broken = KIT.replace(r#""walls": "w""#, r#""walls": "nope""#);
    assert!(
        extensions
            .push(&broken)
            .unwrap_err()
            .contains("keeping the previous set")
    );
    assert!(extensions.push("{ \"id\": \"x\" }").is_err());
    assert!(materials(&extensions).iter().all(|m| m == "wood/floor"));
    // A pushed map file replaces the one for the same map.
    let wider = MAP.replace("[64, 64]", "[256, 64]");
    assert!(extensions.push(&wider).unwrap().contains("m_ext.json"));
    assert!(extensions.status().contains("1 map files"));
    let mut world = World::default();
    extensions.extend("hl2", "m", &mut world);
    let far = world
        .surfaces
        .iter()
        .flat_map(|s| &s.vertices)
        .map(|v| v.position.x);
    assert_eq!(far.fold(0f32, f32::max), 256.);
}

#[test]
fn a_folder_is_read_at_the_next_load_and_a_broken_file_is_named() {
    let extensions = MapExtensions::parse(&[PANEL, KIT], &[MAP]).unwrap();
    let metal = PANEL.replace("plaster/wall", "metal/m");
    let good = folder(
        "good",
        &[("w.json", &metal), ("r.json", KIT)],
        &[("m_ext.json", MAP)],
    );
    let line = extensions
        .load_folder(Some(good.to_str().unwrap()))
        .unwrap();
    assert!(line.contains("next map load"));
    assert!(materials(&extensions).iter().all(|m| m == "metal/m"));
    let report = extensions.take_report().join("\n");
    assert!(report.contains("2 descriptors and 1 map files"), "{report}");
    assert!(report.contains("edits on hl2/m"), "{report}");
    // The same folder, now with a broken file: the error names it and the set stays.
    std::fs::write(good.join("entities/w.json"), "{ not json").unwrap();
    extensions.reload().unwrap();
    assert!(materials(&extensions).iter().all(|m| m == "metal/m"));
    let report = extensions.take_report().join("\n");
    assert!(
        report.contains("w.json") && report.contains("keeping the previous set"),
        "{report}"
    );
    // The folder disappears between the command and the next load: the read fails and the
    // set stays.
    extensions.reload().unwrap();
    std::fs::remove_dir_all(&good).unwrap();
    materials(&extensions);
    assert!(
        extensions
            .take_report()
            .join("\n")
            .contains("keeping the previous set")
    );
    // A missing folder is refused at once and nothing is read later.
    let missing = extensions.load_folder(Some("/nonexistent/hl2rs-map-ext"));
    assert!(missing.unwrap_err().contains("hl2rs-map-ext"));
    assert!(extensions.status().contains(good.to_str().unwrap()));
    extensions.use_builtin().unwrap();
    assert!(extensions.status().contains("built in"));
    let _ = std::fs::remove_dir_all(good);
}

#[test]
fn map_ext_arguments_parse() {
    let words = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(parse(&words("load")), Some(Op::Load(None)));
    assert_eq!(
        parse(&words("LOAD some/dir")),
        Some(Op::Load(Some("some/dir".into())))
    );
    assert_eq!(
        parse(&words("push {'id': 'w', 'kind': 'panel'}")),
        Some(Op::Push(r#"{"id": "w", "kind": "panel"}"#.into()))
    );
    assert_eq!(parse(&words("reload")), Some(Op::Reload));
    assert_eq!(parse(&words("builtin")), Some(Op::Builtin));
    assert_eq!(parse(&words("status")), Some(Op::Status));
    assert_eq!(parse(&words("undo")), Some(Op::Undo));
    assert_eq!(
        parse(&words("brush paint look look metal/a")),
        Some(Op::Brush(words("paint look look metal/a")))
    );
    assert_eq!(parse(&words("push")), None);
    assert_eq!(parse(&words("load a b")), None);
    assert_eq!(parse(&words("undo now")), None);
    assert_eq!(
        parse(&words("materials wood")),
        Some(Op::Materials("wood".into()))
    );
    assert_eq!(parse(&words("materials")), None);
}

#[test]
fn the_plugin_source_folder_reads_like_the_built_in_set() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let library = crate::live::read_folder(&root).unwrap();
    let builtin = crate::Library::parse(crate::DESCRIPTORS, crate::MAPS).unwrap();
    assert_eq!(library.counts(), builtin.counts());
}

#[test]
fn reload_without_a_folder_reads_the_plugin_folder() {
    let extensions = MapExtensions::parse(&[PANEL, KIT], &[MAP]).unwrap();
    // Tests run in the crate folder, where the checkout-relative default is missing: refused
    // at once, the built-in set stays.
    let error = extensions.reload().unwrap_err();
    assert!(error.contains(crate::live::DEFAULT_FOLDER), "{error}");
    assert!(extensions.status().contains("built in"));
    assert!(materials(&extensions).iter().all(|m| m == "plaster/wall"));
    // From a checkout root the same command reads the plugin folder.
    let root = folder("root", &[], &[]);
    let plugin = root.join(crate::live::DEFAULT_FOLDER);
    std::fs::create_dir_all(plugin.join("entities")).unwrap();
    std::fs::create_dir_all(plugin.join("maps")).unwrap();
    let line = extensions
        .load_folder(Some(plugin.to_str().unwrap()))
        .and_then(|_| extensions.reload())
        .unwrap();
    assert!(line.contains(crate::live::DEFAULT_FOLDER), "{line}");
    let _ = std::fs::remove_dir_all(root);
}

/// A map file adding a 64-unit box and cutting a hole through it along x.
const BOX: &str = r#"{ "game": "hl2", "map": "m", "brushes": [
    { "op": "add", "min": [0, 0, 0], "max": [64, 64, 64], "material": "plaster/wall" },
    { "op": "cut", "brush": [[0, 0, 0], [64, 64, 64]], "hole": [[-1, 16, 16], [65, 48, 48]],
      "material": "concrete/reveal" } ] }"#;
/// Paints the top of the piece below the hole, named by its bounds after the cut.
const PAINT: &str = r#"{ "game": "hl2", "map": "m", "name": "edits", "brushes": [
    { "op": "paint", "brush": [[0, 0, 0], [64, 16, 64]], "side": "+z", "material": "Edited/Top" } ] }"#;

fn painted(extensions: &MapExtensions) -> bool {
    materials(extensions).iter().any(|m| m == "edited/top")
}

#[test]
fn the_edits_file_applies_after_the_others_whatever_their_order() {
    // `m_edits.json` sorts before `m_ext.json`; the paint still finds the piece the cut made.
    let root = folder(
        "order",
        &[],
        &[("m_edits.json", PAINT), ("m_ext.json", BOX)],
    );
    let extensions = MapExtensions::parse(&[], &[]).unwrap();
    extensions.load_folder(root.to_str()).unwrap();
    assert!(painted(&extensions));
    // Pushing the edits file replaces it, not the other file of the map.
    extensions
        .push(&PAINT.replace("Edited/Top", "Edited/Other"))
        .unwrap();
    let all = materials(&extensions);
    assert!(all.iter().any(|m| m == "edited/other") && all.iter().any(|m| m == "concrete/reveal"));
    // A brush edit that misses is reported with its file and number, not fatal.
    extensions
        .push(&PAINT.replace("[64, 16, 64]", "[64, 17, 64]"))
        .unwrap();
    assert!(!painted(&extensions));
    let report = extensions.take_report().join("\n");
    assert!(
        report.contains("m_edits.json brush edit 1: no brush"),
        "{report}"
    );
    // A bad edit is refused when the set is checked.
    let bad = PAINT.replace(r#""side": "+z""#, r#""side": "up""#);
    assert!(extensions.push(&bad).unwrap_err().contains("brush edit 1"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn brush_edits_are_written_by_the_next_load_and_undone() {
    use hl2_map_edit::edit::Edit;
    let root = folder("brush", &[], &[("m_ext.json", BOX)]);
    let edits = root.join("maps").join("m_edits.json");
    let extensions = MapExtensions::parse(&[], &[]).unwrap();
    extensions.load_folder(root.to_str()).unwrap();
    assert!(!painted(&extensions));
    let paint: Edit = serde_json::from_str(
        r#"{ "op": "paint", "brush": [[0, 0, 0], [64, 16, 64]], "side": "+z", "material": "edited/top" }"#,
    )
    .unwrap();
    assert!(extensions.brush_edit("other", &paint).is_err());
    extensions.brush_edit("m", &paint).unwrap();
    assert!(
        !edits.exists(),
        "written on the loading worker, not by the command"
    );
    assert!(painted(&extensions));
    let written = std::fs::read_to_string(&edits).unwrap();
    assert!(written.contains(r#""name": "edits""#) && written.contains("edited/top"));
    // One edit per line, in its own field order.
    assert!(
        written
            .lines()
            .any(|l| l.trim_start().starts_with(r#"{"op":"paint","brush":"#))
    );
    // A second edit extends the same file; undo takes back one at a time.
    let remove: Edit =
        serde_json::from_str(r#"{ "op": "remove", "brush": [[0, 48, 0], [64, 64, 64]] }"#).unwrap();
    extensions.brush_edit("m", &remove).unwrap();
    materials(&extensions);
    assert_eq!(
        std::fs::read_to_string(&edits)
            .unwrap()
            .matches(r#""op""#)
            .count(),
        2
    );
    extensions.undo().unwrap();
    assert!(painted(&extensions));
    extensions.undo().unwrap();
    assert!(!painted(&extensions));
    assert!(!edits.exists(), "the file the edits made is gone again");
    assert!(extensions.undo().is_err());
    assert!(root.join("maps").join("m_ext.json").exists());
    let _ = std::fs::remove_dir_all(root);
}
