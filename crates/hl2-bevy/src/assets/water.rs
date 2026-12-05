//! Water VMT parameters and world geometry, prepared on the map worker.
use super::{Definition, MaterialData, scalar, vector3};
use bevy::{math::Vec2, mesh::Mesh};
use modkit_core::World;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Water {
    pub fog: [f32; 3],
    pub refract_tint: [f32; 3],
    pub reflect_tint: [f32; 3],
    pub scroll: Vec2,
    pub layers: [Vec2; 2],
    pub distortion: f32,
    pub reflect: f32,
    pub density: f32,
    pub cheap: [f32; 2],
    pub refract: bool,
    pub lod_proxy: bool,
}

/// The `TextureScroll` proxy driving `$bumptransform`: texture units a second along its angle
/// (zero without one). Water and Refract scroll their normal maps by it.
pub(super) fn bump_scroll(def: &Definition) -> Vec2 {
    def.proxies
        .iter()
        .find(|proxy| {
            proxy.key.eq_ignore_ascii_case("TextureScroll")
                && proxy
                    .get("texturescrollvar")
                    .and_then(|e| e.text())
                    .is_some_and(|s| s.eq_ignore_ascii_case("$bumptransform"))
        })
        .map_or(Vec2::ZERO, |proxy| {
            let value = |key| {
                proxy
                    .get(key)
                    .and_then(|e| e.text())
                    .and_then(|s| s.parse::<f32>().ok())
                    .filter(|v| v.is_finite())
                    .unwrap_or_default()
            };
            let angle = value("texturescrollangle").to_radians();
            value("texturescrollrate") * Vec2::from_angle(angle)
        })
}

impl Water {
    pub(super) fn parse(def: &Definition) -> Option<Self> {
        if !def.shader.eq_ignore_ascii_case("water") {
            return None;
        }
        let p = &def.properties;
        let number = |key, default| scalar(p, key, default).unwrap_or(default);
        let color = |key, fallback| p.get(key).and_then(|v| vector3(v).ok()).unwrap_or(fallback);
        let scroll = bump_scroll(def);
        let fog_end = number("$fogend", 256.).max(1.);
        Some(Self {
            fog: color("$fogcolor", [0.18, 0.23, 0.24]),
            refract_tint: color("$refracttint", [1.; 3]),
            reflect_tint: color("$reflecttint", [1.; 3]),
            scroll,
            layers: ["$scroll1", "$scroll2"].map(|key| {
                let [x, y, _] = color(key, [0.; 3]);
                Vec2::new(x, y)
            }),
            distortion: number("$refractamount", 0.05).clamp(0., 0.2),
            reflect: number("$reflectamount", 0.8).clamp(0., 1.),
            density: 64. / (fog_end - number("$fogstart", 0.)).max(16.),
            cheap: [
                number("$cheapwaterstartdistance", 1000.),
                number("$cheapwaterenddistance", 2000.),
            ],
            refract: number("$forcecheap", 0.) == 0. && p.contains_key("$refracttexture"),
            lod_proxy: def
                .proxies
                .iter()
                .any(|proxy| proxy.key.eq_ignore_ascii_case("WaterLOD")),
        })
    }
}

pub(crate) struct PreparedWater {
    pub draws: Vec<WaterDraw>,
    pub detail: hl2_ui::config::WaterDetail,
}

impl Default for PreparedWater {
    fn default() -> Self {
        Self {
            draws: Vec::new(),
            detail: hl2_ui::config::WaterDetail::Simple,
        }
    }
}

pub(crate) struct WaterDraw {
    pub has_normal: bool,
    pub name: String,
    pub centre: glam::Vec3,
    pub mesh: Mesh,
    pub spec: Water,
    pub background: bool,
}

impl PreparedWater {
    pub fn build(
        world: &World,
        materials: &BTreeMap<String, MaterialData>,
        detail: hl2_ui::config::WaterDetail,
    ) -> Self {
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
                    mesh: crate::rendering::mesh_from_surface(surface, material),
                    spec,
                    background: surface.background,
                })
            })
            .collect();
        Self { draws, detail }
    }
}
