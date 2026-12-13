//! env_lightglow (Source SDK `game/server/lightglow.cpp`, `game/client/c_lightglow.cpp` and
//! `glow_overlay.cpp` CGlowOverlay): one `sprites/light_glow02_add_noz` halo, additive and
//! without depth test, drawn 100 units along the line from the eye to the glow with half
//! extents `HorizontalGlowSize` × `VerticalGlowSize` (so it keeps its screen size). Its colour is
//! rendercolor / 255 × the distance fade × the obstruction: the fade rises from 0 at `MinDist`
//! to 1 at `MaxDist`, and with `OuterMaxDist` beyond `MaxDist` falls back to 0 there. With
//! SF_LIGHTGLOW_DIRECTIONAL (1) it is dark seen from behind its forward. The `Color` input sets
//! rendercolor.
//!
//! Proxy visibility samples world brushes. The HDR colour scale and the client's
//! PVS activation think are not modeled.
use crate::entities::number;
use crate::env_sprite::DrawVariant;
use crate::projectile_visuals::Quad;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

pub const MATERIAL: &str = "sprites/light_glow02_add_noz";
const DIRECTIONAL: u32 = 1;
/// CGlowOverlay::CalcBasis: the quad's distance from the eye.
const OVERLAY_DISTANCE: f32 = 100.;

#[derive(Clone, Debug)]
struct Glow {
    proxy: f32,
    horizontal: f32,
    vertical: f32,
    min: f32,
    max: f32,
    outer: f32,
    one_sided: bool,
    color: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct EnvLightGlows {
    glows: BTreeMap<usize, Glow>,
}

/// The glow material, as a map sprite to load, when the map has an env_lightglow.
pub fn map_materials(world: &World) -> impl Iterator<Item = (String, DrawVariant)> {
    world
        .entities
        .iter()
        .any(|e| e.class() == "env_lightglow")
        .then(|| (MATERIAL.to_owned(), DrawVariant::Glow))
        .into_iter()
}

pub(crate) fn color(text: &str) -> Option<Vec3> {
    let values: Vec<f32> = text
        .split_whitespace()
        .take(3)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    (values.len() == 3).then(|| Vec3::from_slice(&values) / 255.)
}

/// RemapValClamped.
fn remap(value: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    if a == b {
        return if value >= b { d } else { c };
    }
    c + (d - c) * ((value - a) / (b - a)).clamp(0., 1.)
}

impl Glow {
    /// C_LightGlowOverlay::CalcSpriteColorAndSize before the obstruction.
    fn fade(&self, to_viewer: Vec3, forward: Vec3) -> f32 {
        let distance = to_viewer.length();
        if self.one_sided && to_viewer.dot(forward) < 0. {
            return 0.;
        }
        if self.outer > self.max && distance > self.max {
            remap(distance, self.max, self.outer, 1., 0.)
        } else {
            remap(distance, self.min, self.max, 0., 1.)
        }
    }
}

impl EnvLightGlows {
    pub fn spawn(&mut self, world: &World) {
        self.glows.clear();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "env_lightglow" {
                continue;
            }
            let glow = Glow {
                proxy: crate::env_sprite::proxy_size(e),
                horizontal: number(e, "HorizontalGlowSize", 0.),
                vertical: number(e, "VerticalGlowSize", 0.),
                min: number(e, "MinDist", 0.).trunc(),
                max: number(e, "MaxDist", 0.).trunc(),
                outer: number(e, "OuterMaxDist", 0.).trunc(),
                one_sided: number(e, "spawnflags", 0.) as u32 & DIRECTIONAL != 0,
                color: color(e.get("rendercolor").unwrap_or("255 255 255")).unwrap_or(Vec3::ONE),
            };
            self.glows.insert(id, glow);
        }
    }

    /// `Color` (color32 "r g b").
    pub fn input(&mut self, id: usize, input: &str, parameter: &str) -> bool {
        let Some(glow) = self.glows.get_mut(&id) else {
            return false;
        };
        if input != "color" {
            return false;
        }
        if let Some(c) = color(parameter) {
            glow.color = c;
        }
        true
    }

    /// This frame's halos: `pose(id)` gives a live glow's origin and forward, `visible` says
    /// whether the world leaves the line from the eye to a point open.
    pub fn quads(
        &self,
        eye: Vec3,
        pose: impl Fn(usize) -> Option<(Vec3, Vec3)>,
        visible: impl Fn(Vec3, f32, f32) -> f32,
        out: &mut Vec<Quad>,
    ) {
        for (&id, glow) in &self.glows {
            let Some((origin, forward)) = pose(id) else {
                continue;
            };
            let color = glow.color * glow.fade(eye - origin, forward);
            if color.length_squared() < 0.00001 {
                continue;
            }
            let color = color * visible(origin, glow.proxy, 1.);
            if color == Vec3::ZERO {
                continue;
            }
            let to_glow = (origin - eye).normalize_or_zero();
            out.push(overlay(
                eye,
                to_glow,
                (glow.horizontal, glow.vertical),
                color,
                MATERIAL,
            ));
        }
    }
}

