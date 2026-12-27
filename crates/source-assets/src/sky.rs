//! Static skybox assets (`Sky` / `Sky_HDR_DX9`); GPU drawing and leaf visibility are separate.
use crate::{bytes, keyvalues, u16le, u32le, vpk, vtf};
use anyhow::{bail, Context, Result};
use glam::Vec2;
use modkit_core::Entity;

/// Source sky material order, distinct from VTF cubemap face order.
pub const SUFFIXES: [&str; 6] = ["rt", "bk", "lf", "ft", "up", "dn"];

/// Direction and planar texture mapping used by the owned retail sky cube.
pub fn face_vector(face: usize, s: f32, t: f32) -> glam::Vec3 {
    use glam::Vec3;
    match face {
        0 => Vec3::new(1., -s, t),
        1 => Vec3::new(s, 1., t),
        2 => Vec3::new(-1., s, t),
        3 => Vec3::new(-s, -1., t),
        4 => Vec3::new(-t, -s, 1.),
        5 => Vec3::new(t, -s, -1.),
        _ => panic!("sky requires exactly six faces"),
    }
}
pub fn face_uv(s: f32, t: f32, transform: UvTransform) -> Vec2 {
    let edge = 1. / 512.;
    transform.apply(Vec2::new(
        ((s + 1.) * 0.5).clamp(edge, 1. - edge),
        1. - ((t + 1.) * 0.5).clamp(edge, 1. - edge),
    ))
}

#[derive(Debug)]
pub struct Skybox {
    pub name: String,
    /// +X, +Y, -X, -Y, +Z, -Z respectively, in Source's Z-up coordinates.
    pub faces: [SkyFace; 6],
}

#[derive(Debug)]
pub struct SkyFace {
    pub suffix: &'static str,
    pub material: String,
    pub texture: String,
    pub image: vtf::Image,
    pub transform: UvTransform,
    /// `Sky_HDR_DX9` HDR texture (`$hdrcompressedtexture` RGBS or `$hdrbasetexture`
    /// RGBA16161616F / RGBA16161616 / sRGB LDR fallback) decoded to linear RGBA16F bits.
    pub hdr: Option<HdrImage>,
}

#[derive(Debug)]
pub struct HdrImage {
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u16>,
}
impl HdrImage {
    /// `sky_hdr_compressed_rgbs`: `InputScale 8 * rgb * alpha`, read without sRGB.
    pub fn from_rgbs(image: &vtf::Image) -> Self {
        let one = half::f16::ONE.to_bits();
        let rgba = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                let scale = 8. * p[3] as f32 / 255.;
                [p[0], p[1], p[2]]
                    .map(|c| half::f16::from_f32(c as f32 / 255. * scale).to_bits())
                    .into_iter()
                    .chain([one])
            })
            .collect();
        Self {
            width: image.width,
            height: image.height,
            rgba,
        }
    }

    /// `Sky_HDR_DX9` uncompressed `$hdrbasetexture` (`RGBA16161616F`), linear half-float RGB.
    pub fn from_rgba16f(width: u16, height: u16, words: &[u16]) -> Self {
        let one = half::f16::ONE.to_bits();
        let rgba = words
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                [0, 1, 2]
                    .map(|i| {
                        let v = half::f16::from_bits(p[i]).to_f32();
                        if v.is_finite() && v > 0.0 {
                            p[i]
                        } else {
                            0
                        }
                    })
                    .into_iter()
                    .chain([one])
            })
            .collect();
        Self {
            width,
            height,
            rgba,
        }
    }

    /// `Sky_HDR_DX9` integer 16-bit `$hdrbasetexture` (`RGBA16161616`): UNORM * 16.0.
    pub fn from_rgba16_unorm(width: u16, height: u16, words: &[u16]) -> Self {
        let one = half::f16::ONE.to_bits();
        let rgba = words
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                [0, 1, 2]
                    .map(|i| half::f16::from_f32(f32::from(p[i]) / 65535.0 * 16.0).to_bits())
                    .into_iter()
                    .chain([one])
            })
            .collect();
        Self {
            width,
            height,
            rgba,
        }
    }

    /// `Sky_HDR_DX9` fallback when `$hdrbasetexture` names an 8-bit sRGB texture.
    pub fn from_srgb_ldr(image: &vtf::Image) -> Self {
        let one = half::f16::ONE.to_bits();
        let rgba = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                [0, 1, 2]
                    .map(|i| {
                        let s = f32::from(p[i]) / 255.0;
                        let linear = if s <= 0.04045 {
                            s / 12.92
                        } else {
                            ((s + 0.055) / 1.055).powf(2.4)
                        };
                        half::f16::from_f32(linear).to_bits()
                    })
                    .into_iter()
                    .chain([one])
            })
            .collect();
        Self {
            width: image.width,
            height: image.height,
            rgba,
        }
    }
}

