//! `WorldVertexTransition` ground: a second texture fades in by the alpha that every displacement
//! vertex carries (Source SDK `materialsystem/stdshaders/worldvertextransition.cpp` and
//! `lightmappedgeneric_ps2_3_x.h`, BASETEXTURE2). Both textures lie at the first one's coordinates:
//! no shader reads `$basetexturetransform2`. Not built: `$blendmodulatetexture` (one material of the
//! campaign) and the normals of `$bumpmap2`.
use super::{Definition, MaterialData, textures::Textures};
use anyhow::Result;

/// Loads the second texture of a blended ground beside its base.
pub(super) fn load(
    definition: &Definition,
    material: &mut MaterialData,
    textures: &mut Textures,
) -> Result<()> {
    if second_texture(definition).is_some() {
        let (path, image) = textures.single(definition, "$basetexture2")?;
        material.iris_path = Some(path);
        material.iris = Some(image);
        material.blended = true;
    }
    Ok(())
}

/// The texture a blended ground fades to. The copies that the map compiler makes for flat brushes
/// (`.._wvt_patch`) name none.
fn second_texture(definition: &Definition) -> Option<&str> {
    let ground = is_ground(definition);
    let name = definition.properties.get("$basetexture2")?;
    ground.then_some(name.as_str())
}

/// Whether the material is lit and reflects like a `LightmappedGeneric` but may fade between two
/// textures (the shaders share one implementation).
pub(super) fn is_ground(definition: &Definition) -> bool {
    definition
        .shader
        .eq_ignore_ascii_case("worldvertextransition")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(shader: &str, keys: &[&str]) -> Definition {
        Definition {
            shader: shader.into(),
            properties: keys
                .iter()
                .map(|k| ((*k).to_owned(), "nature/mudfloor002a".to_owned()))
                .collect(),
            proxies: Vec::new(),
        }
    }

    #[test]
    fn only_a_world_vertex_transition_fades_to_its_second_texture() {
        let ground = definition("WorldVertexTransition", &["$basetexture2"]);
        assert_eq!(second_texture(&ground), Some("nature/mudfloor002a"));
        // The compiler's copy for a flat brush, and a shader that does not know the key.
        assert_eq!(
            second_texture(&definition("WorldVertexTransition", &["$basetexture"])),
            None
        );
        assert_eq!(
            second_texture(&definition("LightmappedGeneric", &["$basetexture2"])),
            None
        );
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_canal_banks_fade_between_mud_and_dirt() {
        let root = source_assets::install::discover().unwrap();
        let loaded = crate::assets::load(&root, "hl2", "d1_canals_01a").unwrap();
        let named = |part: &str| {
            let mut all = loaded.materials.iter();
            all.find(|(n, _)| {
                n.contains("blendmudmud001a") && n.ends_with("wvt_patch") == part.is_empty()
            })
            .map(|(n, m)| (n.clone(), m))
        };
        let (name, ground) = named("ground").expect("the bank's ground");
        assert!(ground.blended && ground.iris.is_some(), "{name}");
        assert!(
            ground
                .iris_path
                .as_ref()
                .unwrap()
                .ends_with("nature/mudfloor002a.vtf")
        );
        if let Some((name, flat)) = named("") {
            assert!(!flat.blended, "{name}");
        }
        // Its displacements carry both ends of the fade and what lies between.
        let alphas: std::collections::BTreeSet<u8> = loaded
            .world
            .terrain
            .iter()
            .filter(|s| s.material.contains("blendmudmud001a"))
            .flat_map(|s| s.vertices.iter().map(|v| v.color[3]))
            .collect();
        assert!(alphas.contains(&0) && alphas.contains(&255) && alphas.len() > 8);
    }
}
