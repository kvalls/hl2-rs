//! The reference page, `docs/map_ext.md`: it lists everything a map file can place,
//! and each of those works with the defaults it gives.

use crate::format::{Descriptor, Motion, Slide, Turn};
use crate::tests::digest;
use crate::{Catalog, DESCRIPTORS, MapExtensions};
use modkit_core::{World, world_extension::WorldExtension};
use std::path::Path;
use std::sync::LazyLock;

fn reference() -> &'static str {
    static PAGE: LazyLock<String> = LazyLock::new(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2);
        let page = root.expect("a checkout").join("docs/map_ext.md");
        std::fs::read_to_string(page).expect("the reference page")
    });
    &PAGE
}

/// The reference's line on an opening, lamp or link.
fn line(id: &str) -> &'static str {
    let mut lines = reference().lines().map(str::trim);
    let found = lines.find(|l| l.split_whitespace().next() == Some(id));
    found.unwrap_or_else(|| panic!("the reference has no {id}"))
}

/// Two storeys of two 256-unit rooms, 8 units apart, `a` with `keys` of its own. A facade in
/// front of `a` has `street` openings.
fn world(street: &str, keys: &str) -> World {
    made([street, keys], MapExtensions::dark)
}

fn made([street, keys]: [&str; 2], light: fn(MapExtensions) -> MapExtensions) -> World {
    let map = format!(
        r#"{{ "game": "hl2", "map": "m", "circuits": {{ "c": {{}} }}, "buildings": [{{ "building_id": "b", "kit": "room.basic",
          "facades": [{{ "facade_id": "f", "corner": [272, 0, 0], "facing": 0, "width": 256, "height": 128,
            "openings": [{street}] }}],
          "storeys": [
            {{ "z": [0, 128], "rooms": [
              {{ "room_id": "a", "min": [0, 0], "max": [256, 256] {keys} }},
              {{ "room_id": "b", "min": [0, -264], "max": [256, -8] }} ] }},
            {{ "z": [136, 256], "rooms": [{{ "room_id": "up", "min": [0, 0], "max": [256, 256] }}] }} ] }}] }}"#
    );
    let mut world = World::default();
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&map]);
    let extensions = extensions.unwrap_or_else(|e| panic!("{e}: {street}{keys}"));
    light(extensions).extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world
}

/// `short` builds the same as `full`, which spells the defaults out, and more than nothing. The
/// light is no part of that: see [`bakes`].
fn same(bare: &World, short: [&str; 2], full: [&str; 2], what: &str) {
    let built = digest(&made(short, MapExtensions::dark));
    assert_eq!(built, digest(&made(full, MapExtensions::dark)), "{what}");
    assert_ne!(built, digest(bare), "{what}");
}

/// The light of a building with these parts can be baked. It takes as long as a hundred of the
/// worlds above, so many parts share one bake; `bake::tests` are about the light itself.
fn bakes(parts: [&str; 2], what: &str) {
    let lit = made(parts, |extensions| extensions);
    assert!(!lit.lightmaps.is_empty(), "{what}");
}

