//! Styles: which value wins, what they show in place of materials, what they add to a map, and
//! how one takes the place of another.

use crate::live_tests::folder;
use crate::styles::DEFAULT;
use crate::{DESCRIPTORS, Library, MapExtensions, NO_MODELS};
use modkit_core::lighting::{EmitType, LightingData, WorldLight};
use modkit_core::{Brush, BrushModel, Surface, World, world_extension::WorldExtension};
use serde_json::{Value, json};

const MAP: &str = r#"{ "game": "hl2", "map": "m", "reflections": { "a/file": 2, "a/both": 2 },
    "brushes": [{ "op": "add", "min": [0, 0, 0], "max": [64, 64, 64], "material": "a/wall" }] }"#;

/// The map file with these keys more.
fn file(keys: Value) -> String {
    let mut file: Value = serde_json::from_str(MAP).unwrap();
    let keys = keys.as_object().unwrap().clone();
    file.as_object_mut().unwrap().extend(keys);
    file.to_string()
}

/// The map file with these styles, one of them in use.
fn styled(styles: Value, used: &str) -> Result<Library, String> {
    Library::parse(DESCRIPTORS, &[&file(json!({ "styles": styles }))])?.using(used)
}

fn face(material: &str) -> Surface {
    Surface {
        background: false,
        material: material.into(),
        vertices: Vec::new(),
        indices: Vec::new(),
        lightmap: None,
        flex_source: None,
    }
}

/// `m` as installed: a wall on the world and one of a door, and a strength of its own.
fn installed() -> World {
    World {
        surfaces: vec![
            face("a/wall"),
            face("maps/m/a/wall_-12_0_300"),
            face("b/other"),
        ],
        overlays: vec![face("a/wall?tint=1,2,3")],
        entities: vec![modkit_core::Entity {
            properties: [("classname", "infodecal"), ("texture", "A\\Wall")]
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .into(),
        }],
        brush_models: vec![BrushModel {
            id: 1,
            surfaces: vec![face("maps/m/a/wall_wvt_patch")],
            brushes: Vec::new(),
            mins: glam::Vec3::ZERO,
            maxs: glam::Vec3::ZERO,
        }],
        brushes: vec![Brush::cuboid(
            glam::Vec3::splat(-9.),
            glam::Vec3::splat(-1.),
            1,
        )],
        brush_side_materials: vec![vec!["a/wall".into(); 6]],
        reflections: [("a/own".to_owned(), 3.)].into(),
        ..World::default()
    }
}

fn text(world: &World) -> String {
    let made = (&world.surfaces, &world.brush_side_materials);
    format!("{made:?}{:?}{}", world.reflections, world.brushes.len())
}

fn shown(library: Library) -> World {
    let mut world = installed();
    MapExtensions::of(library).extend("hl2", "m", &mut world, &NO_MODELS);
    world
}

#[test]
fn a_style_says_only_what_differs_and_null_takes_a_key_back() {
    let reflections = json!({ "a/both": null, "a/file": 4, "a/own": null, "a/new": 1 });
    let night = json!([{ "style": "Night", "reflections": reflections }, { "style": "day" }]);
    let extensions = |used| styled(night.clone(), used).unwrap();
    let list = |world: World| -> Vec<(String, f32)> { world.reflections.into_iter().collect() };
    let of =
        |all: &[(&str, f32)]| -> Vec<_> { all.iter().map(|(k, v)| ((*k).into(), *v)).collect() };
    let night = list(shown(extensions("NIGHT")));
    assert_eq!(night, of(&[("a/file", 4.), ("a/new", 1.), ("a/own", 3.)]));
    let plain = of(&[("a/both", 2.), ("a/file", 2.), ("a/own", 3.)]);
    for used in [DEFAULT, "day"] {
        assert_eq!(list(shown(extensions(used))), plain);
    }
    // Two files of a map may each have a part of it.
    let more = json!({ "game": "hl2", "map": "m", "name": "more",
        "styles": [{ "style": "day", "reflections": { "a/more": 5 } }] });
    let files = [
        file(json!({ "styles": [{ "style": "day", "reflections": { "a/one": 6 } }] })),
        more.to_string(),
    ];
    let files = files.each_ref().map(String::as_str);
    let day = Library::parse(DESCRIPTORS, &files)
        .unwrap()
        .using("day")
        .unwrap();
    let day = shown(day).reflections;
    assert_eq!((day["a/one"], day["a/more"]), (6., 5.));
}

