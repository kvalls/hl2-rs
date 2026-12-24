//! A static prop's VPhysics collision as the map loader reads it.
use super::{read_physics, ModelReport};
use crate::vpk::Vfs;
use anyhow::{Context, Result};
use modkit_core::{ConvexPiece, Entity, ModelInstance, World};
use std::collections::{BTreeMap, BTreeSet};

/// Props that collide through their model's collision file (solid 6, also the editor's default)
/// collide with nothing when the model has none: VPhysicsInitStatic makes no object. The front
/// of d1_trainstation_02's food queue stands inside the dispenser's mesh this way.
pub(super) fn free_shapeless_props(world: &mut World, missing: impl Fn(&str) -> bool) {
    let mut known: BTreeMap<String, bool> = BTreeMap::new();
    for instance in &mut world.model_instances {
        let mode = instance.entity.map_or(instance.solid_mode, |id| {
            let solid = world.entities.get(id)?.get("solid").unwrap_or("6");
            solid.trim().parse().ok()
        });
        let shaped = matches!(
            instance.kind.as_str(),
            "static_prop" | "prop_dynamic" | "prop_dynamic_override" | "dynamic_prop"
        ) && mode == Some(6);
        if shaped && instance.solid {
            let stem = instance.model.trim_end_matches(".mdl").to_lowercase();
            let shapeless = *known
                .entry(stem)
                .or_insert_with_key(|stem| missing(&format!("{stem}.phy")));
            instance.solid = !shapeless;
        }
    }
}

/// A static prop's convex pieces (identity root) and its first solid's surfaceprop (the .phy
/// "solid" block, "default" without one): the static prop's VPhysics object reports it to
/// traces, whatever texture is drawn where the hull is hit.
pub fn read_static_collision(
    vfs: &Vfs,
    model: &str,
) -> Result<Option<(Vec<modkit_core::ConvexPiece>, String)>> {
    let stem = model.trim_end_matches(".mdl");
    let Some(phy) = vfs.read(&format!("{stem}.phy"))? else {
        return Ok(None);
    };
    let mdl = vfs.read(model)?.context("PHY companion MDL missing")?;
    let checksum = crate::phy::identity_root_checksum(&mdl)?;
    let pieces = crate::phy::read(&phy, checksum)?.pieces;
    let surfaceprop = crate::phy::read_keyvalues(&phy)
        .ok()
        .and_then(|entries| crate::phy::first_solid(&entries))
        .map_or_else(|| "default".into(), |solid| solid.surfaceprop);
    Ok(Some((pieces, surfaceprop)))
}

/// A SOLID_VPHYSICS `prop_dynamic` that moves with its parent.
pub fn moving_part(entity: &Entity) -> bool {
    entity.class().starts_with("prop_dynamic")
        && entity.get("solid") == Some("6")
        && entity
            .get("parentname")
            .is_some_and(|name| !name.is_empty())
}

