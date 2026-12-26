//! Materials that are not one texture over the light: a monitor's picture, two textures over each
//! other, an eye's iris.
use super::{Definition, MaterialData, TwoTexture, scalar, textures::Textures};
use anyhow::{Result, bail};
use std::sync::Arc;

/// Whether the material shows what a `point_camera` sees.
pub(super) fn is_monitor(definition: &Definition) -> bool {
    let base = definition.properties.get("$basetexture");
    base.is_some_and(|base| base.eq_ignore_ascii_case("_rt_camera"))
}

pub(super) fn monitor(definition: &Definition, material: &mut MaterialData) -> Result<()> {
    let properties = &definition.properties;
    material.camera = true;
    material.unlit = true;
    material.base_path = Some("_rt_camera".into());
    material.camera_vertex_color = scalar(properties, "$vertexcolor", 0.).unwrap_or(0.) != 0.;
    material.camera_animation = source_assets::monitor_material::Animation::parse_with_properties(
        &definition.proxies,
        properties,
    );
    let Some(color) = properties.get("$color2") else {
        return Ok(());
    };
    let color = color
        .trim()
        .trim_matches(['[', ']'])
        .split_whitespace()
        .map(str::parse::<f32>)
        .collect::<std::result::Result<Vec<_>, _>>();
    match color {
        Ok(color) if color.len() == 3 && color.iter().all(|v| v.is_finite()) => {
            material.camera_color2.copy_from_slice(&color);
            Ok(())
        }
        _ => bail!("invalid monitor $color2"),
    }
}

/// The texture that lies over a monitor's picture.
pub(super) fn monitor_overlay(
    definition: &Definition,
    material: &mut MaterialData,
    textures: &mut Textures,
) -> Result<()> {
    if definition.properties.contains_key("$texture2") {
        let (path, image) = textures.single(definition, "$texture2")?;
        material.camera_overlay_path = Some(path);
        material.camera_overlay = Some(image);
    }
    Ok(())
}

/// `UnlitTwoTexture`: `$texture2` times `$basetexture`, both moving on their own.
pub(super) fn two_textures(
    definition: &Definition,
    material: &mut MaterialData,
    textures: &mut Textures,
) -> Result<()> {
    let frames = source_assets::proximity_material::Frames::parse(
        &definition.proxies,
        &definition.properties,
    )?;
    let every = frames.active() || is_modified(definition);
    let (path, base_frames) = textures.frames(definition, "$basetexture", every)?;
    let (second_path, second_frames) = textures.frames(definition, "$texture2", frames.active())?;
    let top = base_frames.first().and_then(|chain| chain.first());
    material.base = top.map(|top| Arc::new(top.clone()));
    material.base_path = Some(path);
    material.two_texture = Some(TwoTexture {
        base_frames,
        second_frames,
        second_path,
        frames,
        scroll: source_assets::monitor_material::Animation::parse(&definition.proxies),
    });
    material.unlit = true;
    Ok(())
}

/// Whether a `material_modify_control` may set what the material shows.
fn is_modified(definition: &Definition) -> bool {
    let mut proxies = definition.proxies.iter();
    proxies.any(|p| p.key.eq_ignore_ascii_case("MaterialModify"))
}

/// Every frame of a picture that the map may turn to another one.
pub(super) fn modified_frames(
    definition: &Definition,
    material: &mut MaterialData,
    textures: &mut Textures,
) -> Result<()> {
    if is_modified(definition) {
        let (_, frames) = textures.frames(definition, "$basetexture", true)?;
        material.modified_frames = Some(frames).filter(|frames| frames.len() > 1);
    }
    Ok(())
}

/// The iris of an `Eyes` material.
pub(super) fn iris(
    definition: &Definition,
    material: &mut MaterialData,
    textures: &mut Textures,
) -> Result<()> {
    if definition.shader.eq_ignore_ascii_case("eyes") || material.eye_fallback {
        let (path, image) = textures.single(definition, "$iris")?;
        material.iris_path = Some(path);
        material.iris = Some(image);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_displays_that_the_map_turns_have_all_their_pictures() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount_game(&root, "hl2").unwrap();
        let (mut cache, mut frames, mut bytes) = (BTreeMap::new(), BTreeMap::new(), 0);
        let mut errors = Vec::new();
        for (name, count) in [("eyescanner_disp", 4), ("miniteleport_disp", 2)] {
            let name = format!("models/props_lab/{name}");
            let quality = (0, true);
            let (cache, frames, bytes) = (&mut cache, &mut frames, &mut bytes);
            let material = super::super::load_material(
                &vfs,
                &name,
                cache,
                frames,
                bytes,
                &mut errors,
                quality,
            );
            let [base, second] = material.frame_textures().expect("frames");
            assert_eq!(base.unwrap().1.len(), count, "{name}");
            // Only the scanner lays a second picture over the first.
            assert_eq!(second.is_some(), count == 4, "{name}");
        }
        assert!(errors.is_empty(), "{errors:?}");
    }
}
