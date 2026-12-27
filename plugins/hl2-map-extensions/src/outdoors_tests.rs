//! The sky, sun and fog of a map file: what they change on the map's own entities, and what a
//! style lays over them.

use crate::styles::DEFAULT;
use crate::{DESCRIPTORS, Library, MapExtensions, NO_MODELS, bake};
use glam::Vec3;
use modkit_core::lighting::{EmitType, LightingData, WorldLight};
use modkit_core::{Entity, World, world_extension::WorldExtension};
use serde_json::{Value, json};

fn entity(pairs: &[(&str, &str)]) -> Entity {
    let own = pairs.iter().map(|&(k, v)| (k.into(), v.into()));
    Entity {
        properties: own.collect(),
    }
}

/// `m` as installed, with light that comes from 35 degrees over yaw 345.
fn installed() -> World {
    let (rise, flat) = 35f32.to_radians().sin_cos();
    let (y, x) = 165f32.to_radians().sin_cos();
    let light = WorldLight {
        origin: Vec3::ZERO,
        intensity: Vec3::ONE,
        normal: Vec3::new(flat * x, flat * y, -rise),
        kind: EmitType::Sky,
        style: 0,
        stopdot: 0.,
        stopdot2: 0.,
        exponent: 0.,
        radius: 0.,
        attenuation: [0.; 3],
        flags: 0,
    };
    World {
        entities: vec![
            entity(&[("classname", "worldspawn"), ("skyname", "sky_a")]),
            entity(&[
                ("classname", "env_sun"),
                ("use_angles", "1"),
                ("angle", "7"),
                ("angles", "0 165 0"),
                ("pitch", "-25"),
                ("size", "8"),
                ("overlaysize", "-1"),
                ("rendercolor", "237 218 143"),
                ("HDRColorScale", ".7"),
            ]),
            entity(&[
                ("classname", "env_fog_controller"),
                ("fogenable", "0"),
                ("fogblend", "1"),
                ("fogcolor", "1 2 3"),
                ("fogstart", "512"),
            ]),
            entity(&[("classname", "sky_camera"), ("fogstart", "-2300")]),
            entity(&[("classname", "shadow_control"), ("angles", "80 165 0")]),
            entity(&[("classname", "shadow_control"), ("angles", "35 165 0")]),
        ],
        lighting: Some(std::sync::Arc::new(LightingData {
            lights: vec![light],
            ..LightingData::default()
        })),
        ..World::default()
    }
}

fn library(keys: Value, used: &str) -> Result<Library, String> {
    let mut file = json!({ "game": "hl2", "map": "m" });
    let keys = keys.as_object().unwrap().clone();
    file.as_object_mut().unwrap().extend(keys);
    Library::parse(DESCRIPTORS, &[&file.to_string()])?.using(used)
}

/// The map with these keys, and what the console says of it.
fn made(mut world: World, keys: Value, used: &str) -> (World, Vec<String>) {
    let extensions = MapExtensions::of(library(keys, used).unwrap());
    extensions.extend("hl2", "m", &mut world, &NO_MODELS);
    (world, extensions.take_report())
}

fn get<'a>(world: &'a World, class: &str, key: &str) -> &'a str {
    let own = world.entities.iter().find(|e| e.class() == class);
    own.and_then(|e| e.get(key)).unwrap_or("none")
}

#[test]
fn each_key_changes_what_the_map_says_and_nothing_else() {
    let plain = installed().entities;
    let properties = |all: &[Entity]| all.iter().map(|e| e.properties.clone()).collect::<Vec<_>>();
    let (same, _) = made(installed(), json!({ "sun": {}, "fog": {} }), DEFAULT);
    assert_eq!(same.entities[0].properties, plain[0].properties);
    assert_eq!(properties(&same.entities)[2..], properties(&plain)[2..]);

    let sky = json!({ "skybox": "sky_b" });
    let (world, _) = made(installed(), sky, DEFAULT);
    assert_eq!(get(&world, "worldspawn", "skyname"), "sky_b");
    assert_eq!(properties(&world.entities)[1..], properties(&plain)[1..]);
    let one = made(installed(), json!({ "skybox": "clouds/one" }), DEFAULT).0;
    assert_eq!(get(&one, "worldspawn", "skymaterial"), "clouds/one");
    assert_eq!(get(&one, "worldspawn", "skyname"), "sky_a");

    let disc = json!({ "material": "sprites/moon", "color": [1, 2, 3], "size": 4,
        "brightness": 0.5, "glare": { "size": 9, "color": [4, 5, 6] } });
    let sun = json!({ "sun": { "position": [90, 60], "disc": disc } });
    let (world, notes) = made(installed(), sun, DEFAULT);
    let of = |key: &str| get(&world, "env_sun", key);
    assert_eq!(
        [of("angles"), of("pitch"), of("angle")],
        ["-60 90 0", "-60", "none"]
    );
    assert_eq!(
        [of("material"), of("rendercolor"), of("size")],
        ["sprites/moon", "1 2 3", "4"]
    );
    assert_eq!(
        [of("overlaysize"), of("overlaycolor"), of("HDRColorScale")],
        ["9", "4 5 6", "0.5"]
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("degrees from where the light")),
        "{notes:?}"
    );
    let shadows = world
        .entities
        .iter()
        .filter(|e| e.class() == "shadow_control");
    let shadows: Vec<_> = shadows.map(|e| e.get("angles").unwrap()).collect();
    assert_eq!(
        shadows,
        ["80 90 0", "60 90 0"],
        "a slant of the map's own stays"
    );

    let fog = json!({ "fog": { "color": [9, 8, 7], "end": 900, "density": 0.5,
        "sky": { "start": 100 } } });
    let (world, _) = made(installed(), fog, DEFAULT);
    let of = |key: &str| get(&world, "env_fog_controller", key);
    assert_eq!(
        [of("fogenable"), of("fogcolor"), of("fogblend")],
        ["1", "9 8 7", "0"]
    );
    assert_eq!(
        [of("fogstart"), of("fogend"), of("fogmaxdensity")],
        ["512", "900", "0.5"]
    );
    assert_eq!(get(&world, "sky_camera", "fogstart"), "100");
    assert_eq!(get(&world, "sky_camera", "fogcolor"), "none");
}