/// Affine UV rows. Sampling must clamp after applying the material transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UvTransform {
    rows: [[f32; 3]; 2],
}
impl Default for UvTransform {
    fn default() -> Self {
        Self {
            rows: [[1., 0., 0.], [0., 1., 0.]],
        }
    }
}
impl UvTransform {
    /// Parse named center/scale/rotate/translate clauses; omitted clauses use
    /// center (.5,.5), scale (1,1), rotation 0 degrees and translation (0,0).
    /// Duplicate or unsupported clauses and nonfinite matrices are rejected.
    pub fn parse(text: &str) -> Result<Self> {
        if text.is_empty() || text.len() > 256 {
            bail!("sky UV transform must contain 1..256 bytes");
        }
        let tokens = text.split_whitespace().collect::<Vec<_>>();
        let mut seen = [false; 4];
        let mut center = Vec2::splat(0.5);
        let mut scale = Vec2::ONE;
        let mut rotate = 0.;
        let mut translate = Vec2::ZERO;
        let mut i = 0;
        while i < tokens.len() {
            let clause = tokens[i].to_ascii_lowercase();
            let (id, count) = match clause.as_str() {
                "center" => (0, 2),
                "scale" => (1, 2),
                "rotate" => (2, 1),
                "translate" => (3, 2),
                _ => bail!("unsupported sky UV transform clause: {}", tokens[i]),
            };
            if seen[id] {
                bail!("duplicate sky UV transform clause: {clause}");
            }
            seen[id] = true;
            let mut values = [0.; 2];
            for (n, value) in values.iter_mut().enumerate().take(count) {
                *value = tokens
                    .get(i + n + 1)
                    .with_context(|| format!("missing {clause} value"))?
                    .parse::<f32>()
                    .with_context(|| format!("invalid {clause} value"))?;
                if !value.is_finite() {
                    bail!("nonfinite sky UV transform value");
                }
            }
            match id {
                0 => center = Vec2::from_array(values),
                1 => scale = Vec2::from_array(values),
                2 => rotate = values[0],
                3 => translate = Vec2::from_array(values),
                _ => unreachable!(),
            }
            i += count + 1;
        }
        if !seen.iter().any(|v| *v) {
            bail!("empty sky UV transform");
        }
        // Published TextureTransform proxy: T(translation) T(center) Rz S T(-center).
        // https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/matrixproxy.cpp
        let (sin, cos) = rotate.to_radians().sin_cos();
        let x = [cos * scale.x, -sin * scale.y];
        let y = [sin * scale.x, cos * scale.y];
        let rows = [
            [
                x[0],
                x[1],
                center.x + translate.x - x[0] * center.x - x[1] * center.y,
            ],
            [
                y[0],
                y[1],
                center.y + translate.y - y[0] * center.x - y[1] * center.y,
            ],
        ];
        if rows.iter().flatten().any(|v| !v.is_finite()) {
            bail!("nonfinite sky UV transform matrix");
        }
        Ok(Self { rows })
    }

    pub fn rows(&self) -> [[f32; 3]; 2] {
        self.rows
    }

    pub fn apply(&self, uv: Vec2) -> Vec2 {
        Vec2::new(
            self.rows[0][0] * uv.x + self.rows[0][1] * uv.y + self.rows[0][2],
            self.rows[1][0] * uv.x + self.rows[1][1] * uv.y + self.rows[1][2],
        )
    }
}

/// Read six static sky faces from the map's worldspawn (including HDR textures when
/// available). No worldspawn/skyname means no sky. An explicit incomplete sky returns
/// an error. `max_dimension` is limited to 1..2048.
pub fn load(vfs: &vpk::Vfs, entities: &[Entity], max_dimension: usize) -> Result<Option<Skybox>> {
    load_with_hdr(vfs, entities, max_dimension, true)
}

/// Read six static sky faces from the map's worldspawn, skipping HDR VTF reads and
/// decodes when `hdr` is false.
pub fn load_with_hdr(
    vfs: &vpk::Vfs,
    entities: &[Entity],
    max_dimension: usize,
    hdr: bool,
) -> Result<Option<Skybox>> {
    load_using(entities, max_dimension, hdr, &|name| vfs.read(name))
}

#[derive(Default)]
struct SkyMaterial {
    texture: Option<String>,
    transform: Option<String>,
    hdr_compressed: Option<String>,
    hdr_base: Option<String>,
}

