//! Material names and reflectivity of the BSP's texdata lump.

use super::{i32le, index, u32le, vec3, BspTables};
use anyhow::{Context, Result};
use glam::Vec3;
use std::collections::BTreeMap;

/// Each texdata's reflectivity by material name; a material the compiler copied for a cubemap
/// (`maps/<map>/<name>_<x>_<y>_<z>`) also counts for the one it was made from.
pub(super) fn reflectivity(tables: &BspTables) -> Result<BTreeMap<String, Vec3>> {
    let mut out = BTreeMap::new();
    for record in &tables.texdata {
        let light = vec3(record, 0)?;
        let material = name(record, tables.strings, tables.table)?;
        if let Some(original) = cubemap_copy_of(&material) {
            out.entry(original.to_owned()).or_insert(light);
        }
        out.insert(material, light);
    }
    Ok(out)
}

/// The material a texdata record names, lower-case.
pub(super) fn name(td: &[u8], strings: &[u8], table: &[u8]) -> Result<String> {
    let offset = u32le(table, index(i32le(td, 12)?, table.len() / 4)? * 4)? as usize;
    let tail = strings
        .get(offset..)
        .context("texture string outside lump")?;
    let end = tail
        .iter()
        .position(|b| *b == 0)
        .context("unterminated texture string")?;
    Ok(std::str::from_utf8(&tail[..end])?.to_lowercase())
}

/// The material a compiler's cubemap copy was made from: `maps/<map>/<name>_<x>_<y>_<z>`.
fn cubemap_copy_of(name: &str) -> Option<&str> {
    let (_, mut rest) = name.strip_prefix("maps/")?.split_once('/')?;
    for _ in 0..3 {
        let (head, number) = rest.rsplit_once('_')?;
        number.parse::<i32>().ok()?;
        rest = head;
    }
    Some(rest)
}

#[cfg(test)]
mod tests {
    use super::super::Bsp;
    use super::cubemap_copy_of;
    use glam::Vec3;

    #[test]
    fn a_cubemap_copy_names_the_material_it_was_made_from() {
        assert_eq!(
            cubemap_copy_of("maps/m/stone/stonestair001a_-3063_-1387_200"),
            Some("stone/stonestair001a")
        );
        assert_eq!(cubemap_copy_of("maps/m/nature/grass_wvt_patch"), None);
        assert_eq!(cubemap_copy_of("stone/stonestair001a"), None);
    }
    #[test]
    #[ignore = "needs the owned installation"]
    fn owned_trainstation_materials_reflect_light() {
        let install = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount_game(&install, "hl2").unwrap();
        let data = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
        let world = Bsp::parse(&data).unwrap().world("m").unwrap();
        let seen = |s: &&modkit_core::Surface| world.reflectivity.contains_key(&s.material);
        assert!(world.surfaces.iter().all(|s| seen(&s)));
        let unit = |c: &Vec3| c.cmpge(Vec3::ZERO).all() && c.cmple(Vec3::ONE).all();
        assert!(world.reflectivity.values().all(unit));
        assert!(world.reflectivity.contains_key("stone/stonestair001a"));
    }
}
