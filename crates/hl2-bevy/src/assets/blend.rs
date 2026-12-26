//! Secondary textures a material names by key: the eyes' `$iris`, and WorldVertexTransition's
//! `$basetexture2` (Source SDK `lightmappedgeneric_ps2_3_x.h`: the two bases are lerped by
//! vertex alpha; displacements carry that alpha per vertex).
use super::{Definition, MaterialData, asset_path, cached_texture};
use anyhow::{Context, Result};
use source_assets::{vpk::Vfs, vtf::GpuImage};
use std::{collections::BTreeMap, sync::Arc};

/// The texture cache and the map's decoded-byte budget.
pub(super) type Textures<'a> = (&'a mut BTreeMap<String, Arc<GpuImage>>, &'a mut usize);

/// The texture the definition names under `key`, or `None` when it names none.
pub(super) fn named_texture(
    vfs: &Vfs,
    definition: &Definition,
    key: &str,
    (cache, decoded_bytes): Textures,
    quality: (i32, bool),
) -> Result<Option<(String, Arc<GpuImage>)>> {
    let Some(name) = definition.properties.get(key) else {
        return Ok(None);
    };
    let path = asset_path(name, ".vtf")?;
    let image = cached_texture(cache, decoded_bytes, &path, quality, || {
        vfs.read(&path)?
            .with_context(|| format!("VTF absent: {path}"))
    })?;
    Ok(Some((path, image)))
}

/// The key of the texture a material lerps to by vertex alpha.
pub(super) fn second_base_key(definition: &Definition) -> Option<&'static str> {
    (!super::clouds::is(definition)).then_some("$basetexture2")
}

/// Loads `$basetexture2` into `material` when the definition names one.
pub(super) fn load_second_base(
    vfs: &Vfs,
    definition: &Definition,
    material: &mut MaterialData,
    textures: Textures,
    quality: (i32, bool),
) -> Result<()> {
    if let Some(key) = second_base_key(definition) {
        material.base2 = named_texture(vfs, definition, key, textures, quality)?;
    }
    Ok(())
}

/// The key of the material's extra texture: WorldVertexTransition's `$blendmodulatetexture`,
/// which reshapes the vertex-alpha blend (`lightmappedgeneric_ps2_3_x.h` FANCY_BLENDING), a
/// VertexLitGeneric `$selfillummask`, VolumeClouds' outer texture or a Core's colors.
pub(super) fn aux_key(definition: &Definition) -> Option<&'static str> {
    let p = &definition.properties;
    if super::clouds::is(definition) {
        return Some(super::clouds::OUTER);
    }
    if let Some(key) = super::refract::core_color_key(definition) {
        return Some(key);
    }
    if p.contains_key("$basetexture2") {
        return p
            .contains_key("$blendmodulatetexture")
            .then_some("$blendmodulatetexture");
    }
    let vertex_lit = definition.shader.eq_ignore_ascii_case("VertexLitGeneric");
    (vertex_lit && p.contains_key("$selfillum") && p.contains_key("$selfillummask"))
        .then_some("$selfillummask")
}

pub(super) fn diffuse_bump(def: &Definition) -> anyhow::Result<bool> {
    let world_lit = def.shader.eq_ignore_ascii_case("LightmappedGeneric")
        || def.shader.eq_ignore_ascii_case("WorldVertexTransition");
    let studio = def.shader.eq_ignore_ascii_case("VertexLitGeneric")
        && super::scalar(&def.properties, "$ssbump", 0.)? == 0.;
    if !(world_lit || studio) || !def.properties.contains_key("$bumpmap") {
        return Ok(false);
    }
    Ok(super::scalar(&def.properties, "$nodiffusebumplighting", 0.)?.trunc() == 0.)
}

pub(super) fn diffuse_bump_texture<'a>(
    def: &'a Definition,
    material: &MaterialData,
) -> Option<(&'a str, super::EnvmapMask)> {
    material.diffuse_bump.then(|| {
        def.properties.get("$bumpmap").map(|bump| {
            (
                bump.as_str(),
                super::EnvmapMask {
                    alpha: false,
                    bump: false,
                },
            )
        })
    })?
}