fn asset_name(name: &str) -> Result<String> {
    if name.is_empty()
        || name.len() > 256
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '\\'))
    {
        bail!("invalid sky asset name");
    }
    vpk::normalize(name)
}

fn apply_patch_field(
    block: &keyvalues::Entry,
    operation: &str,
    key: &str,
    slot: &mut Option<String>,
) -> Result<()> {
    if let Some(value) = property(block, key)? {
        if (operation == "replace") == slot.is_some() {
            *slot = Some(value);
        }
    }
    Ok(())
}

fn material_properties(
    read: &impl Fn(&str) -> Result<Option<Vec<u8>>>,
    material: &str,
    depth: usize,
) -> Result<SkyMaterial> {
    if depth > 8 {
        bail!("sky VMT include cycle/depth limit");
    }
    let name = asset_name(material)?;
    let name = name
        .trim_start_matches("materials/")
        .trim_end_matches(".vmt");
    let data = read(&format!("materials/{name}.vmt"))?.context("sky VMT not found")?;
    if data.len() > 1024 * 1024 {
        bail!("sky VMT exceeds 1 MiB limit");
    }
    let entries = keyvalues::parse(&keyvalues::decode_text(&data)?)?;
    if entries.len() != 1 || !matches!(entries[0].value, keyvalues::Value::Block(_)) {
        bail!("sky VMT must contain one material block");
    }
    let root = &entries[0];
    let mut mat = SkyMaterial {
        texture: property(root, "$basetexture")?,
        transform: property(root, "$basetexturetransform")?,
        hdr_compressed: property(root, "$hdrcompressedtexture")?,
        hdr_base: property(root, "$hdrbasetexture")?,
    };
    if root.key.eq_ignore_ascii_case("patch") {
        let include = root
            .get("include")
            .and_then(|e| e.text())
            .context("sky patch missing include")?;
        let base = material_properties(read, include, depth + 1)?;
        mat.texture = mat.texture.or(base.texture);
        mat.transform = mat.transform.or(base.transform);
        mat.hdr_compressed = mat.hdr_compressed.or(base.hdr_compressed);
        mat.hdr_base = mat.hdr_base.or(base.hdr_base);
        for operation in ["insert", "replace"] {
            if let Some(block) = root.get(operation) {
                apply_patch_field(block, operation, "$basetexture", &mut mat.texture)?;
                apply_patch_field(
                    block,
                    operation,
                    "$basetexturetransform",
                    &mut mat.transform,
                )?;
                apply_patch_field(
                    block,
                    operation,
                    "$hdrcompressedtexture",
                    &mut mat.hdr_compressed,
                )?;
                apply_patch_field(block, operation, "$hdrbasetexture", &mut mat.hdr_base)?;
            }
        }
    }
    Ok(mat)
}

fn read_static_2d_vtf(
    read: &impl Fn(&str) -> Result<Option<Vec<u8>>>,
    texture: &str,
) -> Option<Vec<u8>> {
    let name = asset_name(texture).ok()?;
    let name = name
        .trim_start_matches("materials/")
        .trim_end_matches(".vtf");
    let data = read(&format!("materials/{name}.vtf")).ok()??;
    if data.len() > 64 * 1024 * 1024 {
        return None;
    }
    if u32le(&data, 20).ok()? & 0x4000 != 0 || u16le(&data, 24).ok()? != 1 {
        return None;
    }
    Some(data)
}

fn load_hdr_face(
    read: &impl Fn(&str) -> Result<Option<Vec<u8>>>,
    max_dimension: usize,
    hdr_compressed: Option<&str>,
    hdr_base: Option<&str>,
) -> Option<HdrImage> {
    if let Some(data) = hdr_compressed.and_then(|name| read_static_2d_vtf(read, name)) {
        if let Ok(image) = vtf::decode(&data, max_dimension) {
            return Some(HdrImage::from_rgbs(&image));
        }
    }
    let data = hdr_base.and_then(|name| read_static_2d_vtf(read, name))?;
    match vtf::decode_rgba16(&data, max_dimension) {
        Ok(Some(img)) if img.format == 24 => {
            Some(HdrImage::from_rgba16f(img.width, img.height, &img.words))
        }
        Ok(Some(img)) if img.format == 25 => Some(HdrImage::from_rgba16_unorm(
            img.width, img.height, &img.words,
        )),
        Ok(Some(_)) | Err(_) => None,
        Ok(None) => vtf::decode(&data, max_dimension)
            .ok()
            .map(|img| HdrImage::from_srgb_ldr(&img)),
    }
}

fn property(block: &keyvalues::Entry, key: &str) -> Result<Option<String>> {
    block
        .get(key)
        .map(|entry| {
            entry
                .text()
                .with_context(|| format!("sky VMT {key} must be text"))
                .map(str::to_owned)
        })
        .transpose()
}