#[test]
fn a_material_is_replaced_on_all_that_shows_it() {
    let swatches = json!({ "a/wall": "C/Night", "b/other": { "base": "c/lamp", "glow": 1 } });
    let night = json!([{ "style": "night", "materials": swatches }]);
    let world = shown(styled(night, "night").unwrap());
    let names =
        |faces: &[Surface]| -> Vec<String> { faces.iter().map(|s| s.material.clone()).collect() };
    let faces = names(&world.surfaces);
    assert_eq!(faces[..3], ["c/night", "c/night", "c/lamp?glow=1"]);
    assert!(
        faces.len() > 3 && faces[3..].iter().all(|m| m == "c/night"),
        "added ones too"
    );
    assert_eq!(names(&world.overlays), ["c/night?tint=1,2,3"]);
    assert_eq!(names(&world.brush_models[0].surfaces), ["c/night"]);
    assert_eq!(world.entities[0].get("texture"), Some("c/night"));
    assert!(
        world
            .brush_side_materials
            .iter()
            .flatten()
            .all(|m| m == "c/night")
    );
    // The variant of one place alone.
    let variant = "maps/m/a/wall_-12_0_300";
    let one = json!([{ "style": "one", "materials": { variant: "c/one" } }]);
    let world = shown(styled(one, "one").unwrap());
    assert_eq!(names(&world.surfaces)[..2], ["a/wall", "c/one"]);
    // The file's own hold without a style, and one may take a part of them back.
    let styles = json!([{ "style": "but", "materials": { variant: null } },
        { "style": "back", "materials": { "a/wall": null } }]);
    let file = file(json!({ "materials": swatches, "styles": styles }));
    for (used, expected) in [
        (DEFAULT, ["c/night", "c/night", "c/lamp?glow=1"]),
        ("but", ["c/night", variant, "c/lamp?glow=1"]),
        ("back", ["a/wall", variant, "c/lamp?glow=1"]),
    ] {
        let library = Library::parse(DESCRIPTORS, &[&file]).unwrap();
        let world = shown(library.using(used).unwrap());
        assert_eq!(names(&world.surfaces)[..3], expected, "{used}");
    }
}

/// The light is that of the materials as the files have them, whatever a style shows.
#[test]
fn a_style_leaves_the_light_as_it_is() {
    let lamp = WorldLight {
        origin: glam::Vec3::new(72., 32., 32.),
        intensity: glam::Vec3::splat(200.),
        normal: glam::Vec3::NEG_Z,
        kind: EmitType::Point,
        style: 0,
        stopdot: 0.,
        stopdot2: 0.,
        exponent: 0.,
        radius: 0.,
        attenuation: [0., 0., 1.],
        flags: 0,
    };
    // The second box stands before the first and gets light from it.
    let night = json!([{ "style": "night", "materials": { "a/wall": "c/night" } }]);
    let own = json!({ "styles": night, "brushes": [
        { "op": "add", "min": [0, 0, 0], "max": [64, 64, 64], "material": "a/wall" },
        { "op": "add", "min": [80, 0, 0], "max": [96, 64, 128], "material": "b/other" }] });
    let file = file(own);
    let light = |used: &str, white: &str| {
        let library = Library::parse(DESCRIPTORS, &[&file]).unwrap();
        let mut world = installed();
        world.reflectivity = [("a/wall", 0.1), ("c/night", 0.1), ("b/other", 0.1)]
            .map(|(name, r)| {
                (
                    name.to_owned(),
                    glam::Vec3::splat(if name == white { 0.9 } else { r }),
                )
            })
            .into();
        world.lighting = Some(std::sync::Arc::new(LightingData {
            lights: vec![lamp.clone()],
            ..Default::default()
        }));
        let extensions = MapExtensions::of(library.using(used).unwrap());
        extensions.extend("hl2", "m", &mut world, &NO_MODELS);
        let pages = world.lightmaps.iter();
        pages.map(|l| l.rgba.clone()).collect::<Vec<_>>()
    };
    let plain = light(DEFAULT, "c/night");
    assert_ne!(
        plain,
        light(DEFAULT, "a/wall"),
        "no light goes from one box to the other"
    );
    assert_eq!(light("night", "c/night"), plain);
}

