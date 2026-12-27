//! Water VMT parameters and world geometry, prepared on the map worker.
use super::{Definition, MaterialData, scalar, vector3};
use bevy::{math::Vec2, mesh::Mesh};
use modkit_core::World;
use source_assets::vpk::Vfs;
use std::{collections::BTreeMap, sync::Arc};

/// Each animated water normal map's frames, by texture path.
pub(crate) type NormalFrames = BTreeMap<String, Frames>;
/// One normal map's frames.
pub(crate) type Frames = Arc<Vec<source_assets::vtf::Image>>;

#[derive(Clone, Copy, Debug)]
pub struct Water {
    pub overlay: Option<usize>,
    pub fog: [f32; 3],
    pub fog_range: [f32; 2],
    pub fog_enable: bool,
    pub refract_tint: [f32; 3],
    pub reflect_tint: [f32; 3],
    pub scroll: Vec2,
    pub layers: [Vec2; 2],
    pub distortion: f32,
    /// `$reflectamount`: how far the normal map shifts the planar reflection lookup.
    pub reflect: f32,
    /// The steepest wave: the most of those shifts that a place gets.
    pub swing: f32,
    pub density: f32,
    pub cheap: [f32; 2],
    pub refract: bool,
    /// `$forcecheap`: no refraction or reflection, opaque cubemap water.
    pub force_cheap: bool,
    /// `$forceexpensive`: the planar reflection at every Water detail setting.
    pub force_expensive: bool,
    /// `$reflecttexture` names a reflection target.
    pub reflect_texture: bool,
    /// `$reflectentities`: the reflection shows entities at Reflect world too.
    pub reflect_entities: bool,
    pub lod_proxy: bool,
    pub above_water: bool,
    pub has_envmap: bool,
    /// An AnimatedTexture on `$normalmap`: frames a second (0 without one).
    pub frame_rate: f32,
}

/// The `TextureScroll` proxy driving `$bumptransform`: texture units a second along its angle
/// (zero without one). Water and Refract scroll their normal maps by it.
/// The AnimatedTexture proxy on `$normalmap`: its frames a second (0 without one).
fn normal_frame_rate(def: &Definition) -> f32 {
    source_assets::animated_texture::AnimatedTexture::find(&def.proxies, "$normalmap")
        .map_or(0., |proxy| proxy.rate)
}

/// How far the normal of the steepest wave leans, by its height map's opacity.
fn swing(waves: &[source_assets::vtf::Image]) -> f32 {
    let texels = waves
        .iter()
        .flat_map(|wave| wave.rgba.as_chunks::<4>().0.iter());
    let lean = |texel: &[u8; 4]| {
        let away = texel[0].abs_diff(128).max(texel[1].abs_diff(128));
        u32::from(away) * u32::from(texel[3])
    };
    texels.map(lean).max().unwrap_or(0) as f32 / (127.5 * 255.)
}

/// Every frame of a normal map, decoded once on the map worker (none for a failed read).
fn decode_normal_frames(vfs: &Vfs, path: &str, picmip: i32) -> Option<Frames> {
    let data = vfs.read(path).ok()??;
    if data.len() > super::MAX_TEXTURE_BYTES {
        return None;
    }
    match source_assets::vtf::decode_frames_picmip(
        &data,
        super::MAX_TEXTURE_DIMENSION,
        picmip,
        super::MAX_DECODED_BYTES,
    ) {
        Ok(frames) => Some(Arc::new(frames)),
        Err(error) => {
            bevy::log::warn!("water normal frames {path}: {error:#}");
            None
        }
    }
}

pub(super) fn bump_scroll(def: &Definition) -> Vec2 {
    super::texture_scroll::texture_scroll(def, "$bumptransform").map_or(Vec2::ZERO, |s| s.velocity)
}