fn load_using(
    entities: &[Entity],
    max_dimension: usize,
    hdr: bool,
    read: &impl Fn(&str) -> Result<Option<Vec<u8>>>,
) -> Result<Option<Skybox>> {
    if !(1..=2048).contains(&max_dimension) {
        bail!("sky texture dimension limit must be 1..2048");
    }
    let mut worlds = entities.iter();
    let world = worlds.find(|e| e.class().eq_ignore_ascii_case("worldspawn"));
    // One material for all six sides, for a map extension; no retail map has it.
    let single = world.and_then(|e| e.get("skymaterial"));
    let Some(name) = single.or_else(|| world?.get("skyname")) else {
        return Ok(None);
    };
    let name = asset_name(name)?;
    let mut faces = Vec::with_capacity(6);
    for suffix in SUFFIXES {
        let material = match single {
            Some(_) => name.clone(),
            None => format!("skybox/{name}{suffix}"),
        };
        let props = material_properties(read, &material, 0)
            .with_context(|| format!("sky {name} face {suffix}"))?;
        let texture = props
            .texture
            .with_context(|| format!("sky {name} face {suffix} has no LDR $basetexture"))?;
        let texture = asset_name(&texture)?;
        let texture = texture
            .trim_start_matches("materials/")
            .trim_end_matches(".vtf")
            .to_owned();
        let data = read(&format!("materials/{texture}.vtf"))?
            .with_context(|| format!("sky {name} face {suffix} VTF not found"))?;
        if data.len() > 64 * 1024 * 1024 {
            bail!("sky {name} face {suffix} VTF exceeds 64 MiB limit");
        }
        if u32le(&data, 20)? & 0x4000 != 0 || u16le(&data, 24)? != 1 {
            bail!("sky {name} face {suffix} requires a static 2D VTF");
        }
        // Check the available mip before decode can allocate a full-resolution
        // image: a small requested limit does not guarantee a suitable mip exists.
        let width = u16le(&data, 16)? as usize;
        let height = u16le(&data, 18)? as usize;
        let mip_count = bytes(&data, 56, 1)?[0] as usize;
        if !(1..=15).contains(&mip_count) {
            bail!("invalid sky VTF mip count");
        }
        let smallest = (width >> (mip_count - 1)).max(height >> (mip_count - 1));
        if smallest > max_dimension {
            bail!("sky {name} face {suffix} has no mip within dimension limit");
        }
        let image = vtf::decode_chain_picmip(&data, max_dimension, 0)
            .with_context(|| format!("decode sky {name} face {suffix}"))?;
        let transform = props
            .transform
            .as_deref()
            .map(UvTransform::parse)
            .transpose()
            .with_context(|| format!("sky {name} face {suffix} UV transform"))?
            .unwrap_or_default();
        // The HDR face is optional: when HDR is enabled, decode $hdrcompressedtexture or
        // fall back to $hdrbasetexture; missing or undecodable HDR keeps the LDR face.
        let hdr_face = if hdr {
            load_hdr_face(
                read,
                max_dimension,
                props.hdr_compressed.as_deref(),
                props.hdr_base.as_deref(),
            )
        } else {
            None
        };
        faces.push(SkyFace {
            suffix,
            material,
            texture,
            image,
            transform,
            hdr: hdr_face,
        });
    }
    let faces = faces
        .try_into()
        .map_err(|_| anyhow::anyhow!("invalid sky face count"))?;
    Ok(Some(Skybox { name, faces }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn world(name: &str) -> Vec<Entity> {
        vec![Entity {
            properties: vec![
                ("classname".into(), "worldspawn".into()),
                ("skyname".into(), name.into()),
            ],
        }]
    }
    fn fixture() -> BTreeMap<String, Vec<u8>> {
        let mut data = BTreeMap::new();
        for (i, suffix) in SUFFIXES.into_iter().enumerate() {
            let transform = if i == 4 {
                "// $basetexturetransform \"scale 9 9\""
            } else {
                "$basetexturetransform \"center 0 0 scale 1 2 rotate 0 translate 0 0\""
            };
            data.insert(format!("materials/skybox/demo_hdr{suffix}.vmt"), format!("Sky {{ $hdrcompressedtexture bogus $basetexture \"textures/face{i}\" {transform}\n }}").into_bytes());
            let mut image = vec![0; 67];
            image[..4].copy_from_slice(b"VTF\0");
            image[4..8].copy_from_slice(&7u32.to_le_bytes());
            image[8..12].copy_from_slice(&1u32.to_le_bytes());
            image[12..16].copy_from_slice(&64u32.to_le_bytes());
            image[16..18].copy_from_slice(&1u16.to_le_bytes());
            image[18..20].copy_from_slice(&1u16.to_le_bytes());
            image[24..26].copy_from_slice(&1u16.to_le_bytes());
            image[52..56].copy_from_slice(&3u32.to_le_bytes());
            image[56] = 1;
            image[64..67].copy_from_slice(&[3, 2, i as u8]);
            data.insert(format!("materials/textures/face{i}.vtf"), image);
        }
        data
    }
    #[test]
    fn a_sky_material_makes_all_six_sides() {
        let mut data = fixture();
        let one = data["materials/skybox/demo_hdrrt.vmt"].clone();
        data.insert("materials/clouds/one.vmt".into(), one);
        let mut entities = world("demo_hdr");
        let sky = |entities: &[Entity]| {
            let read = |path: &str| Ok(data.get(path).cloned());
            load_using(entities, 64, false, &read).unwrap().unwrap()
        };
        assert_eq!(sky(&entities).faces[5].texture, "textures/face5");
        let own = ("skymaterial".to_owned(), "clouds/one".to_owned());
        entities[0].properties.push(own);
        let one = sky(&entities);
        assert!(one.faces.iter().all(|f| f.texture == "textures/face0"));
        assert_eq!(one.faces.each_ref().map(|f| f.suffix), SUFFIXES);
    }
    fn close(a: Vec2, b: Vec2) {
        assert!((a - b).length() < 0.00001, "{a:?} != {b:?}");
    }
    #[test]
    fn transform_applies_scale_rotation_center_then_translation() {
        let t = UvTransform::parse("translate 3 4 rotate 90 scale 2 3 center .5 .5").unwrap();
        close(t.apply(Vec2::new(1., 0.5)), Vec2::new(3.5, 5.5));
        close(t.apply(Vec2::new(0.5, 1.)), Vec2::new(2., 4.5));
        close(t.apply(Vec2::splat(0.5)), Vec2::new(3.5, 4.5));
        close(
            UvTransform::default().apply(Vec2::new(-1., 2.)),
            Vec2::new(-1., 2.),
        );
        close(
            UvTransform::parse("SCALE 1 2").unwrap().apply(Vec2::ZERO),
            Vec2::new(0., -0.5),
        );
    }
    #[test]
    fn transform_rejects_bad_tokens_nonfinite_and_overflow() {
        for text in [
            "",
            "   ",
            "scale 1",
            "rotate NaN",
            "center inf 0",
            "rotate 0 rotate 1",
            "scale 1 2 3",
            "translate 0 0 extra",
            "scale 1e38 1e38 center 1e38 1e38",
        ] {
            assert!(UvTransform::parse(text).is_err(), "accepted {text}");
        }
        assert!(UvTransform::parse(&" ".repeat(257)).is_err());
    }
    #[test]
    fn six_faces_use_actual_ldr_references_and_ignore_commented_transform() {
        let files = fixture();
        let sky = load_using(&world("demo_hdr"), 512, true, &|name| {
            Ok(files.get(name).cloned())
        })
        .unwrap()
        .unwrap();
        assert_eq!(sky.name, "demo_hdr");
        for (i, face) in sky.faces.iter().enumerate() {
            assert_eq!(face.suffix, SUFFIXES[i]);
            assert_eq!(face.texture, format!("textures/face{i}"));
            assert_eq!(face.image.rgba, [i as u8, 2, 3, 255]);
            close(
                face.transform.apply(Vec2::splat(0.5)),
                Vec2::new(0.5, if i == 4 { 0.5 } else { 1. }),
            );
        }
    }
    #[test]
    fn absent_sky_is_optional_but_explicit_missing_face_is_error() {
        assert!(load_using(&[], 512, true, &|_| panic!("must not read"))
            .unwrap()
            .is_none());
        let mut files = fixture();
        files.remove("materials/skybox/demo_hdrdn.vmt");
        let error = load_using(&world("demo_hdr"), 512, true, &|name| {
            Ok(files.get(name).cloned())
        })
        .unwrap_err();
        assert!(format!("{error:#}").contains("face dn"));
        let mut files = fixture();
        files.remove("materials/textures/face5.vtf");
        assert!(load_using(&world("demo_hdr"), 512, true, &|name| Ok(files
            .get(name)
            .cloned()))
        .is_err());
    }
    #[test]
    fn unsafe_names_and_missing_dimension_mip_are_rejected() {
        for name in [
            "",
            "../escape",
            "C:\\escape",
            "/absolute",
            "bad name",
            "a/./b",
        ] {
            assert!(load_using(&world(name), 512, true, &|_| panic!("unsafe read")).is_err());
        }
        let mut files = fixture();
        files.get_mut("materials/textures/face0.vtf").unwrap()[16..18]
            .copy_from_slice(&4096u16.to_le_bytes());
        assert!(load_using(&world("demo_hdr"), 512, true, &|name| Ok(files
            .get(name)
            .cloned()))
        .is_err());
        assert!(load_using(&[], 0, true, &|_| Ok(None)).is_err());
        assert!(load_using(&[], 2049, true, &|_| Ok(None)).is_err());
    }
    #[test]
    fn patch_include_replacement_and_cycle_limit() {
        let mut files = fixture();
        files.insert("materials/skybox/demo_hdrrt.vmt".into(), b"Patch { include materials/base.vmt replace { $basetexture textures/face0 $basetexturetransform \"scale 2 2\" } }".to_vec());
        files.insert(
            "materials/base.vmt".into(),
            b"Sky { $basetexture textures/unavailable $basetexturetransform \"scale 1 1\" }"
                .to_vec(),
        );
        let sky = load_using(&world("demo_hdr"), 512, true, &|name| {
            Ok(files.get(name).cloned())
        })
        .unwrap()
        .unwrap();
        close(sky.faces[0].transform.apply(Vec2::ZERO), Vec2::splat(-0.5));
        files.insert(
            "materials/base.vmt".into(),
            b"Patch { include materials/base.vmt }".to_vec(),
        );
        assert!(load_using(&world("demo_hdr"), 512, true, &|name| Ok(files
            .get(name)
            .cloned()))
        .is_err());
    }
    #[test]
    fn patch_insert_supplies_missing_property_without_overwriting_base() {
        let mut files = fixture();
        files.insert("materials/skybox/demo_hdrrt.vmt".into(), b"Patch { include base.vmt insert { $basetexture textures/face0 $basetexturetransform \"scale 2 2\" } }".to_vec());
        files.insert("materials/base.vmt".into(), b"Sky {}".to_vec());
        let sky = load_using(&world("demo_hdr"), 512, true, &|name| {
            Ok(files.get(name).cloned())
        })
        .unwrap()
        .unwrap();
        close(sky.faces[0].transform.apply(Vec2::ZERO), Vec2::splat(-0.5));
        files.insert(
            "materials/base.vmt".into(),
            b"Sky { $basetexture textures/face1 }".to_vec(),
        );
        let sky = load_using(&world("demo_hdr"), 512, true, &|name| {
            Ok(files.get(name).cloned())
        })
        .unwrap()
        .unwrap();
        assert_eq!(sky.faces[0].texture, "textures/face1");
    }
    #[test]
    fn malformed_material_properties_and_nonstatic_textures_are_rejected() {
        for material in [
            "Sky { $hdrcompressedtexture textures/face0 }",
            "Sky { $basetexture ../../outside }",
            "Sky { $basetexture textures/face0 $basetexturetransform { invalid 1 } }",
            "Sky { $basetexture textures/face0 $basetexturetransform \"rotate inf\" }",
        ] {
            let mut files = fixture();
            files.insert(
                "materials/skybox/demo_hdrrt.vmt".into(),
                material.as_bytes().to_vec(),
            );
            assert!(load_using(&world("demo_hdr"), 512, true, &|name| Ok(files
                .get(name)
                .cloned()))
            .is_err());
        }
        for (offset, bytes) in [(20, 0x4000u32.to_le_bytes()), (24, 2u32.to_le_bytes())] {
            let mut files = fixture();
            files.get_mut("materials/textures/face0.vtf").unwrap()[offset..offset + 4]
                .copy_from_slice(&bytes);
            assert!(load_using(&world("demo_hdr"), 512, true, &|name| Ok(files
                .get(name)
                .cloned()))
            .is_err());
        }
    }

    fn vtf_1x1(format: u32, payload: &[u8]) -> Vec<u8> {
        let mut image = vec![0; 64 + payload.len()];
        image[..4].copy_from_slice(b"VTF\0");
        image[4..8].copy_from_slice(&7u32.to_le_bytes());
        image[8..12].copy_from_slice(&1u32.to_le_bytes());
        image[12..16].copy_from_slice(&64u32.to_le_bytes());
        image[16..18].copy_from_slice(&1u16.to_le_bytes());
        image[18..20].copy_from_slice(&1u16.to_le_bytes());
        image[24..26].copy_from_slice(&1u16.to_le_bytes());
        image[52..56].copy_from_slice(&format.to_le_bytes());
        image[56] = 1;
        image[64..].copy_from_slice(payload);
        image
    }

    #[test]
    fn hdr_base_texture_supports_f16_unorm16_srgb_patch_and_skip_when_hdr_off() {
        let mut files = fixture();
        // face 0 (rt): RGBA16161616F (format 24) with a negative/NaN word clamped to 0
        let f16_payload: Vec<u16> = vec![
            half::f16::from_f32(2.5).to_bits(),
            half::f16::from_f32(-0.5).to_bits(),
            0x7e00,
            0x0000,
        ];
        files.insert(
            "materials/textures/hdr_f16.vtf".into(),
            vtf_1x1(
                24,
                &f16_payload
                    .iter()
                    .flat_map(|w| w.to_le_bytes())
                    .collect::<Vec<_>>(),
            ),
        );
        files.insert(
            "materials/skybox/demo_hdrrt.vmt".into(),
            b"Sky { $hdrbasetexture textures/hdr_f16 $basetexture textures/face0 }".to_vec(),
        );
        // face 1 (bk): RGBA16161616 (format 25), integer 16-bit * 16.0
        let u16_payload: Vec<u16> = vec![65535, 32768, 0, 123];
        files.insert(
            "materials/textures/hdr_u16.vtf".into(),
            vtf_1x1(
                25,
                &u16_payload
                    .iter()
                    .flat_map(|w| w.to_le_bytes())
                    .collect::<Vec<_>>(),
            ),
        );
        files.insert(
            "materials/skybox/demo_hdrbk.vmt".into(),
            b"Sky { $hdrbasetexture textures/hdr_u16 $basetexture textures/face1 }".to_vec(),
        );
        // face 2 (lf): 8-bit sRGB RGBA8 fallback
        files.insert(
            "materials/textures/hdr_srgb.vtf".into(),
            vtf_1x1(0, &[255, 128, 0, 10]),
        );
        files.insert(
            "materials/skybox/demo_hdrlf.vmt".into(),
            b"Sky { $hdrbasetexture textures/hdr_srgb $basetexture textures/face2 }".to_vec(),
        );
        // face 3 (ft): valid $hdrcompressedtexture wins over $hdrbasetexture
        files.insert(
            "materials/textures/hdr_rgbs.vtf".into(),
            vtf_1x1(0, &[255, 0, 0, 255]),
        );
        files.insert(
            "materials/skybox/demo_hdrft.vmt".into(),
            b"Sky { $hdrcompressedtexture textures/hdr_rgbs $hdrbasetexture textures/hdr_f16 $basetexture textures/face3 }".to_vec(),
        );
        // face 4 (up): Patch inherits $hdrbasetexture and replaces $hdrcompressedtexture with bogus
        files.insert(
            "materials/hdr_patch_base.vmt".into(),
            b"Sky { $basetexture textures/face4 $hdrbasetexture textures/hdr_f16 }".to_vec(),
        );
        files.insert(
            "materials/skybox/demo_hdrup.vmt".into(),
            b"Patch { include materials/hdr_patch_base.vmt insert { $hdrcompressedtexture bogus } }"
                .to_vec(),
        );

        let sky = load_using(&world("demo_hdr"), 512, true, &|name| {
            Ok(files.get(name).cloned())
        })
        .unwrap()
        .unwrap();

        let rt = sky.faces[0].hdr.as_ref().unwrap();
        assert!((half::f16::from_bits(rt.rgba[0]).to_f32() - 2.5).abs() < 0.01);
        assert_eq!(rt.rgba[1], 0);
        assert_eq!(rt.rgba[2], 0);
        assert_eq!(rt.rgba[3], half::f16::ONE.to_bits());

        let bk = sky.faces[1].hdr.as_ref().unwrap();
        assert!((half::f16::from_bits(bk.rgba[0]).to_f32() - 16.0).abs() < 0.05);
        assert!((half::f16::from_bits(bk.rgba[1]).to_f32() - 8.0).abs() < 0.05);
        assert_eq!(bk.rgba[2], 0);

        let lf = sky.faces[2].hdr.as_ref().unwrap();
        assert!((half::f16::from_bits(lf.rgba[0]).to_f32() - 1.0).abs() < 0.01);
        assert!((half::f16::from_bits(lf.rgba[1]).to_f32() - 0.215).abs() < 0.02);
        assert_eq!(lf.rgba[2], 0);

        let ft = sky.faces[3].hdr.as_ref().unwrap();
        assert!((half::f16::from_bits(ft.rgba[0]).to_f32() - 8.0).abs() < 0.05);

        let up = sky.faces[4].hdr.as_ref().unwrap();
        assert!((half::f16::from_bits(up.rgba[0]).to_f32() - 2.5).abs() < 0.01);

        // With HDR disabled, HDR textures are never read or decoded.
        let ldr_only = load_using(&world("demo_hdr"), 512, false, &|name| {
            assert!(
                !name.ends_with(".vtf") || !name.contains("hdr_"),
                "HDR texture {name} must not be read when hdr=false"
            );
            Ok(files.get(name).cloned())
        })
        .unwrap()
        .unwrap();
        assert!(ldr_only.faces.iter().all(|f| f.hdr.is_none()));
    }

    #[test]
    #[ignore = "requires the user's installed HL2 content"]
    fn owned_hdr_base_skyboxes_decode_linear_rgb() {
        let install = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount(&install).unwrap();
        let entities = vec![Entity {
            properties: vec![
                ("classname".into(), "worldspawn".into()),
                ("skyname".into(), "sky_day01_09_hdr".into()),
            ],
        }];
        let sky = load(&vfs, &entities, 512).unwrap().unwrap();
        for face in &sky.faces {
            let hdr = face
                .hdr
                .as_ref()
                .unwrap_or_else(|| panic!("missing HDR for {}", face.material));
            assert_eq!(
                hdr.rgba.len(),
                usize::from(hdr.width) * usize::from(hdr.height) * 4
            );
            let max_rgb = hdr
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| p[..3].iter().copied())
                .map(|bits| half::f16::from_bits(bits).to_f32())
                .fold(0f32, f32::max);
            assert!(
                max_rgb.is_finite() && max_rgb > 0.0,
                "{}: max_rgb={max_rgb}",
                face.material
            );
        }
    }
}

/// The 2D sky faces are a cube 16,000 units out around the miniature-sky camera and draw in the
/// same depth-tested pass as the miniature sky: every miniature-sky vertex must stay inside that
/// cube from any camera position the playable area maps to, or the faces would cover it.
#[cfg(test)]
mod owned_sky_depth {
    const FACE_DISTANCE: f32 = 16_000.;

    #[test]
    #[ignore = "requires the user's installed HL2 content"]
    fn miniature_sky_geometry_stays_inside_the_2d_sky_faces() {
        let vfs = crate::vpk::Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        let mut checked = 0;
        for map in [
            "d1_trainstation_01",
            "d1_trainstation_02",
            "d1_trainstation_03",
            "d1_trainstation_05",
            "d1_canals_01",
            "d1_canals_05",
            "d1_canals_08",
            "d1_canals_11",
            "d1_canals_13",
            "d1_town_01",
            "d2_coast_01",
            "d2_coast_03",
            "d2_coast_07",
            "d2_coast_10",
            "d2_prison_01",
            "d3_c17_01",
            "d3_c17_07",
            "d3_c17_13",
            "d3_citadel_01",
        ] {
            let Ok(Some(bytes)) = vfs.read(&format!("maps/{map}.bsp")) else {
                continue;
            };
            let world = crate::bsp::Bsp::parse(&bytes).unwrap().world(map).unwrap();
            let Some(sky) = world.background_camera.as_ref() else {
                continue;
            };
            // Camera positions: origin + eye / scale for every eye in the playable area.
            let playable = world.surfaces.iter().filter(|s| !s.background);
            let (lo, hi) = playable.flat_map(|s| &s.vertices).fold(
                (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
                |(lo, hi), v| (lo.min(v.position), hi.max(v.position)),
            );
            let (near, far) = (sky.origin + lo / sky.scale, sky.origin + hi / sky.scale);
            let reach = |p: glam::Vec3| (p - near).abs().max((p - far).abs()).max_element();
            let mut farthest = 0f32;
            for surface in world.surfaces.iter().filter(|s| s.background) {
                assert!(
                    !surface.material.eq_ignore_ascii_case("tools/toolsskybox"),
                    "{map}: a drawn toolsskybox surface would hide the 2D sky"
                );
                for v in &surface.vertices {
                    farthest = farthest.max(reach(v.position));
                }
            }
            for instance in world.model_instances.iter().filter(|i| {
                i.entity
                    .is_some_and(|id| world.background_entities.contains(&id))
            }) {
                let radius = world
                    .model_assets
                    .get(&instance.asset_key())
                    .map_or(0., |s| {
                        s.iter()
                            .flat_map(|s| &s.vertices)
                            .map(|v| v.position.length())
                            .fold(0f32, f32::max)
                    });
                farthest = farthest.max(reach(instance.origin) + radius * instance.scale);
            }
            eprintln!("{map}: miniature sky reaches {farthest:.0} of {FACE_DISTANCE} units");
            assert!(
                farthest < FACE_DISTANCE,
                "{map}: miniature sky reaches {farthest} units"
            );
            checked += 1;
        }
        assert!(checked >= 5, "only {checked} maps with a 3D skybox checked");
    }
}
