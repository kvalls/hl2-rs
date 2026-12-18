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
const MAP: &str = r#"{ "game": "hl2", "map": "m", "buildings": [{ "id": "b", "kit": "r",
    "storeys": [{ "floor": 0, "ceiling": 128, "rooms": [{ "id": "a", "min": [0, 0], "max": [64, 64] }] }] }] }"#;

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
    assert!(extensions.push(&wider).unwrap().contains("hl2/m"));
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
    assert_eq!(parse(&words("push")), None);
    assert_eq!(parse(&words("load a b")), None);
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