/// A terrain pair shares the first bump's linear reflection-mask slot.
/// Self-shadowed bump maps encode directional weights, not XYZ normals.
pub(super) fn dual_normal(def: &Definition) -> bool {
    def.shader.eq_ignore_ascii_case("WorldVertexTransition")
        && def.properties.contains_key("$basetexture2")
        && def.properties.contains_key("$bumpmap2")
}

/// Loads the extra texture (`aux_key`) into `material`.
pub(super) fn load_aux(
    vfs: &Vfs,
    definition: &Definition,
    material: &mut MaterialData,
    textures: Textures,
    quality: (i32, bool),
) -> Result<()> {
    if dual_normal(definition) {
        material.bump2 = named_texture(
            vfs,
            definition,
            "$bumpmap2",
            (&mut *textures.0, &mut *textures.1),
            quality,
        )?;
    }
    let Some(key) = aux_key(definition) else {
        return Ok(());
    };
    if let Some((path, image)) = named_texture(vfs, definition, key, textures, quality)? {
        material.aux = Some(image);
        material.aux_path = Some(path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::aux_key;
    use crate::assets::Definition;

    fn definition(shader: &str, keys: &[&str]) -> Definition {
        Definition {
            shader: shader.into(),
            properties: keys
                .iter()
                .map(|k| (k.to_string(), "t".to_string()))
                .collect(),
            proxies: Vec::new(),
        }
    }

    #[test]
    fn aux_texture_is_the_blend_modulation_or_the_self_illum_mask() {
        let wvt = [
            "$basetexture2",
            "$blendmodulatetexture",
            "$selfillummask",
            "$selfillum",
        ];
        let blended = definition("WorldVertexTransition", &wvt);
        assert_eq!(aux_key(&blended), Some("$blendmodulatetexture"));
        // A second base without modulation keeps the plain vertex-alpha blend.
        assert_eq!(
            aux_key(&definition("WorldVertexTransition", &wvt[..1])),
            None
        );
        let soldier = definition("VertexLitGeneric", &["$selfillum", "$selfillummask"]);
        assert_eq!(aux_key(&soldier), Some("$selfillummask"));
        assert_eq!(
            aux_key(&definition("VertexLitGeneric", &["$selfillummask"])),
            None
        );
        let world = definition("LightmappedGeneric", &["$selfillum", "$selfillummask"]);
        assert_eq!(aux_key(&world), None);
    }

    #[test]
    fn clouds_take_their_three_textures_and_no_vertex_blend() {
        let clouds = definition("VolumeClouds", &["$basetexture", "$basetexture2"]);
        assert_eq!(aux_key(&clouds), Some("$basetexture3"));
        assert_eq!(super::second_base_key(&clouds), None);
        let material = super::super::metadata(&clouds).unwrap();
        assert!(material.clouds && material.unlit);
        assert_eq!(
            super::super::refract::second_key(&clouds, &material),
            Some("$basetexture2")
        );
    }

    #[test]
    fn terrain_normals_accept_flat_base_and_directional_encoding() {
        let mut def = definition(
            "WorldVertexTransition",
            &["$basetexture2", "$bumpmap", "$bumpmap2"],
        );
        assert!(super::dual_normal(&def));
        def.properties.insert("$ssbump".into(), "1".into());
        assert!(super::super::envmap_mask(&def).unwrap().1.bump);
        def.properties.remove("$ssbump");
        def.properties.remove("$bumpmap");
        assert_eq!(
            super::super::envmap_mask(&def).unwrap().0,
            "dev/flat_normal"
        );
        def.properties.remove("$basetexture2");
        assert!(!super::dual_normal(&def));
    }

    #[test]
    #[ignore = "requires an owned installed Episode Two copy"]
    fn owned_portal_clouds_and_shock_shell_load() {
        let root = source_assets::install::discover().unwrap();
        let loaded = crate::assets::load(&root, "ep2", "ep2_background01").unwrap();
        let center = &loaded.materials["models/props_combine/combine_citadelcloudcenter"];
        assert!(center.clouds && center.base.is_some() && center.base2.is_none());
        assert!(center.iris.is_some() && center.aux.is_some());
        let shell = &loaded.materials["models/props_combine/sphere"];
        assert!(shell.refract.unwrap().aftershock.is_some() && shell.base.is_some());
    }

    #[test]
    #[ignore = "requires an owned installed Episode Two copy"]
    fn owned_outland_terrain_has_two_linear_normals() {
        let root = source_assets::install::discover().unwrap();
        let loaded = crate::assets::load(&root, "ep2", "ep2_outland_06").unwrap();
        let material = &loaded.materials["nature/blendsandweed005a"];
        assert!(material.envmap_bump && material.envmap_mask.is_some() && material.base2.is_some());
        let (path, image) = material.bump2.as_ref().unwrap();
        assert!(path.ends_with("nature/seaweed002a_normal.vtf") && image.width > 0);
    }

    #[test]
    #[ignore = "requires owned installed terrain materials"]
    fn owned_terrain_normal_pairs_resolve() {
        let root = source_assets::install::discover().unwrap();
        let mut count = 0;
        for game in ["hl2", "episodic", "ep2", "lostcoast"] {
            let vfs = source_assets::vpk::Vfs::mount_game(&root, game).unwrap();
            for path in vfs.list_game_files(game, "materials/", ".vmt") {
                if !path.contains("/blend") && !path.ends_with("canal_reeds.vmt") {
                    continue;
                }
                let name = path
                    .trim_start_matches("materials/")
                    .trim_end_matches(".vmt");
                let bytes = vfs.read(&path).unwrap().unwrap();
                let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
                if !text.contains("worldvertextransition")
                    || !text
                        .lines()
                        .any(|line| line.split("//").next().unwrap_or("").contains("$bumpmap2"))
                {
                    continue;
                }
                let def = super::super::definition(&vfs, name, 0, true)
                    .unwrap_or_else(|err| panic!("{game} {name}: {err}"));
                assert!(super::dual_normal(&def), "{game} {name}");

                let (first, _) = super::super::envmap_mask(&def).unwrap();
                for texture in [first, def.properties["$bumpmap2"].as_str()] {
                    let asset = super::asset_path(texture, ".vtf").unwrap();
                    assert!(
                        vfs.read_prefix(&asset, 4).unwrap().is_some(),
                        "{game} {name} {asset}"
                    );
                }
                count += 1;
            }
        }
        println!("terrain pairs: {count}");
        assert!(count >= 30);
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_canal_displacement_material_has_its_second_base() {
        let root = source_assets::install::discover().unwrap();
        let loaded = crate::assets::load(&root, "hl2", "d1_canals_01a").unwrap();
        // The map's cubemap patch of nature/blendmudmud001a (WorldVertexTransition).
        let (name, material) = loaded
            .materials
            .iter()
            .find(|(name, _)| name.contains("blendmudmud001a") && !name.contains("wvt_patch"))
            .expect("the canal's blended mud material");
        let (path, image) = material.base2.as_ref().expect("its $basetexture2");
        assert!(path.ends_with("nature/mudfloor002a.vtf"), "{name}: {path}");
        assert!(image.width > 0 && material.base.is_some());
        assert!(
            material.bump2.is_some() && material.envmap_bump,
            "DX9 bump pair"
        );
        // The compiler's brush version drops the second texture.
        let patched = loaded
            .materials
            .iter()
            .find(|(n, _)| n.contains("blendmudmud001a_wvt_patch"));
        assert!(patched.is_some_and(|(_, m)| m.base2.is_none()));
    }

    #[test]
    fn diffuse_bump_selects_bumpmap_and_ssbump_and_respects_opt_out() {
        let def = |shader: &str, pairs: &[(&str, &str)]| crate::assets::Definition {
            shader: shader.into(),
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            proxies: Vec::new(),
        };
        for (shader, expected) in [("VertexLitGeneric", true), ("UnlitGeneric", false)] {
            let studio = def(shader, &[("$bumpmap", "metal/normal")]);
            assert_eq!(super::diffuse_bump(&studio).unwrap(), expected);
        }
        let d_bump = def("LightmappedGeneric", &[("$bumpmap", "stone/bump")]);
        assert!(super::diffuse_bump(&d_bump).unwrap());
        let mut m = super::MaterialData::default();
        crate::assets::envmap_parameters(&d_bump, &mut m).unwrap();
        assert!(m.diffuse_bump && !m.ssbump);
        assert_eq!(
            super::diffuse_bump_texture(&d_bump, &m).map(|(t, _)| t),
            Some("stone/bump")
        );

        let d_ssbump = def(
            "LightmappedGeneric",
            &[("$bumpmap", "stone/ss"), ("$ssbump", "1")],
        );
        let mut m_ss = super::MaterialData::default();
        crate::assets::envmap_parameters(&d_ssbump, &mut m_ss).unwrap();
        assert!(m_ss.diffuse_bump && m_ss.ssbump);
        assert_eq!(crate::assets::envmap_mask(&d_ssbump), None);
        assert_eq!(
            super::diffuse_bump_texture(&d_ssbump, &m_ss).map(|(t, _)| t),
            Some("stone/ss")
        );

        let d_opt_out = def(
            "LightmappedGeneric",
            &[("$bumpmap", "stone/bump"), ("$nodiffusebumplighting", "1")],
        );
        assert!(!super::diffuse_bump(&d_opt_out).unwrap());
    }

    // Keep the lighting pilot tied to two instantiated skins of the same door.
    // The normal also masks reflections, so a highlight alone cannot prove diffuse lighting.
    #[test]
    #[ignore = "requires owned Station 02 materials"]
    fn station_studio_lighting_references() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount_game(&root, "hl2").unwrap();
        let map = crate::assets::load(&root, "hl2", "d1_trainstation_02").unwrap();
        let mut cache = std::collections::BTreeMap::new();
        let mut bytes = 0;
        for (skin, bumped, hinge) in [
            (3, true, [-3199., -2001., 118.]),
            (8, false, [-4489., -132., 22.]),
        ] {
            let name = format!("models/props_c17/door01a_skin{skin}");
            assert!(map.materials.contains_key(&name));
            let def = crate::assets::definition(&vfs, &name, 0, true).unwrap();
            assert!(def.shader.eq_ignore_ascii_case("VertexLitGeneric"));
            let normal =
                super::named_texture(&vfs, &def, "$bumpmap", (&mut cache, &mut bytes), (0, false))
                    .unwrap();
            assert_eq!(normal.is_some(), bumped, "{name}");
            assert_eq!(map.materials[&name].diffuse_bump, bumped);
            assert_eq!(
                def.properties.contains_key("$normalmapalphaenvmapmask"),
                bumped
            );
            let world = &map.world;
            let door = world
                .model_instances
                .iter()
                .find(|instance| {
                    instance
                        .model
                        .eq_ignore_ascii_case("models/props_c17/door01_left.mdl")
                        && instance.origin.distance(glam::Vec3::from_array(hinge)) < 0.1
                })
                .unwrap_or_else(|| panic!("missing door at {hinge:?}"));
            let part = world.model_assets[&door.asset_key()]
                .iter()
                .find(|part| part.material == name && !part.indices.is_empty())
                .unwrap();
            let mut batch = crate::rendering::Batch::default();
            batch.append(
                part,
                bevy::math::Mat4::IDENTITY,
                Some(&map.materials[&name]),
            );
            let mesh = batch.mesh();
            let tangents = mesh.attribute(bevy::prelude::Mesh::ATTRIBUTE_TANGENT);
            assert_eq!(tangents.is_some(), bumped);
            if bumped {
                let Some(bevy::mesh::VertexAttributeValues::Float32x4(values)) = tangents else {
                    panic!("missing VVD tangents")
                };
                let source = part.flex_source.as_ref().unwrap();
                assert_eq!(values.len(), part.vertices.len());
                assert!(values.iter().any(|t| t[3].abs() == 1.));
                for (t, &id) in values.iter().zip(&source.vertex_ids) {
                    let [x, y, z, w] = source.tangents[usize::from(id)];
                    if t[3] != 0. {
                        assert_eq!(t[3], w);
                        assert!(
                            glam::Vec3::new(x, z, -y)
                                .normalize()
                                .distance(glam::Vec3::new(t[0], t[1], t[2]))
                                < 1e-5
                        );
                    }
                }
            }
        }
    }
}