#[test]
fn what_a_style_cannot_have_is_an_error_that_names_it() {
    let style = |key: &str, value: Value| {
        let mut style = json!({ "style": "night" });
        style[key] = value;
        style
    };
    let see_through = json!({ "a/b": { "base": "c/d", "opacity": 0.5 } });
    let unknown = json!({ "a/b": { "base": "c/d", "shine": 1 } });
    for (style, says) in [
        (
            style("weather", "x".into()),
            "night: unknown field `weather`",
        ),
        (
            style("material", json!({})),
            "night: unknown field `material`",
        ),
        (style("materials", json!({ "A/b": "c/d" })), "lower case"),
        (style("materials", json!({ "a/b": "" })), "a/b: no material"),
        (style("materials", unknown), "shine"),
        (style("materials", see_through), "opacity"),
        (
            style("reflections", json!({ "a/b": -1 })),
            "not zero or positive",
        ),
        (style("style", "Late Night".into()), "a name is made of"),
        (style("style", "Default".into()), "set it at its top level"),
        (style("map", "m".into()), "map: only the map file itself"),
        (
            style("placed", json!([])),
            "placed: only the map file itself",
        ),
        (json!({ "materials": {} }), "no \"style\""),
    ] {
        let error = styled(json!([style]), DEFAULT).err().expect(says);
        let named = error.starts_with("m_ext: style ");
        assert!(named && error.contains(says), "{error}");
    }
    let twice = json!([{ "style": "night" }, { "style": "Night" }]);
    let error = styled(twice, DEFAULT).err().unwrap();
    assert_eq!(error, "m_ext: style night is there twice");
    let error = styled(json!([{ "style": "night" }]), "nihgt")
        .err()
        .unwrap();
    assert_eq!(error, "no style nihgt; there are default, night");
    let own = file(json!({ "materials": { "A/b": "c/d" } }));
    let error = Library::parse(DESCRIPTORS, &[&own]).err().unwrap();
    assert!(error.contains("lower case"), "{error}");
}

/// A style may use a circuit's name again only where no file has it.
#[test]
fn circuits_of_a_style_clash_only_with_those_of_a_file() {
    let hall = json!({ "hall": {} });
    let two = json!([{ "style": "night", "circuits": hall }, { "style": "day", "circuits": hall }]);
    assert!(styled(two.clone(), "night").is_ok());
    let file = file(json!({ "circuits": hall, "styles": two }));
    let library = Library::parse(DESCRIPTORS, &[&file]).unwrap();
    let error = library.using("night").err().unwrap();
    assert!(error.contains("circuit hall is in both"), "{error}");
}

const EDITS: &str = r#"{ "game": "hl2", "map": "m", "name": "edits", "brushes": [
    { "op": "paint", "brush": [[0, 0, 0], [64, 64, 64]], "side": "+z", "material": "b/edit" }] }"#;