impl Water {
    pub(super) fn parse(def: &Definition) -> Option<Self> {
        if !def.shader.eq_ignore_ascii_case("water") {
            return None;
        }
        let p = &def.properties;
        let number = |key, default| scalar(p, key, default).unwrap_or(default);
        let color = |key, fallback| {
            p.get(key)
                .and_then(|v| vector3(v).ok())
                .unwrap_or(fallback)
                .map(crate::monitors::linear_modulation)
        };
        let scroll = bump_scroll(def);
        let fog_end = number("$fogend", 256.).max(1.);
        Some(Self {
            overlay: None,
            fog: color("$fogcolor", [0.18, 0.23, 0.24]),
            fog_range: [number("$fogstart", 0.).min(fog_end - 1.), fog_end],
            fog_enable: number("$fogenable", 1.) != 0.,
            refract_tint: color("$refracttint", [1.; 3]),
            reflect_tint: color("$reflecttint", [1.; 3]),
            scroll,
            layers: ["$scroll1", "$scroll2"].map(|key| {
                let [x, y, _] = p.get(key).and_then(|v| vector3(v).ok()).unwrap_or([0.; 3]);
                Vec2::new(x, y)
            }),
            distortion: number("$refractamount", 0.05).clamp(0., 8.),
            reflect: number("$reflectamount", 0.8).clamp(0., 8.),
            swing: 0.,
            density: 64. / (fog_end - number("$fogstart", 0.)).max(16.),
            cheap: [
                number("$cheapwaterstartdistance", 1000.),
                number("$cheapwaterenddistance", 2000.),
            ],
            refract: number("$forcecheap", 0.) == 0. && p.contains_key("$refracttexture"),
            force_cheap: number("$forcecheap", 0.) != 0.,
            force_expensive: number("$forceexpensive", 0.) != 0.,
            reflect_texture: p.contains_key("$reflecttexture"),
            reflect_entities: number("$reflectentities", 0.) != 0.,
            lod_proxy: def
                .proxies
                .iter()
                .any(|proxy| proxy.key.eq_ignore_ascii_case("WaterLOD")),
            above_water: number("$abovewater", 1.) != 0.,
            has_envmap: p.contains_key("$envmap") || p.contains_key("$reflecttexture"),
            frame_rate: normal_frame_rate(def),
        })
    }
}

#[derive(Default)]
pub(crate) struct PreparedWater {
    pub overlays: Vec<Overlay>,
    pub draws: Vec<WaterDraw>,
    pub frames: NormalFrames,
    /// Texture picmip, which shrinks the reflection target as it does `_rt_WaterReflection`.
    pub picmip: i32,
}

pub(crate) struct WaterDraw {
    pub has_normal: bool,
    pub name: String,
    pub centre: glam::Vec3,
    /// The surface's bounds (Source units).
    pub bounds: (glam::Vec3, glam::Vec3),
    pub mesh: Mesh,
    pub spec: Water,
    pub background: bool,
    /// The animated normal map's path in `PreparedWater::frames`.
    pub frames: Option<String>,
}

