//! The extra decoded textures of a normal material: iris, `$detail` and the phong exponent
//! texture. Moved out of `loading_materials` when the phong texture grew that file (and its
//! `assemble_normal`) past the architecture limits.
use super::{AssemblyCache, DecodedAssets, MaterialData};

pub(super) fn assemble_phong_exponent(
    name: &str,
    err: Option<String>,
    exponent: Option<Result<String, String>>,
    material: &mut MaterialData,
    decoded: &mut DecodedAssets,
    cache: &mut AssemblyCache,
    errors: &mut Vec<String>,
) {
    if let Some(res) = exponent {
        match res.and_then(|path| {
            cache
                .take_2d(decoded, &path, &format!("VTF absent: {path}"))
                .map_err(|e| format!("{name}: phong exponent texture: {e}"))
        }) {
            Ok(img) => {
                if let Some(phong) = &mut material.phong {
                    phong.exponent_texture = Some(img);
                }
            }
            Err(err) => errors.push(err),
        }
    }
    if let Some(err) = err {
        errors.push(err);
    }
}

pub(super) type ExtraLayerPlans = (
    Option<Result<String, String>>,
    Option<Result<super::super::detail::DetailSpec, String>>,
);

pub(super) fn assemble_extra_layers(
    name: &str,
    material: &mut MaterialData,
    (iris, detail): ExtraLayerPlans,
    decoded: &mut DecodedAssets,
    cache: &mut AssemblyCache,
    errors: &mut Vec<String>,
) {
    if let Some(res) = iris {
        match res.and_then(|path| {
            let img = cache
                .take_2d(decoded, &path, &format!("VTF absent: {path}"))
                .map_err(|e| format!("{name}: iris: {e}"))?;
            Ok((path, img))
        }) {
            Ok((path, img)) => {
                material.iris_path = Some(path);
                material.iris = Some(img);
            }
            Err(err) => errors.push(err),
        }
    }
    if let Some(res) = detail {
        match res.and_then(|spec| {
            let img = cache
                .take_2d(decoded, &spec.path, &format!("VTF absent: {}", spec.path))
                .map_err(|e| format!("{name}: $detail: {e}"))?;
            Ok(spec.with_texture(img))
        }) {
            Ok(detail) => material.detail = Some(detail),
            Err(err) => errors.push(err),
        }
    }
}