#[test]
fn false_takes_a_part_out_and_a_map_without_one_gets_one() {
    let near = json!({ "sun": { "position": [165, 25], "disc": false }, "fog": false });
    let (world, notes) = made(installed(), near, DEFAULT);
    assert_eq!(get(&world, "env_sun", "size"), "0");
    assert_eq!(get(&world, "env_sun", "overlaysize"), "0");
    assert_eq!(get(&world, "env_fog_controller", "fogenable"), "0");
    assert_eq!(get(&world, "sky_camera", "fogenable"), "0");
    assert!(!notes.iter().any(|n| n.contains("degrees")), "{notes:?}");

    let bare = || World {
        entities: vec![entity(&[("classname", "worldspawn")])],
        ..installed()
    };
    let keys =
        json!({ "sun": { "disc": { "size": 5 } }, "fog": { "end": 700, "sky": { "end": 1 } } });
    let (world, notes) = made(bare(), keys, DEFAULT);
    assert_eq!(world.entities.len(), 3);
    assert_eq!(
        get(&world, "env_sun", "angles"),
        "-35 165 0",
        "where the light is"
    );
    assert_eq!(get(&world, "env_fog_controller", "fogend"), "700");
    assert!(
        notes.iter().any(|n| n.contains("no 3D skybox")),
        "{notes:?}"
    );
    let nothing = json!({ "sun": { "position": [165, 35], "disc": false }, "fog": { "sky": {} } });
    assert_eq!(made(bare(), nothing, DEFAULT).0.entities.len(), 1);
}

#[test]
fn a_style_lays_what_it_names_over_the_file() {
    let keys = json!({
        "skybox": "sky_b",
        "sun": { "position": [10, 20], "disc": { "size": 4, "color": [1, 1, 1] } },
        "fog": false,
        "styles": [
            { "style": "night", "skybox": "sky_n", "sun": { "disc": { "size": 6 } }, "fog": { "end": 5 } },
            { "style": "bare", "skybox": null, "sun": { "position": null, "disc": { "color": null } }, "fog": null },
            { "style": "dark", "sun": { "disc": false } },
        ],
    });
    let of = |used: &str| {
        let (world, _) = made(installed(), keys.clone(), used);
        let of = |class: &str, key: &str| get(&world, class, key).to_owned();
        let sun = ["pitch", "size", "rendercolor"].map(|key| of("env_sun", key));
        let fog = ["fogenable", "fogend"].map(|key| of("env_fog_controller", key));
        [of("worldspawn", "skyname"), sun.join(","), fog.join(",")]
    };
    assert_eq!(of(DEFAULT), ["sky_b", "-20,4,1 1 1", "0,none"]);
    assert_eq!(of("night"), ["sky_n", "-20,6,1 1 1", "1,5"]);
    assert_eq!(of("bare"), ["sky_a", "-25,4,237 218 143", "0,none"]);
    assert_eq!(of("dark"), ["sky_b", "-20,0,237 218 143", "0,none"]);
    // It adds nothing to the map that would need light.
    assert_eq!(library(keys, "night").unwrap().added().count(), 0);
}

#[test]
fn errors_name_the_place() {
    let error = |keys: Value| library(keys, DEFAULT).err().unwrap_or_default();
    for (keys, words) in [
        (json!({ "skybox": "" }), ["m_ext", "skybox"]),
        (json!({ "sun": { "disk": {} } }), ["sun", "disk"]),
        (
            json!({ "sun": { "disc": { "colour": 1 } } }),
            ["sun", "colour"],
        ),
        (json!({ "sun": { "disc": true } }), ["sun", "false"]),
        (json!({ "sun": { "position": [0, 91] } }), ["sun", "height"]),
        (json!({ "fog": { "density": 2 } }), ["fog", "density"]),
        (json!({ "fog": { "sky": { "sky": {} } } }), ["fog", "sky"]),
        (
            json!({ "styles": [{ "style": "n", "fog": { "far": null } }] }),
            ["style n", "far"],
        ),
    ] {
        let error = error(keys.clone());
        assert!(words.iter().all(|w| error.contains(w)), "{keys}: {error}");
    }
    let other = json!({ "game": "hl2", "map": "m", "name": "x", "fog": false }).to_string();
    let own = json!({ "game": "hl2", "map": "m", "fog": {} }).to_string();
    let twice = Library::parse(DESCRIPTORS, &[&own, &other]).err().unwrap();
    assert!(twice.contains("fog is set by both"), "{twice}");
}

