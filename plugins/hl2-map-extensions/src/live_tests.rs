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
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world.surfaces.into_iter().map(|s| s.material).collect()
}

/// A temporary folder with `entities/` and `maps/` holding the given files.
pub(crate) fn folder(name: &str, entities: &[(&str, &str)], maps: &[(&str, &str)]) -> PathBuf {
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
fn bundled_defaults_and_local_variants_work_through_live_replacement() {
    let shared = r#"{"templates":{"wall":{"kind":"panel","thickness":8,"repeat":128}},
        "descriptors":[{"id":"w","use":"wall","material":"stone/a"}]}"#;
    let extensions = MapExtensions::parse(&[KIT, shared], &[MAP]).unwrap();
    let push = |name| format!(r#"{{"id":"w","use":"wall","material":"{name}"}}"#);
    extensions.push(&push("stone/b")).unwrap();
    assert_eq!(materials(&extensions)[0], "stone/b");
    let local = MAP.replace(r#""buildings""#, r#""descriptors":[
        {"use":"wall","id":"local","material":"tile/c"},
        {"kind":"room","id":"custom","walls":"local","floor":"local","ceiling":"local","reveal":"local"}
    ], "buildings""#).replace(r#""kit": "r""#, r#""kit": "custom""#);
    extensions.push(&local).unwrap();
    assert_eq!(materials(&extensions)[0], "tile/c");
    let unrelated = local.replace(r#""map": "m""#, r#""map": "n""#);
    extensions.push(&unrelated).unwrap();
    assert!(
        extensions
            .push(&local.replace(r#""use":"wall""#, r#""use":"missing""#))
            .is_err()
    );
    assert_eq!(materials(&extensions)[0], "tile/c");
    extensions.push(MAP).unwrap();
    assert_eq!(materials(&extensions)[0], "stone/b");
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
    assert!(extensions.push(&wider).unwrap().contains("map file m_ext"));
    assert!(extensions.status().contains("1 map files"));
    let mut world = World::default();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let far = world
        .surfaces
        .iter()
        .flat_map(|s| &s.vertices)
        .map(|v| v.position.x);
    assert_eq!(far.fold(0f32, f32::max), 256.);
}

#[test]
fn a_folder_is_read_when_a_map_is_next_built_and_a_broken_file_is_named() {
    let extensions = MapExtensions::parse(&[PANEL, KIT], &[MAP]).unwrap();
    let metal = PANEL.replace("plaster/wall", "metal/m");
    let good = folder(
        "good",
        &[("w.json", &metal), ("r.json", KIT)],
        &[("m_ext.json", MAP)],
    );
    let line = extensions.load(Some(good.to_str().unwrap()), None).unwrap();
    assert!(line.line.contains("reading") && line.map.is_none());
    assert!(materials(&extensions).iter().all(|m| m == "metal/m"));
    let report = extensions.take_report().join("\n");
    assert!(report.contains("2 descriptors and 1 map files"), "{report}");
    assert!(report.contains("edits on hl2/m"), "{report}");
    // The same folder, now with a broken file: the error names it and the set stays.
    std::fs::write(good.join("entities/w.json"), "{ not json").unwrap();
    extensions.reload(None).unwrap();
    assert!(materials(&extensions).iter().all(|m| m == "metal/m"));
    let report = extensions.take_report().join("\n");
    assert!(
        report.contains("w.json") && report.contains("keeping the previous set"),
        "{report}"
    );
    // The folder disappears between the command and the next load: the read fails and the
    // set stays.
    extensions.reload(None).unwrap();
    std::fs::remove_dir_all(&good).unwrap();
    materials(&extensions);
    assert!(
        extensions
            .take_report()
            .join("\n")
            .contains("keeping the previous set")
    );
    // A missing folder is refused at once and nothing is read later.
    let missing = extensions.load(Some("/nonexistent/hl2rs-map-ext"), None);
    assert!(missing.unwrap_err().contains("hl2rs-map-ext"));
    assert!(extensions.status().contains(good.to_str().unwrap()));
    extensions.use_builtin().unwrap();
    assert!(extensions.status().contains("built in"));
    let _ = std::fs::remove_dir_all(good);
}

/// The game starts with no map file, so a map stays as installed until one is loaded; a file
/// loads alone, and `clear` goes back.
#[test]
fn map_files_apply_only_when_loaded() {
    let station = |extensions: &MapExtensions| {
        let mut world = World::default();
        extensions.extend("hl2", "d1_trainstation_02", &mut world, &crate::NO_MODELS)
    };
    let extensions = MapExtensions::unloaded().unwrap().dark();
    assert_eq!(station(&extensions), 0);
    assert!(extensions.status().contains("no map files loaded"));
    extensions.use_builtin().unwrap();
    assert!(station(&extensions) > 0);
    assert!(extensions.status().contains("d1_trainstation_02_ext"));
    extensions.clear().unwrap();
    assert_eq!(station(&extensions), 0);

    let root = folder(
        "alone",
        &[("w.json", PANEL), ("r.json", KIT)],
        &[
            ("m_ext.json", MAP),
            ("m_edits.json", PAINT),
            ("n_ext.json", "{ broken"),
        ],
    );
    let file = |name: &str| root.join("maps").join(name).to_str().unwrap().to_owned();
    // The whole folder has a broken file; the one asked for is fine, and names its map.
    let loaded = extensions.load(Some(&file("m_ext.json")), None).unwrap();
    assert_eq!(loaded.map.as_deref(), Some("m"));
    assert_eq!(materials(&extensions).len(), 6);
    let status = extensions.status();
    assert!(status.contains("1 map files (m_ext)"), "{status}");
    for (bad, why) in [
        (file("n_ext.json"), "n_ext.json"),
        (file("gone.json"), "gone.json"),
        (
            root.join("entities/w.json").to_str().unwrap().to_owned(),
            "maps/",
        ),
    ] {
        let error = extensions.load(Some(&bad), None).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
    // `reload` reads the same file again; `clear` drops it.
    let metal = PANEL.replace("plaster/wall", "metal/m");
    std::fs::write(root.join("entities/w.json"), metal).unwrap();
    extensions.reload(None).unwrap();
    let all = materials(&extensions);
    assert!(all.len() == 6 && all.iter().all(|m| m == "metal/m"));
    extensions.clear().unwrap();
    assert!(materials(&extensions).is_empty());
    let _ = std::fs::remove_dir_all(root);
}

/// Brush edits join the files in use without loading the folder's others, and never add to an
/// `edits` file that is not loaded: its older edits would come back with them.
#[test]
fn a_brush_edit_joins_the_loaded_files_only() {
    let root = folder(
        "join",
        &[],
        &[("m_ext.json", BOX), ("m_other.json", "{ broken")],
    );
    let file = |name: &str| root.join("maps").join(name).to_str().unwrap().to_owned();
    let extensions = MapExtensions::unloaded().unwrap();
    extensions.load(Some(&file("m_ext.json")), None).unwrap();
    materials(&extensions);
    let paint = serde_json::from_str(PAINT_TOP).unwrap();
    extensions.brush_edit("m", &paint).unwrap();
    assert!(painted(&extensions), "{:?}", extensions.take_report());
    extensions.reload(None).unwrap();
    assert!(painted(&extensions));
    // Loaded alone again, the file the edits made stays out, and is not added to.
    extensions.load(Some(&file("m_ext.json")), None).unwrap();
    assert!(!painted(&extensions));
    let before = std::fs::read_to_string(file("m_edits.json")).unwrap();
    let error = extensions.store_placed("m", &placed_box(0.)).unwrap_err();
    assert!(error.contains("map_ext load"), "{error}");
    assert!(extensions.brush_edit("m", &paint).is_err());
    let after = std::fs::read_to_string(file("m_edits.json")).unwrap();
    assert_eq!(after, before);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn map_ext_arguments_parse() {
    let words = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(parse(&words("enabled")), Some(Op::Enabled(None)));
    assert_eq!(parse(&words("enabled 0")), Some(Op::Enabled(Some(false))));
    assert_eq!(parse(&words("ENABLED 1")), Some(Op::Enabled(Some(true))));
    assert_eq!(parse(&words("enabled 2")), None);
    assert_eq!(parse(&words("enabled 1 0")), None);
    assert_eq!(parse(&words("load")), Some(Op::Load(None, None)));
    assert_eq!(
        parse(&words("LOAD some/dir")),
        Some(Op::Load(Some("some/dir".into()), None))
    );
    assert_eq!(
        parse(&words("push {'id': 'w', 'kind': 'panel'}")),
        Some(Op::Push(r#"{"id": "w", "kind": "panel"}"#.into()))
    );
    assert_eq!(parse(&words("clear")), Some(Op::Clear));
    assert_eq!(parse(&words("reload")), Some(Op::Reload(None)));
    let night = Some("night".to_owned());
    assert_eq!(
        parse(&words("reload night")),
        Some(Op::Reload(night.clone()))
    );
    let load = Op::Load(Some("some/dir".into()), night);
    assert_eq!(parse(&words("load some/dir night")), Some(load));
    assert_eq!(parse(&words("builtin")), Some(Op::Builtin));
    assert_eq!(parse(&words("status")), Some(Op::Status));
    assert_eq!(parse(&words("nav 64")), Some(Op::Nav(Some("64".into()))));
    assert_eq!(parse(&words("wall")), Some(Op::Wall));
    assert_eq!(parse(&words("push")), None);
    assert_eq!(parse(&words("load a b c")), None);
    assert_eq!(parse(&words("reload a b")), None);
    assert_eq!(parse(&words("brush look")), None);
}

/// Each `brush_*` command takes its own words, and names itself in its help.
#[test]
fn every_brush_command_parses_its_words() {
    use crate::brush_commands::{SPECS, parse};
    let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let examples = [
        ("brush_look", "", "now"),
        ("brush_info", "look", ""),
        ("brush_find", "1 2 3 64", "1 2"),
        ("brush_grid", "8", "-1"),
        ("brush_materials", "wood", ""),
        ("brush_add", "@look 8 8 8 metal/a 64", "@look 8 8 8"),
        ("brush_remove", "0 0 0 8 8 8", "0 0 0"),
        ("brush_reshape", "look @look 8 8 8", "look"),
        ("brush_cut", "look @look 8 8 8 metal/a", "look"),
        ("brush_paint", "look look metal/a", "look +z"),
        ("brush_move", "look 0 0 8", "look"),
        ("brush_spawn", "0 0 0 8 8 8 metal/a", "metal/a"),
        ("brush_lift", "look", ""),
        ("brush_list", "", "all"),
        ("brush_rotate", "12 0 90 0", "door 0 90 0"),
        ("brush_size", "12 0 0 0 8 8 8", "12"),
        ("brush_kill", "12", ""),
        ("brush_undo", "", "now"),
    ];
    assert_eq!(SPECS.len(), examples.len());
    for (spec, (name, good, bad)) in SPECS.iter().zip(examples) {
        assert_eq!(spec.name, name);
        assert!(spec.help.starts_with(name), "{name}");
        assert!(parse(name, &words(good)).is_ok(), "{name} {good}");
        assert!(parse(name, &words(bad)).is_err(), "{name} {bad}");
    }
    assert_eq!(
        parse("brush_paint", &words("look look metal/a")),
        Ok(Op::Brush(words("paint look look metal/a")))
    );
}

/// Nothing in the folder is left out of the build, save `edits` files: the `brush_*` commands
/// write those there, for whoever plays from the checkout.
#[test]
fn the_plugin_source_folder_reads_like_the_built_in_set() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let library = crate::live::read_folder(&root, None, "default").unwrap();
    let builtin = crate::Library::parse(crate::DESCRIPTORS, crate::MAPS).unwrap();
    let shipped = |library: &crate::Library| {
        let files = library.files().filter(|f| !f.ends_with("_edits"));
        (library.counts().0, files.collect::<Vec<_>>())
    };
    assert_eq!(shipped(&library), shipped(&builtin));
}

#[test]
fn reload_without_a_folder_reads_the_plugin_folder() {
    let extensions = MapExtensions::parse(&[PANEL, KIT], &[MAP]).unwrap();
    // Tests run in the crate folder, where the checkout-relative default is missing: refused
    // at once, the built-in set stays.
    let error = extensions.reload(None).unwrap_err();
    assert!(error.contains(crate::live::DEFAULT_FOLDER), "{error}");
    assert!(extensions.status().contains("built in"));
    assert!(materials(&extensions).iter().all(|m| m == "plaster/wall"));
    // From a checkout root the same command reads the plugin folder.
    let root = folder("root", &[], &[]);
    let plugin = root.join(crate::live::DEFAULT_FOLDER);
    std::fs::create_dir_all(plugin.join("entities")).unwrap();
    std::fs::create_dir_all(plugin.join("maps")).unwrap();
    let line = extensions
        .load(Some(plugin.to_str().unwrap()), None)
        .and_then(|_| extensions.reload(None))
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

const PAINT_TOP: &str = r#"{ "op": "paint", "brush": [[0, 0, 0], [64, 16, 64]], "side": "+z",
    "material": "edited/top" }"#;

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
    extensions.load(root.to_str(), None).unwrap();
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
        report.contains("m_edits brush edit 1: no brush"),
        "{report}"
    );
    // A bad edit is refused when the set is checked.
    let bad = PAINT.replace(r#""side": "+z""#, r#""side": "up""#);
    assert!(extensions.push(&bad).unwrap_err().contains("brush edit 1"));
    let _ = std::fs::remove_dir_all(root);
}

fn placed_box(at: f32) -> hl2_map_edit::entity::Placed {
    (&hl2_map_edit::entity::BrushEntity {
        min: [at, 0., 0.],
        max: [at + 16., 16., 16.],
        material: "metal/a".into(),
        texture: Default::default(),
    })
        .into()
}

/// Placed brushes are records in the edits file: written at once, read back by a load, and
/// undone one change at a time without one.
#[test]
fn placed_brushes_are_stored_read_back_and_undone_live() {
    use hl2_map_edit::edit::Edit;
    use hl2_map_edit::entity::{Painting, Pose};
    let root = folder("placed", &[], &[("m_ext.json", BOX)]);
    let edits = root.join("maps").join("m_edits.json");
    let extensions = MapExtensions::parse(&[], &[]).unwrap();
    extensions.load(root.to_str(), None).unwrap();
    materials(&extensions);
    let mut first = placed_box(0.);
    assert!(extensions.store_placed("other", &first).is_err());
    let (id, file) = extensions.store_placed("m", &first).unwrap();
    assert_eq!((id, file.as_str()), (1, "m_edits"));
    first.id = id;
    let mut second = placed_box(100.);
    second.id = extensions.store_placed("m", &second).unwrap().0;
    assert_eq!(second.id, 2);
    let moved = first.posed(Pose {
        entity: 0,
        origin: Some([1., 2., 3.]),
        angles: Some([0., 45., 0.]),
    });
    extensions.store_placed("m", &moved).unwrap();
    let painting = Painting {
        entity: 0,
        side: "+z".into(),
        material: Some("wood/b".into()),
        texture: None,
    };
    let painted = moved.painted(&painting).unwrap();
    extensions.store_placed("m", &painted).unwrap();
    extensions.drop_placed("m", 2).unwrap();
    let text = std::fs::read_to_string(&edits).unwrap();
    assert!(
        text.lines()
            .any(|l| l.trim_start().starts_with(r#"{"id":1,"origin":[1.0,"#)),
        "{text}"
    );
    materials(&extensions);
    assert_eq!(extensions.placed("m"), std::slice::from_ref(&painted));
    assert!(extensions.placed("other").is_empty());

    // Each undo gives back what changed, on disk already, with no load in between.
    let undo = || extensions.undo(Some("m")).unwrap().placed.unwrap();
    assert_eq!(undo(), [(2, Some(second.clone()))]);
    assert_eq!(undo(), [(1, Some(moved.clone()))]);
    materials(&extensions);
    assert_eq!(extensions.placed("m"), [moved, second.clone()]);
    assert_eq!(undo(), [(1, Some(first.clone()))]);
    assert_eq!(undo(), [(2, None)]);

    // An edit of the map's own brushes keeps the records, and its undo needs a load. So does
    // any undo with another map on screen.
    let remove: Edit =
        serde_json::from_str(r#"{ "op": "remove", "brush": [[0, 48, 0], [64, 64, 64]] }"#).unwrap();
    extensions.brush_edit("m", &remove).unwrap();
    second.id = extensions.store_placed("m", &placed_box(5.)).unwrap().0;
    let text = std::fs::read_to_string(&edits).unwrap();
    assert!(text.contains(r#""op":"remove""#) && text.contains(r#""id":2"#));
    assert_eq!(undo(), [(2, None)]);
    assert!(extensions.undo(Some("m")).unwrap().placed.is_none());
    materials(&extensions);
    assert_eq!(extensions.placed("m"), [first]);
    assert!(extensions.undo(Some("n")).unwrap().placed.is_none());
    materials(&extensions);
    assert!(!edits.exists(), "back to no file");
    assert!(extensions.placed("m").is_empty());
    let _ = std::fs::remove_dir_all(root);
}

/// A lifted brush is one stored change: the next load takes the map brush out, gives back the
/// same record and reads the light its faces had; one undo takes both back.
#[test]
fn a_lifted_brush_is_stored_with_its_removal_and_lit_by_the_map() {
    let root = folder("lift", &[], &[("m_ext.json", BOX)]);
    let edits = root.join("maps").join("m_edits.json");
    let extensions = MapExtensions::parse(&[], &[]).unwrap();
    extensions.load(root.to_str(), None).unwrap();
    let load = || {
        let mut world = World::default();
        // The map file's box, with the baked light a compiled one has.
        extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
        world
    };
    let world = load();
    let mut map = World::default();
    let bounds = [[128., 0., 0.], [192., 64., 64.]];
    let add =
        serde_json::json!({ "op": "add", "min": bounds[0], "max": bounds[1], "material": "m/lit" });
    hl2_map_edit::edit::apply(&mut map, &serde_json::from_value(add).unwrap()).unwrap();
    map.surfaces.iter_mut().for_each(|s| s.lightmap = Some(3));
    let (mut placed, light) = hl2_map_edit::lift::lift(&map, bounds).unwrap();
    assert_eq!(light.len(), 12);
    let (id, _) = extensions.store_lifted("m", &placed).unwrap();
    placed.id = id;

    let mut loaded = map.clone();
    extensions.extend("hl2", "m", &mut loaded, &crate::NO_MODELS);
    assert_eq!(extensions.placed("m"), std::slice::from_ref(&placed));
    assert!(loaded.brushes[0].planes.is_empty(), "out of the map");
    assert_eq!(extensions.lifted_light(), [(id, light)].into());
    let text = std::fs::read_to_string(&edits).unwrap();
    assert!(text.contains(r#""op":"remove""#) && text.contains(r#""lifted":[["#));

    let undone = extensions.undo(Some("m")).unwrap();
    assert!(undone.placed.is_none(), "by a reload");
    let mut back = map.clone();
    extensions.extend("hl2", "m", &mut back, &crate::NO_MODELS);
    assert_eq!(back.brushes[0].planes.len(), 6);
    assert!(extensions.placed("m").is_empty() && extensions.lifted_light().is_empty());
    assert_eq!(load().brushes.len(), world.brushes.len());
    let _ = std::fs::remove_dir_all(root);
}

/// Pushing some other file keeps what was placed since the folder was read: on the map the
/// push loads, and in the file the next change extends.
#[test]
fn a_push_keeps_live_changes() {
    let root = folder("push", &[("w.json", PANEL)], &[("m_ext.json", BOX)]);
    let edits = root.join("maps").join("m_edits.json");
    let extensions = MapExtensions::parse(&[], &[]).unwrap();
    extensions.load(root.to_str(), None).unwrap();
    materials(&extensions);
    let ids = || {
        materials(&extensions);
        let placed = extensions.placed("m");
        placed.iter().map(|p| p.id).collect::<Vec<_>>()
    };
    extensions.store_placed("m", &placed_box(0.)).unwrap();
    extensions
        .brush_edit_live("m", &serde_json::from_str(PAINT_TOP).unwrap())
        .unwrap();
    let panel = PANEL.replace("plaster/wall", "metal/m");
    extensions.push(&panel).unwrap();
    assert!(painted(&extensions));
    assert_eq!(ids(), [1]);
    assert_eq!(extensions.store_placed("m", &placed_box(9.)).unwrap().0, 2);
    extensions.push(&panel).unwrap();
    assert_eq!(ids(), [1, 2]);
    // A hand change made after a push is extended too.
    let text = std::fs::read_to_string(&edits).unwrap();
    std::fs::write(&edits, text.replace("metal/a", "metal/hand")).unwrap();
    extensions.store_placed("m", &placed_box(20.)).unwrap();
    let text = std::fs::read_to_string(&edits).unwrap();
    assert!(text.contains("metal/hand") && text.contains("edited/top"));
    // Live changes do not bring the folder back at an ordinary load: what was pushed stays.
    let walls = |material: &str| {
        let library = extensions.current();
        library
            .catalog
            .panel("w")
            .is_some_and(|p| p.material == material)
    };
    assert!(walls("metal/m"));
    extensions.undo(Some("m")).unwrap();
    assert!(walls("metal/m"));
    extensions.store_placed("m", &placed_box(20.)).unwrap();
    // `reload` reads the folder.
    extensions.reload(None).unwrap();
    assert_eq!(ids(), [1, 2, 3]);
    assert!(walls("plaster/wall"));
    extensions.undo(Some("m")).unwrap();
    extensions.push(&panel).unwrap();
    assert_eq!(ids(), [1, 2]);
    let _ = std::fs::remove_dir_all(root);
}

/// A file changed by hand is extended as it is, and never put back over by `undo`.
#[test]
fn a_hand_changed_edits_file_is_kept() {
    let root = folder("hand", &[], &[]);
    let edits = root.join("maps").join("m_edits.json");
    let extensions = MapExtensions::parse(&[], &[]).unwrap();
    extensions.load(root.to_str(), None).unwrap();
    materials(&extensions);
    extensions.store_placed("m", &placed_box(0.)).unwrap();
    let text = std::fs::read_to_string(&edits).unwrap();
    let by_hand = text.replace("metal/a", "metal/hand");
    std::fs::write(&edits, &by_hand).unwrap();
    let refused = extensions.undo(Some("m")).err().unwrap();
    assert!(refused.contains("by hand"), "{refused}");
    assert!(extensions.undo(Some("m")).is_err(), "steps dropped");
    // A hand change the set would refuse is not extended, nor touched.
    let broken = by_hand.replace(r#""id":1"#, r#""id":0"#);
    std::fs::write(&edits, &broken).unwrap();
    let refused = extensions.store_placed("m", &placed_box(9.)).unwrap_err();
    assert!(refused.contains("ids are from 1"), "{refused}");
    assert_eq!(std::fs::read_to_string(&edits).unwrap(), broken);
    std::fs::write(&edits, &by_hand).unwrap();
    // `reload` reads it and the next change extends it.
    extensions.reload(None).unwrap();
    materials(&extensions);
    assert_eq!(extensions.placed("m")[0].sides["+x"].material, "metal/hand");
    let (id, _) = extensions.store_placed("m", &placed_box(9.)).unwrap();
    assert_eq!(id, 2);
    let text = std::fs::read_to_string(&edits).unwrap();
    assert!(text.contains("metal/hand") && text.contains("metal/a"));
    // Pushed JSON is extended too, though the folder does not have it.
    extensions
        .push(&text.replace("metal/hand", "metal/pushed"))
        .unwrap();
    extensions.store_placed("m", &placed_box(20.)).unwrap();
    let text = std::fs::read_to_string(&edits).unwrap();
    assert!(text.contains("metal/pushed") && text.contains(r#""id":3"#));
    // Bad records are refused when the set is checked.
    for (bad, why) in [
        (text.replace(r#""id":2"#, r#""id":1"#), "used once"),
        (text.replace(r#""name": "edits""#, r#""name": "x""#), "only"),
        (text.replace(r#""-z""#, r#""-w""#), "side -w"),
    ] {
        let error = extensions.push(&bad).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn brush_edits_are_written_by_the_next_load_and_undone() {
    use hl2_map_edit::edit::Edit;
    let root = folder("brush", &[], &[("m_ext.json", BOX)]);
    let edits = root.join("maps").join("m_edits.json");
    let extensions = MapExtensions::parse(&[], &[]).unwrap();
    extensions.load(root.to_str(), None).unwrap();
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
    extensions.undo(Some("m")).unwrap();
    assert!(painted(&extensions));
    extensions.undo(Some("m")).unwrap();
    assert!(!painted(&extensions));
    assert!(!edits.exists(), "the file the edits made is gone again");
    assert!(extensions.undo(Some("m")).is_err());
    assert!(root.join("maps").join("m_ext.json").exists());
    let _ = std::fs::remove_dir_all(root);
}

/// What the running map shows stays what it was built from until a new build is on screen, and
/// takes the edits made on it, so the two differ by what a swap has to change.
#[test]
fn the_map_on_screen_keeps_its_set_until_another_build_is_shown() {
    let root = folder("shown", &[], &[("m_ext.json", BOX)]);
    let extensions = MapExtensions::unloaded().unwrap();
    assert!(extensions.shown().is_none());
    let made = |extensions: &MapExtensions| {
        let mut world = World::default();
        extensions
            .shown()
            .unwrap()
            .extend("hl2", "m", &mut world, &crate::NO_MODELS);
        let brushes = world.brushes.iter();
        brushes.filter(|b| !b.planes.is_empty()).count()
    };
    extensions.load(Some(root.to_str().unwrap()), None).unwrap();
    assert!(!materials(&extensions).is_empty());
    // Another map built meanwhile is not the one that comes on screen.
    extensions.extend("hl2", "n", &mut World::default(), &crate::NO_MODELS);
    extensions.on_screen("M");
    let whole = made(&extensions);
    let remove = r#"{ "op": "remove", "brush": [[0, 0, 0], [64, 16, 64]] }"#;
    let remove = serde_json::from_str(remove).unwrap();
    extensions.brush_edit_live("m", &remove).unwrap();
    let less = made(&extensions);
    assert!(less < whole, "a live edit is on screen: {less} of {whole}");
    extensions.clear().unwrap();
    assert_eq!(made(&extensions), less, "not built yet");
    assert!(materials(&extensions).is_empty());
    extensions.on_screen("m");
    assert_eq!(made(&extensions), 0);
    let _ = std::fs::remove_dir_all(root);
}

/// `.jsonc` files load like `.json` ones, an `edits` file stays the one it is, and the same file
/// under both extensions is refused.
#[test]
fn files_may_be_json_or_jsonc() {
    let commented = format!("/* rooms */ {BOX} // end");
    let root = folder(
        "jsonc",
        &[("w.jsonc", PANEL), ("r.json", KIT)],
        &[("m_ext.jsonc", &commented), ("m_edits.jsonc", PAINT)],
    );
    let file = |name: &str| root.join("maps").join(name);
    let extensions = MapExtensions::unloaded().unwrap();
    let loaded = extensions.load(file("m_ext.jsonc").to_str(), None).unwrap();
    assert_eq!(loaded.map.as_deref(), Some("m"));
    materials(&extensions);
    assert!(extensions.status().contains("(m_ext)"));
    extensions.load(root.to_str(), None).unwrap();
    materials(&extensions);
    let (_, name) = extensions.store_placed("m", &placed_box(0.)).unwrap();
    assert_eq!(name, "m_edits");
    let text = std::fs::read_to_string(file("m_edits.jsonc")).unwrap();
    assert!(text.contains("placed") && !file("m_edits.json").exists());
    std::fs::write(file("m_ext.json"), BOX).unwrap();
    let error = extensions.reload(None).unwrap_err();
    assert!(error.contains("the same file twice"), "{error}");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn enable_defaults_loads_when_empty_and_keeps_explicit_selections() {
    let extensions = MapExtensions::unloaded().unwrap();
    assert!(extensions.enable_defaults().unwrap());
    assert!(!extensions.enable_defaults().unwrap());

    let root = folder(
        "keep-explicit",
        &[("w.json", PANEL)],
        &[("m_ext.json", BOX)],
    );
    let explicit = MapExtensions::unloaded().unwrap();
    explicit.load(root.to_str(), None).unwrap();
    assert!(!explicit.enable_defaults().unwrap());
    let _ = explicit.current();
    assert!(explicit.status().contains(&root.display().to_string()));
    let _ = std::fs::remove_dir_all(root);

    let builtin = MapExtensions::unloaded().unwrap();
    builtin.use_builtin().unwrap();
    assert!(!builtin.enable_defaults().unwrap());

    let pushed = MapExtensions::unloaded().unwrap();
    pushed.push(BOX).unwrap();
    assert!(!pushed.enable_defaults().unwrap());
}

#[test]
fn a_helper_edits_only_the_files_of_the_running_map_and_bad_edits_change_nothing() {
    use hl2_ui::extensions::TextFiles;
    let other = MAP.replace(r#""map": "m""#, r#""map": "n""#);
    let root = folder(
        "offered",
        &[("p.json", PANEL), ("k.json", KIT)],
        &[("m_ext.jsonc", MAP), ("n_ext.jsonc", &other)],
    );
    let extensions = MapExtensions::unloaded().unwrap();
    assert!(extensions.list().is_err(), "no folder yet");
    extensions.load(Some(root.to_str().unwrap()), None).unwrap();
    materials(&extensions);
    let names = extensions.list().unwrap();
    assert!(names.contains(&"m_ext".to_owned()), "{names:?}");
    assert!(!names.contains(&"n_ext".to_owned()), "{names:?}");
    let file = root.join("maps/m_ext.jsonc");
    let text = || std::fs::read_to_string(&file).unwrap();
    for (name, old, new) in [
        ("n_ext", r#""n""#, r#""m""#),
        ("../maps/m_ext", "64", "96"),
        ("m_ext", "64", "96"),
        ("m_ext", r#""buildings""#, "buildings"),
        ("m_ext", r#""map": "m""#, r#""map": "n""#),
        ("m_ext", r#""kit": "r""#, r#""kit": "nope""#),
    ] {
        assert!(extensions.replace(name, old, new).is_err(), "{name} {new}");
        assert_eq!(text(), MAP, "{name} {new}");
    }
    let note = r#""map": "m", /* a;"note" */"#;
    extensions.replace("m_ext", r#""map": "m","#, note).unwrap();
    assert!(text().contains(note));
    assert_eq!(extensions.read("m_ext").unwrap(), text());
}