/// The collision a map instance takes from its `.phy` as it loads. A static prop with solid
/// mode 6 takes its pieces and surfaceprop; other solid modes warn once. A rotating door
/// takes its pieces (CBasePropDoor::Spawn is SOLID_VPHYSICS), so hardware drawn on the
/// panel, such as handles, does not block; one without a `.phy` keeps its drawn mesh. So does a
/// `moving_part`.
pub(super) fn append_map_collision(
    collision: &mut BTreeMap<String, Vec<ConvexPiece>>,
    surfaceprops: &mut BTreeMap<String, String>,
    vfs: &Vfs,
    (instance, entities): (&ModelInstance, &[Entity]),
    report: &mut ModelReport,
    collision_modes_reported: &mut BTreeSet<(String, Option<u8>)>,
    collision_attempted: &mut BTreeSet<String>,
) {
    let entity = instance.entity.and_then(|id| entities.get(id));
    let part = entity.is_some_and(moving_part);
    let door = instance.kind == "prop_door_rotating" || part;
    if !instance.solid || !(door || instance.kind == "static_prop") || instance.background {
        return;
    }
    if !door && instance.solid_mode != Some(6) {
        if collision_modes_reported.insert((instance.asset_key(), instance.solid_mode)) {
            report.collision_warnings.push(format!(
                "{}: static-prop solid mode {:?} is unsupported; using render collision fallback",
                instance.model, instance.solid_mode
            ));
        }
        return;
    }
    if !collision_attempted.insert(instance.asset_key()) {
        return;
    }
    if door {
        match read_physics(vfs, &instance.model).and_then(|read| read.map(|r| r.1).transpose()) {
            Ok(Some(pieces)) => {
                collision.insert(instance.asset_key(), pieces);
            }
            Ok(None) => (),
            // One solid per bone (CDynamicProp's bone followers): it keeps its drawn mesh.
            Err(_) if part => (),
            Err(error) => report
                .collision_warnings
                .push(format!("{}: {error:#}", instance.model)),
        }
    } else if let Some((pieces, prop)) = static_collision(vfs, &instance.model, report) {
        collision.insert(instance.asset_key(), pieces);
        surfaceprops.insert(instance.asset_key(), prop);
    }
}

/// What a model's shape is for the map compiler (Source SDK `utils/vrad/vradstaticprops.cpp`): its
/// collision's pieces, or without collision the hull of each of its meshes.
impl modkit_core::world_extension::ModelShapes for Vfs {
    fn pieces(&self, model: &str) -> Vec<modkit_core::ConvexPiece> {
        if let Ok(Some((pieces, _))) = read_static_collision(self, model) {
            return pieces;
        }
        let meshes = super::read_model(self, model, 0).unwrap_or_default();
        let hulls = meshes.iter().filter_map(|mesh| {
            let points: Vec<_> = mesh.vertices.iter().map(|v| v.position).collect();
            super::hull::of(&points)
        });
        hulls.collect()
    }
}