#[test]
fn a_style_is_shown_by_name_until_another_is() {
    let more =
        json!({ "op": "add", "min": [100, 0, 0], "max": [164, 64, 64], "material": "a/more" });
    let night = file(json!({ "styles": [{ "style": "night",
        "materials": { "a/wall": "c/night" }, "brushes": [more] }] }));
    let maps = [("m_ext.jsonc", night.as_str()), ("m_edits.json", EDITS)];
    let root = folder("styles", &[], &maps);
    let extensions = MapExtensions::unloaded().unwrap();
    let build = |map: &str| {
        let mut world = installed();
        extensions.extend("hl2", map, &mut world, &NO_MODELS);
        extensions.on_screen(map);
        (text(&world), extensions.take_report().join("\n"))
    };
    let alone = root.join("maps/m_ext.jsonc");
    extensions.load(alone.to_str(), Some("night")).unwrap();
    assert!(build("m").0.contains("c/night"));
    extensions.load(root.to_str(), None).unwrap();
    let plain = build("m").0;
    assert!(
        plain.contains("b/edit") && !plain.contains("c/night"),
        "{plain}"
    );
    let line = extensions.reload(Some("Night")).unwrap();
    assert!(line.ends_with("style Night"), "{line}");
    let dark = build("m").0;
    // The edit still finds its brush, and what the style adds is there.
    assert!(dark.contains("b/edit") && dark.contains("c/night") && dark.contains("a/more"));
    let status = extensions.status();
    assert!(status.contains("style night (m_ext)"), "{status}");
    // Another map and back: the style stays. So it does when a name is wrong.
    build("other");
    assert!(
        extensions
            .status()
            .contains("style night (not of this map)")
    );
    assert_eq!(build("m").0, dark);
    let says = "map_ext: no style day; there are default, night; keeping the previous set";
    assert_eq!(extensions.reload(Some("day")).unwrap_err(), says);
    let (same, report) = build("m");
    assert!(same == dark && !report.contains("no style"), "{report}");
    // Nor does one that cannot be read or shown change anything, and the command says so.
    let ext = root.join("maps/m_ext.jsonc");
    let check = |name: &str| match name {
        "c/gone" => Err(format!("no material {name}")),
        _ => Ok(()),
    };
    extensions.state().materials = Some(std::sync::Arc::new(check));
    for (own, other, says) in [
        (
            "c/night",
            "c/gone",
            "style night: materials: no material c/gone",
        ),
        (
            "\"materials\"",
            "\"weather\"",
            "style night: unknown field `weather`",
        ),
        ("\"a/wall\":", "\"A/wall\":", "lower case"),
    ] {
        std::fs::write(&ext, night.replace(own, other)).unwrap();
        let error = extensions.reload(Some("night")).unwrap_err();
        let kept = error.ends_with("; keeping the previous set");
        assert!(kept && error.contains(says), "{error}");
        assert_eq!(build("m").0, dark);
    }
    std::fs::write(&ext, &night).unwrap();
    // An edit from the console leaves the style on.
    let paint = r#"{ "op": "paint", "brush": [[0, 0, 0], [64, 64, 64]], "side": "+x", "material": "b/live" }"#;
    extensions
        .brush_edit("m", &serde_json::from_str(paint).unwrap())
        .unwrap();
    let edited = build("m").0;
    assert!(edited.contains("b/live") && edited.contains("c/night"));
    // A pushed file keeps the style on, unless it no longer has it; `reload` names none.
    let error = extensions.push(MAP).unwrap_err();
    assert!(error.contains("no style night"), "{error}");
    extensions
        .push(&night.replace("c/night", "c/pushed"))
        .unwrap();
    assert!(build("m").0.contains("c/pushed"));
    std::fs::write(root.join("maps/m_edits.json"), EDITS).unwrap();
    extensions.reload(None).unwrap();
    assert_eq!(build("m").0, plain);
    extensions.clear().unwrap();
    assert!(extensions.reload(Some("night")).is_err(), "no folder here");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_material_that_is_not_installed_is_refused_by_name() {
    let check = |name: &str| match name {
        "c/gone" => Err(format!("no material {name}")),
        _ if name.starts_with("maps/") => Err("asked for a variant".into()),
        _ => Ok(()),
    };
    let checked = |materials: Value, on: (&str, &str)| {
        let style = json!([{ "style": "night", "materials": materials }]);
        let library = styled(style, DEFAULT).unwrap();
        crate::styles::check_shown(&library.maps, on, &check)
    };
    let gone = json!({ "a/wall": "c/gone", "maps/m/a/wall_1_2_3": "a/wall" });
    let error = checked(gone.clone(), ("hl2", "m")).unwrap_err();
    assert_eq!(error, "m_ext: style night: materials: no material c/gone");
    assert!(checked(gone, ("ep2", "m")).is_ok());
    // What a map has of its own is known only while that map is there.
    let own = json!({ "a/wall": "maps/m/a/wall_1_2_3" });
    assert!(checked(own.clone(), ("hl2", "other")).is_ok());
    assert!(checked(own, ("hl2", "m")).is_err());
}

/// Two files of a map may not set one key: neither would be the one to count.
#[test]
fn a_key_that_two_files_set_is_an_error() {
    let more = |keys: Value| {
        let mut more = json!({ "game": "hl2", "map": "m", "name": "more" });
        let keys = keys.as_object().unwrap().clone();
        more.as_object_mut().unwrap().extend(keys);
        more.to_string()
    };
    let of = |key: &str| json!({ "styles": [{ "style": "night", key: { "a/b": 1 } }] });
    let swatch = json!({ "a/b": "c/d" });
    let styled = json!({ "styles": [{ "style": "night", "materials": swatch }] });
    for (keys, says) in [
        (json!({ "materials": swatch }), "material a/b is set"),
        (styled, "material a/b of style night is set"),
        (of("reflections"), "reflection a/b of style night is set"),
    ] {
        let files = [file(keys.clone()), more(keys)];
        let files = files.each_ref().map(String::as_str);
        let error = Library::parse(DESCRIPTORS, &files).err().expect(says);
        assert!(error.starts_with(says), "{error}");
    }
}

/// A style builds with the descriptors of its file.
#[test]
fn a_style_s_rooms_use_the_descriptors_of_its_file() {
    let room = json!({ "building_id": "b", "kit": "own.room", "storeys": [{ "z": [0, 128],
        "rooms": [{ "room_id": "a", "min": [200, 0], "max": [456, 256],
            "wall_max_x": { "openings": [{ "opening": "door.plain", "x": 104, "to": "b" }] } },
            { "room_id": "b", "min": [464, 0], "max": [720, 256] }] }] });
    let night = json!([{ "style": "night", "buildings": [room] }]);
    let error = styled(night.clone(), "night").err().unwrap();
    assert!(error.contains("own.room"), "{error}");
    let kit = json!([{ "id": "own.room", "kind": "room", "floor": "floor.wood",
        "ceiling": "ceiling.plaster", "walls": "wall.plaster", "reveal": "reveal.concrete" }]);
    let file = file(json!({ "descriptors": kit, "styles": night }));
    let library = Library::parse(DESCRIPTORS, &[&file]).unwrap();
    let plain = shown(library.clone()).surfaces.len();
    assert!(shown(library.using("night").unwrap()).surfaces.len() > plain);
}

/// A style that comes and goes leaves nothing behind: not on the walls, their variants for reflections, the map's own brush
/// entities or the baked light.
#[test]
#[ignore = "needs the owned installation"]
fn owned_station_is_the_same_after_a_style() {
    use source_assets::{bsp::Bsp, install, vpk::Vfs};
    const STATION: &str = "d1_trainstation_02";
    let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
    let map = vfs.read(&format!("maps/{STATION}.bsp")).unwrap().unwrap();
    let installed = Bsp::parse(&map).unwrap().world(STATION).unwrap();
    // The material with the most variants on the world, and one of a brush entity.
    let variant = |name: &str| {
        let plain = crate::styles::plain(name, STATION);
        (plain != name).then(|| plain.to_owned())
    };
    let wall = installed
        .surfaces
        .iter()
        .find_map(|s| variant(&s.material))
        .unwrap();
    let mut models = installed.brush_models.iter().flat_map(|m| &m.surfaces);
    let entity = models.find(|s| variant(&s.material).is_none()).unwrap();
    let night = json!({ "game": "hl2", "map": STATION, "name": "more", "styles": [{ "style": "night",
        "materials": { wall.as_str(): "c/wall", entity.material.as_str(): "c/entity" } }] });
    let night = night.to_string();
    let extensions = |used: &str| {
        let library = Library::parse(DESCRIPTORS, &[crate::MAPS[0], &night]).unwrap();
        MapExtensions::of(library.using(used).unwrap())
    };
    let build = |extensions: &MapExtensions| {
        let mut world = Bsp::parse(&map).unwrap().world(STATION).unwrap();
        extensions.extend("hl2", STATION, &mut world, &NO_MODELS);
        world
    };
    let whole = |world: &World| (text(world), format!("{:?}", world.lightmaps));
    let plain = build(&extensions(DEFAULT));
    let slab = "maps/d1_trainstation_02/concrete/concretefloor019a_-2790_-988_73";
    assert_eq!(plain.reflections[slab], 1.);
    let live = extensions("night");
    let dark = build(&live);
    assert_eq!(whole(&dark).1, whole(&plain).1);
    let count = |world: &World, name: &str| {
        let models = world.brush_models.iter().flat_map(|m| &m.surfaces);
        world
            .surfaces
            .iter()
            .chain(models)
            .filter(|s| s.material == name)
            .count()
    };
    assert!(count(&dark, "c/wall") > 0 && count(&dark, "c/entity") > 0);
    let left = dark
        .surfaces
        .iter()
        .filter(|s| variant(&s.material).as_ref() == Some(&wall));
    assert_eq!(left.count(), 0);
    // The same instance shows the default again, with what it baked for the other.
    let library = Library::clone(&live.current());
    live.state().library = std::sync::Arc::new(library.using(DEFAULT).unwrap());
    assert!(whole(&build(&live)) == whole(&plain));
}

/// The brushes a style added or changed are its own: the `edits` file goes before it.
#[test]
fn the_brushes_of_a_style_are_told_from_the_others() {
    let night = json!({ "style": "night", "brushes": [
        { "op": "paint", "brush": [[0, 0, 0], [64, 64, 64]], "side": "+z", "material": "b/top" },
        { "op": "add", "min": [100, 0, 0], "max": [164, 64, 64], "material": "a/more" }] });
    let turned = json!({ "style": "turned", "brushes": [
        { "op": "paint", "brush": [[0, 0, 0], [64, 64, 64]], "side": "+z",
            "texture": { "angle": 90 } }] });
    let styles = json!([night, turned]);
    for (used, own) in [
        ("night", vec![1, 2]),
        ("turned", vec![1]),
        (DEFAULT, vec![]),
    ] {
        let library = styled(styles.clone(), used).unwrap();
        let bakes = crate::bake::Cache::default();
        let on = ("hl2", "m");
        let applied = library.apply(on, &mut installed(), (&bakes, &NO_MODELS));
        assert_eq!(
            applied.styled.into_iter().collect::<Vec<_>>(),
            own,
            "{used}"
        );
    }
}

#[test]
fn a_pushed_file_with_a_missing_material_is_refused() {
    let extensions = MapExtensions::of(styled(json!([]), DEFAULT).unwrap());
    extensions.extend("hl2", "m", &mut installed(), &NO_MODELS);
    let check = |name: &str| {
        (name != "c/gone")
            .then_some(())
            .ok_or(format!("no material {name}"))
    };
    extensions.state().materials = Some(std::sync::Arc::new(check));
    let push = |to: &str| extensions.push(&file(json!({ "materials": { "a/wall": to } })));
    let error = push("c/gone").unwrap_err();
    assert!(
        error.contains("m_ext: materials: no material c/gone"),
        "{error}"
    );
    push("c/night").unwrap();
}
