//! The map's own static props: taken out by a map file, and listed for writing one.

use crate::format::{MapExtension, StaticProp};
use crate::miniature::{Miniature, Space};
use glam::Vec3;
use modkit_core::{ModelInstance, World};

/// How far a prop may stand from the place a map file gives for it.
const NEAR: f32 = 1.;
#[cfg(any(test, feature = "bevy"))]
/// The most props `near` lists.
const LISTED: usize = 20;

/// The map's static props with their place in `World::model_instances`.
fn placed(world: &World) -> impl Iterator<Item = (usize, &ModelInstance)> {
    let all = world.model_instances.iter().enumerate();
    all.filter(|(_, i)| i.kind == "static_prop")
}

/// Marks the static props the file removes; returns how many, and a console line for each it
/// names that is not there.
pub(crate) fn remove(file: &MapExtension, world: &mut World) -> (usize, Vec<String>) {
    let mut problems = Vec::new();
    let mut removed = 0;
    for id in &file.remove_brush_doors {
        let door = world.entities.iter_mut().find(|e| {
            matches!(e.class(), "func_door" | "func_door_rotating")
                && e.get("hammerid").and_then(|s| s.parse::<u32>().ok()) == Some(*id)
        });
        if let Some(door) = door {
            // Keep later map references stable, dropping both the model and its I/O.
            door.properties = vec![("classname".into(), "info_null".into())];
            removed += 1;
        } else {
            problems.push(format!(
                "map_ext: {} no brush door with Hammer ID {id}",
                file.stem()
            ));
        }
    }
    for (n, prop) in file.remove_static_props.iter().enumerate() {
        let found = find(world, prop);
        match found {
            Some(index) => {
                world.removed_static_props.insert(index);
                removed += 1;
            }
            None => problems.push(format!(
                "map_ext: {} remove_static_props {}: no {} at {:?}",
                file.stem(),
                n + 1,
                prop.model,
                prop.origin
            )),
        }
    }
    (removed, problems)
}

/// Gives the static props the file names their looks; returns how many, and a console line for
/// each it names that is not there.
pub(crate) fn dress(file: &MapExtension, world: &mut World) -> (usize, Vec<String>) {
    let mut problems = Vec::new();
    let mut dressed = 0;
    for (n, prop) in file.look_static_props.iter().enumerate() {
        let id = StaticProp {
            space: prop.space,
            model: prop.model.clone(),
            origin: prop.origin,
        };
        let found = find(world, &id);
        let Some(index) = found else {
            problems.push(format!(
                "map_ext: {} look_static_props {}: no {} at {:?}",
                file.stem(),
                n + 1,
                prop.model,
                prop.origin
            ));
            continue;
        };
        let instance = &mut world.model_instances[index];
        let own = modkit_core::look::of(&instance.look).unwrap_or_default();
        instance.look = own.under(prop.look.0).name("");
        dressed += 1;
    }
    (dressed, problems)
}

/// The place of the static prop a file names and has not taken out: in the skybox by where it
/// appears from the map.
fn find(world: &World, prop: &StaticProp) -> Option<usize> {
    let sky = prop.space == Space::Sky;
    let camera = Miniature::of(world);
    let (at, near) = match (sky, camera) {
        (false, _) => (Vec3::from(prop.origin), NEAR),
        (true, Some(c)) => (c.placed(Vec3::from(prop.origin)), NEAR / c.scale()),
        (true, None) => return None,
    };
    let mut there = placed(world).filter(|(i, p)| {
        !world.removed_static_props.contains(i)
            && p.background == sky
            && p.model.eq_ignore_ascii_case(&prop.model)
            && p.origin.distance(at) <= near
    });
    there.next().map(|(i, _)| i)
}