#[test]
fn every_opening_works_with_the_listed_defaults() {
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    let inside = |o: &str| format!(r#", "wall_min_y": {{ "openings": [{o}] }}"#);
    let bare = world("", "");
    // One bake for each kind of opening and way to open: the light knows no more of them.
    let mut baked = std::collections::BTreeSet::new();
    for (id, descriptor) in &catalog.descriptors {
        let leaf = |id: &str| catalog.leaf(id).map(|l| l.motion);
        let (size, motion) = match descriptor {
            Descriptor::Opening(o) => {
                let motion = o.leaf.as_deref().and_then(leaf);
                (Some((o.width, o.height)), motion)
            }
            Descriptor::Window(w) => (w.width.zip(w.height), w.motion.moves()),
            Descriptor::Glass(_) => (None, None),
            Descriptor::Leaf(_) => (None, leaf(id)),
            _ => continue,
        };
        let listed = line(id);
        let (key, value) = match motion {
            Some(Motion::Turn(Turn { hinge, degrees, .. })) => {
                let edge = format!("{hinge:?}").to_lowercase();
                (r#""hinge": "#, format!(r#""{edge}", "turn": {degrees}"#))
            }
            Some(Motion::Slide(Slide::Left)) => (r#""slide": "#, r#""left""#.to_owned()),
            Some(Motion::Slide(way)) => panic!("{id}: {way:?} is not what the reference says"),
            None => ("", String::new()),
        };
        let extra = format!("{key}{value}");
        assert!(listed.contains(&extra), "{listed}: {extra}");
        let given = match size {
            Some((w, h)) => {
                assert!(listed.contains(&format!("{w} x {h}")), "{listed}");
                ""
            }
            None => {
                assert!(listed.contains("both required"), "{listed}");
                r#", "width": 60, "height": 60"#
            }
        };
        let (w, h) = size.unwrap_or((60., 60.));
        let comma = if extra.is_empty() { "" } else { ", " };
        let opens = match motion {
            Some(Motion::Turn(_)) => r#", "opens": "in""#,
            _ => "",
        };
        let opening = |to: &str, depth: f32| {
            let short = format!(r#"{{ "opening": "{id}", "x": 80, "to": "{to}"{given} }}"#);
            let full = format!(
                r#"{{ "opening": "{id}", "x": 80, "y": 0, "to": "{to}", "width": {w}, "height": {h},
                   "depth": {depth}{comma}{extra}{opens} }}"#
            );
            (short, full)
        };
        // Between rooms the wall is 8 thick; from the street it is 16.
        let (short, full) = opening("b", 4.);
        let within = inside(&short);
        same(&bare, ["", &within], ["", &inside(&full)], id);
        let (short, full) = opening("a", 8.);
        same(&bare, [&short, ""], [&full, ""], id);
        let kind = match descriptor {
            Descriptor::Opening(_) => "opening",
            Descriptor::Window(_) => "window",
            Descriptor::Glass(_) => "glass",
            _ => "leaf",
        };
        if baked.insert((kind, key)) {
            bakes([&short, &within], id);
        }
    }
}

#[test]
fn every_lamp_and_link_works_with_the_listed_defaults() {
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    let bare = world("", "");
    let (mut lamps, mut links) = ([const { Vec::new() }; 2], Vec::new());
    for (id, descriptor) in &catalog.descriptors {
        let (short, full) = match descriptor {
            Descriptor::Fixture(kit) => {
                let own = kit.switch.as_ref().map_or("", |_| r#", "controls": ["c"]"#);
                let on = |key: &str, at: &str| {
                    format!(r#", "{key}": {{ "fixtures": [{{ "fixture": "{id}"{own}{at} }}] }}"#)
                };
                let wall = line(id).contains("walls");
                let (key, y) = if wall {
                    ("wall_max_x", 64)
                } else {
                    ("ceiling", 128)
                };
                lamps[usize::from(wall)].push(format!(r#"{{ "fixture": "{id}"{own} }}"#));
                (on(key, ""), on(key, &format!(r#", "x": 128, "y": {y}"#)))
            }
            Descriptor::Stairs(_) | Descriptor::Ladder(_) => {
                let link = |more: &str| {
                    format!(r#", "links": [{{ "link": "{id}", "x": 0, "y": 128{more} }}]"#)
                };
                line(id);
                links.push(link(""));
                (link(""), link(r#", "yaw": 0, "link_id": "0""#))
            }
            _ => continue,
        };
        same(&bare, ["", &short], ["", &full], id);
    }
    let [ceiling, wall] = lamps.map(|l| l.join(", "));
    let all = format!(
        r#", "ceiling": {{ "fixtures": [{ceiling}] }}, "wall_max_x": {{ "fixtures": [{wall}] }}"#
    );
    bakes(["", &all], "every lamp");
    for link in links {
        bakes(["", &link], &link);
    }
}

#[test]
fn every_panel_is_listed_under_its_thickness_and_works() {
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    for (id, descriptor) in &catalog.descriptors {
        let Descriptor::Panel(panel) = descriptor else {
            continue;
        };
        let mut group = None;
        for l in reference().lines() {
            group = l.split_once("with thickness ").map(|(_, t)| t).or(group);
            if l.split_whitespace().any(|word| word == id) {
                break;
            }
        }
        let group = group.expect("listed");
        assert!(
            group.starts_with(&panel.thickness.to_string()),
            "{id}: {group}"
        );
        let style = format!(
            r#", "style": {{ "walls": "{id}", "floor": "{id}", "ceiling": "{id}", "thickness": 8 }}"#
        );
        let material = panel.material.to_ascii_lowercase();
        let built = world("", &style);
        assert!(
            built
                .surfaces
                .iter()
                .any(|s| s.material.eq_ignore_ascii_case(&material))
        );
    }
    let kits = catalog.descriptors.values().filter_map(|d| match d {
        Descriptor::Room(kit) => Some(kit),
        _ => None,
    });
    for kit in kits {
        for id in [&kit.id, &kit.walls, &kit.floor, &kit.ceiling, &kit.reveal] {
            assert!(reference().contains(id.as_str()), "{id}");
        }
    }
}