pub(crate) fn overlay(
    eye: Vec3,
    direction: Vec3,
    (width, height): (f32, f32),
    color: Vec3,
    material: &str,
) -> Quad {
    let right = direction.cross(Vec3::Z).normalize_or(-Vec3::Y);
    let up = right.cross(direction);
    let base = eye + direction * OVERLAY_DISTANCE;
    let (r, u) = (right * width, up * height);
    let shade = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.).round();
    Quad {
        material: DrawVariant::Glow.material_key(material),
        positions: [base - r - u, base - r + u, base + r + u, base + r - u],
        color: [shade.x as u8, shade.y as u8, shade.z as u8, 255],
        uv: crate::explosion_particles::UV,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    fn world(keys: &[(&str, &str)]) -> World {
        let base = [
            ("classname", "env_lightglow"),
            ("HorizontalGlowSize", "32"),
            ("VerticalGlowSize", "16"),
            ("MinDist", "100"),
            ("MaxDist", "500"),
            ("rendercolor", "255 128 0"),
        ];
        World {
            entities: vec![Entity {
                properties: base
                    .iter()
                    .chain(keys)
                    .map(|&(k, v)| (k.into(), v.into()))
                    .collect(),
            }],
            ..Default::default()
        }
    }

    fn draw(glows: &EnvLightGlows, eye: Vec3) -> Vec<Quad> {
        let mut out = Vec::new();
        glows.quads(eye, |_| Some((Vec3::ZERO, Vec3::X)), |_, _, _| 1., &mut out);
        out
    }

    #[test]
    fn partial_proxy_scales_halo_brightness() {
        let mut glows = EnvLightGlows::default();
        glows.spawn(&world(&[("GlowProxySize", "12")]));
        let mut out = Vec::new();
        glows.quads(
            Vec3::X * 600.,
            |_| Some((Vec3::ZERO, Vec3::X)),
            |_, r, aspect| {
                assert_eq!((r, aspect), (12., 1.));
                0.5
            },
            &mut out,
        );
        assert!(out[0].color[0].abs_diff(128) <= 1);
    }

    #[test]
    fn fades_in_from_min_to_max_and_keeps_its_screen_size() {
        let mut glows = EnvLightGlows::default();
        glows.spawn(&world(&[]));
        assert!(draw(&glows, Vec3::X * 50.).is_empty(), "inside MinDist");
        let half = draw(&glows, Vec3::X * 300.);
        assert_eq!(half[0].color, [128, 64, 0, 255]);
        let near = draw(&glows, Vec3::X * 600.)[0].clone();
        assert_eq!(near.color, [255, 128, 0, 255]);
        // Half extents 32 × 16 at 100 units from the eye, toward the glow.
        let center = near.positions.iter().sum::<Vec3>() / 4.;
        assert!(center.distance(Vec3::X * 500.) < 1e-3);
        assert!((near.positions[0].distance(near.positions[1]) - 32.).abs() < 1e-3);
        assert!((near.positions[1].distance(near.positions[2]) - 64.).abs() < 1e-3);
    }

    #[test]
    fn outer_distance_fades_out_and_one_sided_glows_are_dark_behind() {
        let mut glows = EnvLightGlows::default();
        glows.spawn(&world(&[("OuterMaxDist", "1500"), ("spawnflags", "1")]));
        assert_eq!(draw(&glows, Vec3::X * 1000.)[0].color, [128, 64, 0, 255]);
        assert!(draw(&glows, Vec3::X * 1600.).is_empty());
        assert!(
            draw(&glows, Vec3::X * -600.).is_empty(),
            "behind its forward"
        );
    }

    #[test]
    fn color_input_and_blocked_lines() {
        let mut glows = EnvLightGlows::default();
        glows.spawn(&world(&[]));
        assert!(glows.input(0, "color", "0 255 0"));
        assert!(!glows.input(0, "bogus", ""));
        assert_eq!(draw(&glows, Vec3::X * 600.)[0].color, [0, 255, 0, 255]);
        let mut out = Vec::new();
        glows.quads(
            Vec3::X * 600.,
            |_| Some((Vec3::ZERO, Vec3::X)),
            |_, _, _| 0.,
            &mut out,
        );
        assert!(out.is_empty());
        assert_eq!(map_materials(&world(&[])).count(), 1);
        assert_eq!(map_materials(&World::default()).count(), 0);
    }
}