#[cfg(any(test, feature = "bevy"))]
/// The static props within `radius` of `from`, nearest first, as a map file names them.
pub(crate) fn near(world: &World, from: Vec3, radius: f32) -> Vec<String> {
    // One of the skybox is where it appears from the map.
    let camera = Miniature::of(world);
    let seen = |p: &ModelInstance| match camera.filter(|_| p.background) {
        Some(c) => (c.seen(p.origin), r#""in": "sky", "#),
        None => (p.origin, ""),
    };
    let mut found: Vec<(f32, &ModelInstance)> = placed(world)
        .map(|(_, p)| (seen(p).0.distance(from), p))
        .filter(|(d, _)| *d <= radius)
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut lines = vec![format!(
        "map_ext props: {} static props within {radius} units{}",
        found.len(),
        if found.len() > LISTED {
            format!(", the nearest {LISTED}:")
        } else {
            String::new()
        }
    )];
    lines.extend(found.iter().take(LISTED).map(|(d, p)| {
        let (origin, space) = seen(p);
        let [x, y, z] = origin.to_array();
        format!(
            r#"{{ {space}"model": "{}", "origin": [{x}, {y}, {z}] }}  ({d:.0} units away)"#,
            p.model
        )
    }));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MapExtensions;
    use modkit_core::world_extension::WorldExtension;

    fn prop(model: &str, x: f32, kind: &str) -> ModelInstance {
        ModelInstance {
            background: false,
            model: model.into(),
            origin: Vec3::new(x, 0., 0.),
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: kind.into(),
            solid: true,
            solid_mode: Some(6),
            entity: None,
            look: String::new(),
        }
    }

    #[test]
    fn replacing_a_brush_door_keeps_its_slot_and_other_entities() {
        let mut file = MapExtension::edits_for("hl2", "m");
        file.remove_brush_doors = vec![12, 13];
        let entity = |class: &str, id: &str| modkit_core::Entity {
            properties: vec![
                ("classname".into(), class.into()),
                ("hammerid".into(), id.into()),
                ("model".into(), "*4".into()),
            ],
        };
        let mut world = World {
            entities: vec![
                entity("func_door", "12"),
                entity("func_button", "13"),
                entity("func_door", "14"),
            ],
            ..Default::default()
        };
        let (count, problems) = remove(&file, &mut world);
        assert_eq!(count, 1);
        assert_eq!(problems.len(), 1);
        assert_eq!(world.entities[0].class(), "info_null");
        assert_eq!(world.entities[0].get("model"), None);
        assert_eq!(world.entities[1].class(), "func_button");
        assert_eq!(world.entities[2].get("hammerid"), Some("14"));
    }

    fn street() -> World {
        World {
            model_instances: vec![
                prop("models/tree.mdl", 0., "static_prop"),
                prop("models/Tree.mdl", 100., "static_prop"),
                prop("models/tree.mdl", 200., "prop_dynamic"),
            ],
            ..Default::default()
        }
    }

    /// The slots stay, so the props after a removed one keep their number: the map's baked
    /// prop lighting goes by it.
    #[test]
    fn a_named_static_prop_is_marked_and_a_missing_one_reported() {
        let map = r#"{ "game": "hl2", "map": "m", "remove_static_props": [
            { "model": "models/tree.mdl", "origin": [100.4, 0, 0] },
            { "model": "models/tree.mdl", "origin": [200, 0, 0] },
            { "model": "models/bush.mdl", "origin": [0, 0, 0] } ] }"#;
        let extensions = MapExtensions::parse(&[], &[map]).unwrap();
        let mut world = street();
        assert_eq!(
            extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS),
            1
        );
        assert_eq!(world.removed_static_props, [1].into());
        assert_eq!(world.model_instances.len(), 3);
        let report = extensions.take_report();
        assert_eq!(report.len(), 3, "{report:?}");
        assert!(report[2].contains("no models/bush.mdl at"), "{report:?}");
    }

    #[test]
    fn the_list_is_nearest_first_and_can_be_pasted() {
        let lines = near(&street(), Vec3::new(90., 0., 0.), 95.);
        assert_eq!(lines.len(), 3);
        let json = lines[1].split("  (").next().unwrap();
        let first: StaticProp = serde_json::from_str(json).unwrap();
        assert_eq!(first.origin, [100., 0., 0.]);
    }
}
