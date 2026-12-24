//! A prop's VPhysics collision as the map loader reads it.
use std::collections::{BTreeMap, BTreeSet};

use crate::vpk::Vfs;
use anyhow::{Context, Result};
use modkit_core::{ConvexPiece, ModelInstance, World};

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

/// Notes a static prop whose solid mode has no collision of its own here yet, once per model.
pub(super) fn warn_unsupported_mode(
    instance: &ModelInstance,
    reported: &mut BTreeSet<(String, Option<u8>)>,
    report: &mut super::ModelReport,
) {
    if instance.solid
        && instance.kind == "static_prop"
        && !instance.background
        && instance.solid_mode != Some(6)
        && reported.insert((instance.asset_key(), instance.solid_mode))
    {
        report.collision_warnings.push(format!(
            "{}: static-prop solid mode {:?} is unsupported; using render collision fallback",
            instance.model, instance.solid_mode
        ));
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

/// The convex pieces of a prop that stays where it is put, and for a static prop what its
/// collision file says it is made of. A dynamic prop's pieces are taken as they are stored
/// (PhysModelCreateUnmoveable: whatever its root bone does); a file with several solids is not
/// read yet, and such a prop goes on colliding as it looks.
pub(super) fn compiled(
    vfs: &Vfs,
    instance: &ModelInstance,
    (collision, surfaceprops): (
        &mut BTreeMap<String, Vec<ConvexPiece>>,
        &mut BTreeMap<String, String>,
    ),
    report: &mut super::ModelReport,
) {
    let key = instance.asset_key();
    if instance.kind == "static_prop" {
        if let Some((pieces, prop)) = static_collision(vfs, &instance.model, report) {
            collision.insert(key.clone(), pieces);
            surfaceprops.insert(key, prop);
        }
        return;
    }
    let read = super::read_physics(vfs, &instance.model);
    if let Some((_, Ok(pieces))) = read.ok().flatten() {
        report.collision_models_loaded += 1;
        report.collision_pieces_loaded += pieces.len();
        collision.insert(key, pieces);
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
    fn a_prop_without_a_collision_file_collides_with_nothing() {
        let prop = |kind: &str, model: &str, solid: Option<&str>| {
            let mut properties = vec![("classname".into(), kind.into())];
            properties.extend(solid.map(|s| ("solid".into(), s.into())));
            let model = ModelInstance {
                background: false,
                model: model.into(),
                origin: glam::Vec3::ZERO,
                angles: glam::Vec3::ZERO,
                skin: 0,
                body: 0,
                scale: 1.,
                kind: kind.into(),
                solid: true,
                solid_mode: None,
                entity: None,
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