#[test]
fn a_sky_and_sprites_that_are_not_there_are_refused() {
    let there = |name: &str| match name {
        "skybox/sky_brt" | "clouds/one" | "sprites/moon" => Ok(()),
        _ => Err(format!("no material {name}")),
    };
    let check = |keys: Value| {
        let extensions = MapExtensions::of(library(json!({}), DEFAULT).unwrap());
        extensions.extend("hl2", "m", &mut installed(), &NO_MODELS);
        extensions.state().materials = Some(std::sync::Arc::new(there));
        let mut file = json!({ "game": "hl2", "map": "m" });
        file.as_object_mut()
            .unwrap()
            .extend(keys.as_object().unwrap().clone());
        extensions.push(&file.to_string())
    };
    for good in [
        json!({ "skybox": "sky_b" }),
        json!({ "skybox": "clouds/one" }),
        json!({ "sun": { "disc": { "material": "sprites/moon.spr" } } }),
    ] {
        check(good).unwrap();
    }
    let gone = json!({ "styles": [{ "style": "n", "skybox": "sky_c" }] });
    let error = check(gone).unwrap_err();
    assert!(
        error.contains("style n: skybox") && error.contains("sky_c"),
        "{error}"
    );
    let glare = json!({ "sun": { "disc": { "glare": { "material": "sprites/x" } } } });
    assert!(check(glare).unwrap_err().contains("sprites/x"));
}

#[test]
fn the_light_does_not_come_from_them() {
    let bare = json!({ "game": "hl2", "map": "m" }).to_string();
    let full = json!({ "game": "hl2", "map": "m", "skybox": "a", "sun": {}, "fog": {} });
    assert_eq!(bake::source(&bare), bake::source(&full.to_string()));
}

#[test]
fn shadows_follow_the_sun_but_never_leave_the_ground() {
    let angles = |at: [f32; 2], own: &str| {
        let mut world = installed();
        world.entities[4] = entity(&[("classname", "shadow_control"), ("angles", own)]);
        let (world, _) = made(world, json!({ "sun": { "position": at } }), DEFAULT);
        world.entities[4].get("angles").unwrap().to_owned()
    };
    assert_eq!(
        angles([165., 35.], "80 30 0"),
        "80 30 0",
        "the map's own choice"
    );
    assert_eq!(angles([10., 35.], "80 30 0"), "80 10 0");
    assert_eq!(angles([10., -20.], "35 165 0"), "15 10 0");
    let mut none = installed();
    none.entities.retain(|e| e.class() != "shadow_control");
    let (_, notes) = made(none, json!({ "sun": { "position": [10, 35] } }), DEFAULT);
    assert!(
        notes.iter().any(|n| n.contains("shadow_control")),
        "{notes:?}"
    );
}

#[cfg(feature = "bevy")]
#[test]
fn what_the_map_has_is_printed_as_keys_that_change_nothing() {
    let mut map = installed();
    let set = |entity: &mut Entity, key: &str, value: &str| {
        entity.properties.retain(|(k, _)| k != key);
        entity.properties.push((key.into(), value.into()));
    };
    for id in [2, 3] {
        for (key, value) in [
            ("fogenable", "1"),
            ("fogblend", "1"),
            ("fogcolor2", "4 5 6"),
        ] {
            set(&mut map.entities[id], key, value);
        }
    }
    set(&mut map.entities[4], "angles", "80 30 0");
    let lines = crate::outdoors::report(&map, None);
    let keys = format!("{{{}}}", lines[1..].join("\n"));
    let keys: Value = crate::json::parse(&keys).unwrap_or_else(|e| panic!("{e}: {keys}"));
    assert_eq!(keys["sun"]["position"], json!([165., 35.]));
    assert_eq!(keys["fog"]["sky"]["color2"], json!([4, 5, 6]));
    let before = map.clone();
    let (world, notes) = made(map, keys, DEFAULT);
    assert!(!notes.iter().any(|n| n.contains("degrees")), "{notes:?}");
    assert_eq!(crate::outdoors::report(&world, None), lines);
    let fog = |w: &World| {
        fogs(w)
            .map(|e| [e.get("fogblend"), e.get("fogcolor2")].map(|v| v.unwrap().to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(fog(&world), fog(&before));
    for id in [4, 5] {
        assert_eq!(
            world.entities[id].properties,
            before.entities[id].properties
        );
    }
}

#[cfg(feature = "bevy")]
fn fogs(world: &World) -> impl Iterator<Item = &Entity> {
    world.entities[2..4].iter()
}