impl PreparedWater {
    pub fn build(
        world: &World,
        materials: &BTreeMap<String, MaterialData>,
        (vfs, picmip): (&Vfs, i32),
    ) -> Self {
        let mut decoded = BTreeMap::<String, (f32, Option<Frames>)>::new();
        let lod = world
            .entities
            .iter()
            .find(|e| e.class() == "water_lod_control");
        let distance = |key| {
            lod.and_then(|e| e.get(key))
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite())
        };
        let draws = world
            .surfaces
            .iter()
            .filter_map(|surface| {
                let material = materials.get(&surface.material)?;
                let mut spec = material.water?;
                let vertex = surface.vertices.first()?;
                if spec.lod_proxy {
                    spec.cheap[0] = distance("CheapWaterStartDistance").unwrap_or(spec.cheap[0]);
                    spec.cheap[1] = distance("CheapWaterEndDistance").unwrap_or(spec.cheap[1]);
                }
                spec.cheap[1] = spec.cheap[1].max(spec.cheap[0] + 1.);
                let normals = material.base_path.as_ref();
                let waves = normals.map(|path| {
                    decoded.entry(path.clone()).or_insert_with(|| {
                        let frames = decode_normal_frames(vfs, path, picmip);
                        let swing = frames.as_ref().map_or(0., |frames| swing(frames));
                        (swing, frames.filter(|frames| frames.len() > 1))
                    })
                });
                spec.swing = waves.as_ref().map_or(0., |(swing, _)| *swing);
                let runs =
                    spec.frame_rate > 0. && waves.is_some_and(|(_, frames)| frames.is_some());
                let frames = normals.filter(|_| runs).cloned();
                let mut lo = vertex.position;
                let mut hi = lo;
                for v in &surface.vertices {
                    lo = lo.min(v.position);
                    hi = hi.max(v.position);
                }
                Some(WaterDraw {
                    name: surface.material.clone(),
                    has_normal: material.base.is_some(),
                    centre: (lo + hi) * 0.5,
                    bounds: (lo, hi),
                    mesh: crate::rendering::mesh_from_surface(surface, material),
                    spec,
                    background: surface.background,
                    frames,
                })
            })
            .collect();
        let frames = decoded
            .into_iter()
            .filter_map(|(path, (_, frames))| Some((path, frames?)))
            .collect();
        Self {
            draws,
            overlays: Vec::new(),
            frames,
            picmip,
        }
    }
}

/// Resolve each BSP water volume on the worker, including faces omitted from the draw list: what
/// an eye in it sees by, which is the look of the surface's underside (`$bottommaterial`).
pub(crate) fn volume_fog(
    bsp: &source_assets::bsp::Bsp,
    vfs: &Vfs,
    materials: &BTreeMap<String, MaterialData>,
    hdr: bool,
    prepared: &mut PreparedWater,
) -> Vec<Option<Water>> {
    bsp.water_materials()
        .unwrap_or_default()
        .into_iter()
        .map(|name| {
            let name = name?;
            let def = super::definition(vfs, &name, 0, hdr).ok();
            let under = def
                .as_ref()
                .and_then(|def| def.properties.get("$bottommaterial"))
                .and_then(|bottom| super::definition(vfs, bottom, 0, hdr).ok())
                .and_then(|bottom| Water::parse(&bottom));
            let mut water = under
                .or_else(|| materials.get(&name)?.water)
                .or_else(|| Water::parse(def.as_ref()?))?;
            water.overlay = def.and_then(|d| prepared.overlay(vfs, d, hdr));
            Some(water)
        })
        .collect()
}

pub(crate) struct Overlay {
    name: String,
    pub normal: source_assets::vtf::Image,
    pub effect: super::refract::Refract,
    pub tint: [f32; 3],
}

