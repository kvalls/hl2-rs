//! Monitor (`_rt_camera`) materials share metadata across map and late loads.
use super::{
    AssemblyCache, DecodedAssets, JobPlan, MaterialData, PlannedKind, PlannedMaterial, asset_path,
    scalar,
};
use crate::assets::{Definition, blend};
use source_assets::vpk::Vfs;

pub(in crate::assets) fn load_late(
    name: &str,
    def: &Definition,
    mut material: MaterialData,
    vfs: &Vfs,
    textures: blend::Textures,
    quality: (i32, bool),
    errors: &mut Vec<String>,
) -> MaterialData {
    errors.extend(configure(name, def, &mut material));
    match blend::named_texture(vfs, def, "$texture2", textures, quality) {
        Ok(Some((path, image))) => {
            material.camera_overlay_path = Some(path);
            material.camera_overlay = Some(image);
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("{name}: monitor overlay: {e:#}")),
    }
    material
}

fn configure(name: &str, def: &Definition, material: &mut MaterialData) -> Option<String> {
    material.camera = true;
    material.unlit = true;
    material.base_path = Some("_rt_camera".into());
    material.camera_vertex_color = scalar(&def.properties, "$vertexcolor", 0.).unwrap_or(0.) != 0.;
    material.camera_animation = source_assets::monitor_material::Animation::parse_with_properties(
        &def.proxies,
        &def.properties,
    );
    let mut color2_err = None;
    if let Some(color) = def.properties.get("$color2") {
        let parsed = color
            .trim()
            .trim_matches(['[', ']'])
            .split_whitespace()
            .map(str::parse::<f32>)
            .collect::<std::result::Result<Vec<_>, _>>();
        match parsed {
            Ok(c) if c.len() == 3 && c.iter().all(|v| v.is_finite()) => {
                material.camera_color2.copy_from_slice(&c);
            }
            _ => color2_err = Some(format!("{name}: invalid monitor $color2")),
        }
    }
    color2_err
}

pub(super) fn plan_camera(
    name: &str,
    def: &Definition,
    mut material: MaterialData,
    jobs: &mut JobPlan,
) -> PlannedMaterial {
    let color2_err = configure(name, def, &mut material);
    let overlay = def.properties.get("$texture2").map(|second| {
        let res = asset_path(second, ".vtf").map_err(|e| format!("{name}: monitor overlay: {e:#}"));
        if let Ok(path) = &res {
            jobs.vtf_2d.insert(path.clone());
        }
        res
    });
    PlannedMaterial {
        name: name.to_owned(),
        kind: PlannedKind::Camera {
            material,
            color2_err,
            overlay,
        },
    }
}

pub(super) fn assemble_camera(
    name: &str,
    mut material: MaterialData,
    color2_err: Option<String>,
    overlay: Option<Result<String, String>>,
    decoded: &mut DecodedAssets,
    cache: &mut AssemblyCache,
    errors: &mut Vec<String>,
) -> MaterialData {
    if let Some(err) = color2_err {
        errors.push(err);
    }
    if let Some(res) = overlay {
        match res.and_then(|path| {
            let img = cache
                .take_2d(decoded, &path, "owned monitor overlay absent")
                .map_err(|e| format!("{name}: monitor overlay: {e}"))?;
            Ok((path, img))
        }) {
            Ok((path, img)) => {
                material.camera_overlay_path = Some(path);
                material.camera_overlay = Some(img);
            }
            Err(err) => errors.push(err),
        }
    }
    material
}
