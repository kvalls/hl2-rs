//! A static prop's VPhysics collision as the map loader reads it.
use super::{read_physics, ModelReport};
use crate::vpk::Vfs;
use anyhow::{Context, Result};
use modkit_core::{ConvexPiece, ModelInstance};
use std::collections::{BTreeMap, BTreeSet};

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

/// The collision a map instance takes from its `.phy` as it loads. A static prop with solid
/// mode 6 takes its pieces and surfaceprop; other solid modes warn once. A rotating door
/// takes its pieces (CBasePropDoor::Spawn is SOLID_VPHYSICS), so hardware drawn on the
/// panel, such as handles, does not block; one without a `.phy` keeps its drawn mesh.
pub(super) fn append_map_collision(
    collision: &mut BTreeMap<String, Vec<ConvexPiece>>,
    surfaceprops: &mut BTreeMap<String, String>,
    vfs: &Vfs,
    instance: &ModelInstance,
    report: &mut ModelReport,
    collision_modes_reported: &mut BTreeSet<(String, Option<u8>)>,
    collision_attempted: &mut BTreeSet<String>,
) {
    let door = instance.kind == "prop_door_rotating";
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
            &door,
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