/// A static prop's collision for the map loader, counted in `report`: None without a .phy or
/// when it cannot be read (the render collision fallback, with a warning).
pub(super) fn static_collision(
    vfs: &Vfs,
    model: &str,
    report: &mut super::ModelReport,
) -> Option<(Vec<modkit_core::ConvexPiece>, String)> {
    match read_static_collision(vfs, model) {
        Ok(Some((pieces, surfaceprop))) => {
            report.collision_models_loaded += 1;
            report.collision_pieces_loaded += pieces.len();
            Some((pieces, surfaceprop))
        }
        Ok(None) => {
            report.collision_models_missing += 1;
            None
        }
        Err(error) => {
            report.collision_warnings.push(format!(
                "{model}: {error:#}; using render collision fallback"
            ));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use modkit_core::{Entity, ModelInstance, World};

    #[test]
    #[ignore = "requires installed Half-Life 2"]
    fn a_door_collides_with_its_panel_not_its_handles() {
        use super::{append_map_collision, ModelInstance, ModelReport, Vfs};
        use std::collections::{BTreeMap, BTreeSet};
        let root = crate::install::discover().unwrap();
        let vfs = Vfs::mount_game(&root, "hl2").unwrap();
        let door = ModelInstance {
            kind: "prop_door_rotating".into(),
            model: "models/props_c17/door01_left.mdl".into(),
            solid: true,
            ..Default::default()
        };
        let mut collision = BTreeMap::new();
        append_map_collision(
            &mut collision,
            &mut BTreeMap::new(),
            &vfs,
            (&door, &[]),
            &mut ModelReport::default(),
            &mut BTreeSet::new(),
            &mut BTreeSet::new(),
        );
        let thickness = collision[&door.asset_key()]
            .iter()
            .flat_map(|piece| &piece.vertices)
            .fold(0f32, |most, vertex| most.max(vertex.x.abs()));
        assert!((0.9..1.1).contains(&thickness), "{thickness}");
    }

    #[test]
    #[ignore = "requires installed Half-Life 2"]
    fn an_attached_model_takes_its_pieces_or_keeps_its_mesh() {
        use super::{append_map_collision, Entity, ModelInstance, ModelReport, Vfs};
        let root = crate::install::discover().unwrap();
        let vfs = Vfs::mount_game(&root, "hl2").unwrap();
        let part = |model: &str| ModelInstance {
            kind: "prop_dynamic".into(),
            model: model.into(),
            solid: true,
            entity: Some(0),
            ..Default::default()
        };
        let keys = |solid: &str| Entity {
            properties: [
                ("classname", "prop_dynamic"),
                ("parentname", "lift"),
                ("solid", solid),
            ]
            .map(|(key, value)| (key.into(), value.into()))
            .into(),
        };
        let read = |model: &str, solid: &str| {
            let parent = keys(solid);
            let (part, mut collision) = (part(model), Default::default());
            let mut report = ModelReport::default();
            append_map_collision(
                &mut collision,
                &mut Default::default(),
                &vfs,
                (&part, std::slice::from_ref(&parent)),
                &mut report,
                &mut Default::default(),
                &mut Default::default(),
            );
            assert!(report.collision_warnings.is_empty(), "{model}");
            collision
                .remove(&part.asset_key())
                .map(|pieces| pieces.len())
        };
        assert_eq!(read("models/props_lab/elevatordoor.mdl", "6"), None);
        let panel = "models/props_debris/metal_panel01a.mdl";
        assert!(read(panel, "6") > Some(0));
        assert_eq!(read(panel, "2"), None);
    }

    #[test]
    fn a_prop_without_a_collision_file_collides_with_nothing() {
        let prop = |kind: &str, model: &str, solid: Option<&str>| {
            let mut properties = vec![("classname".into(), kind.into())];
            properties.extend(solid.map(|s| ("solid".into(), s.into())));
            let model = ModelInstance {
                model: model.into(),
                scale: 1.,
                kind: kind.into(),
                solid: true,
                ..Default::default()
            };
            (Entity { properties }, model)
        };
        let mut world = World::default();
        for (id, (entity, mut model)) in [
            prop("prop_dynamic", "models/Dispenser.mdl", Some("6")),
            prop("prop_dynamic", "models/dispenser.mdl", None),
            prop("prop_dynamic", "models/dispenser.mdl", Some("2")),
            prop("prop_dynamic", "models/crate.mdl", Some("6")),
            prop("prop_physics", "models/dispenser.mdl", None),
        ]
        .into_iter()
        .enumerate()
        {
            world.entities.push(entity);
            model.entity = Some(id);
            world.model_instances.push(model);
        }
        for mode in [6, 2] {
            world.model_instances.push(ModelInstance {
                solid_mode: Some(mode),
                ..prop("static_prop", "models/dispenser.mdl", None).1
            });
        }
        super::free_shapeless_props(&mut world, |file| file == "models/dispenser.phy");
        let solid: Vec<bool> = world.model_instances.iter().map(|m| m.solid).collect();
        assert_eq!(solid, [false, false, true, true, true, false, true]);
    }

    /// Owned files: the station bench and the plaza tree report their .phy surfaceprops.
    #[test]
    #[ignore]
    fn owned_static_props_read_their_phy_surfaceprops() {
        let vfs = crate::vpk::Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        for (model, expected) in [
            (
                "models/props_trainstation/bench_indoor001a.mdl",
                "wood_crate",
            ),
            ("models/props_foliage/tree_deciduous_01a.mdl", "wood_solid"),
        ] {
            let (pieces, surfaceprop) = super::read_static_collision(&vfs, model).unwrap().unwrap();
            assert!(!pieces.is_empty(), "{model}");
            assert_eq!(surfaceprop, expected, "{model}");
        }
    }
}