impl PreparedWater {
    fn overlay(&mut self, vfs: &Vfs, surface: Definition, hdr: bool) -> Option<usize> {
        let bottom = surface
            .properties
            .get("$bottommaterial")
            .and_then(|name| super::definition(vfs, name, 0, hdr).ok());
        let name = surface
            .properties
            .get("$underwateroverlay")
            .or_else(|| bottom.as_ref()?.properties.get("$underwateroverlay"))?
            .trim()
            .to_ascii_lowercase();
        if name.is_empty() || name.starts_with('0') {
            return None;
        }
        if let Some(index) = self.overlays.iter().position(|o| o.name == name) {
            return Some(index);
        }
        let def = super::definition(vfs, &name, 0, hdr).ok()?;
        let mut material = MaterialData::default();
        let effect = super::refract::parse(&def, &mut material)?;
        let path = super::asset_path(def.properties.get("$normalmap")?, ".vtf").ok()?;
        let data = vfs.read(&path).ok()??;
        if data.len() > super::MAX_TEXTURE_BYTES {
            return None;
        }
        let normal =
            source_assets::vtf::decode_picmip(&data, super::MAX_TEXTURE_DIMENSION, self.picmip)
                .ok()?;
        let index = self.overlays.len();
        self.overlays.push(Overlay {
            name,
            normal,
            effect,
            tint: material.tint,
        });
        Some(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steepest_wave_counts_by_its_opacity() {
        let wave = |rgba: [u8; 8]| source_assets::vtf::Image {
            width: 2,
            height: 1,
            rgba: rgba.to_vec(),
            format: 0,
            translucent: false,
            mips: Vec::new(),
        };
        assert_eq!(swing(&[]), 0.);
        assert_eq!(swing(&[wave([128, 128, 255, 255, 0, 128, 255, 0])]), 0.);
        let two = [
            wave([128, 128, 255, 255, 128, 64, 255, 255]),
            wave([255, 128, 255, 51, 128, 128, 255, 255]),
        ];
        assert!((swing(&two) - 64. / 127.5).abs() < 1e-5);
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_canal_water_mirrors_and_hides_what_is_deep() {
        let game = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let name = "nature/water_canals_city";
        let definition = super::super::definition(&vfs, name, 0, true).unwrap();
        let water = Water::parse(&definition).unwrap();
        assert!(water.reflect_texture && water.force_expensive && water.above_water);
        assert!(water.fog_enable && water.frame_rate > 0., "its waves run");
        assert_eq!(water.fog_range, [0., 330.]);
        let path = &definition.properties["$normalmap"];
        let path = super::super::asset_path(path, ".vtf").unwrap();
        let waves = decode_normal_frames(&vfs, &path, 0).unwrap();
        let swing = swing(&waves);
        assert!(waves.len() > 1 && swing > 0. && swing <= 1.01, "{swing}");
    }

    #[test]
    fn normal_map_frame_rate_follows_the_animated_texture_proxy() {
        let rate = |proxies: &str| {
            normal_frame_rate(&Definition {
                shader: "Water".into(),
                properties: Default::default(),
                proxies: source_assets::keyvalues::parse(proxies)
                    .expect("proxies")
                    .into_iter()
                    .flat_map(|entry| entry.children().to_vec())
                    .collect(),
            })
        };
        let animated = r#""Proxies" { "AnimatedTexture" { "animatedtexturevar" "$normalmap"
            "animatedtextureframenumvar" "$bumpframe" "animatedtextureframerate" 30.00 } }"#;
        assert_eq!(rate(animated), 30.);
        let default = r#""Proxies" { "AnimatedTexture" { "animatedtexturevar" "$NormalMap"
            "animatedtextureframenumvar" "$bumpframe" } }"#;
        assert_eq!(rate(default), 15., "the SDK's default rate");
        let base = r#""Proxies" { "AnimatedTexture" { "animatedtexturevar" "$basetexture" } }"#;
        assert_eq!(rate(base), 0., "only the normal map animates water");
    }

    #[test]
    fn parses_abovewater_envmap_and_linearizes_fog_color() {
        let parse = |props: &[(&str, &str)]| {
            Water::parse(&Definition {
                shader: "Water".into(),
                properties: props
                    .iter()
                    .map(|(k, v)| ((*k).into(), (*v).into()))
                    .collect(),
                proxies: Vec::new(),
            })
            .unwrap()
        };
        let top = parse(&[
            ("$abovewater", "1"),
            ("$envmap", "env_cubemap"),
            ("$fogcolor", "{40 32 19}"),
        ]);
        assert!(top.above_water);
        assert!(top.fog_enable);
        assert!(top.has_envmap);
        let expected_r = crate::monitors::linear_modulation(40. / 255.);
        assert!((top.fog[0] - expected_r).abs() < 1e-6);
        assert!(top.fog[0] < 40. / 255.);

        let bottom = parse(&[("$abovewater", "0"), ("$fogcolor", "{40 34 27}")]);
        assert!(!bottom.above_water);
        assert!(!bottom.has_envmap);

        let fog_off = parse(&[("$fogenable", "0")]);
        assert!(!fog_off.fog_enable);
    }
}
