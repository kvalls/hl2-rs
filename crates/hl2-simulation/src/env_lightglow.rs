//! env_lightglow (Source SDK `game/server/lightglow.cpp`, `game/client/c_lightglow.cpp` and
//! `glow_overlay.cpp` CGlowOverlay): one `sprites/light_glow02_add_noz` halo, additive and
//! without depth test, drawn 100 units along the line from the eye to the glow with half
//! extents `HorizontalGlowSize` × `VerticalGlowSize` (so it keeps its screen size). Its colour is
//! rendercolor / 255 × the distance fade × the obstruction: the fade rises from 0 at `MinDist`
//! to 1 at `MaxDist`, and with `OuterMaxDist` beyond `MaxDist` falls back to 0 there. With
//! SF_LIGHTGLOW_DIRECTIONAL (1) it is dark seen from behind its forward. The `Color` input sets
//! rendercolor.
//!
//! How much of its proxy is in the open comes from the caller ([`Sight`]).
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
    material: String,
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
pub fn map_materials(world: &World) -> impl Iterator<Item = (String, DrawVariant)> + '_ {
    world
        .entities
        .iter()
        .filter(|e| e.class() == "env_lightglow")
        .map(|e| (MATERIAL.to_owned(), variant(e)))
}

pub(crate) fn variant(e: &modkit_core::Entity) -> DrawVariant {
    DrawVariant::HdrGlow(number(e, "HDRColorScale", 1.).max(0.).to_bits())
}

/// How this frame sees a map's glows: how bright each was, the seconds since the last frame,
/// whether to look again, and the share of a proxy (its middle, radius and width over height)
/// that nothing covers.
pub struct Sight<'a, F> {
    pub seen: &'a mut Visibility,
    pub elapsed: f32,
    pub refresh: bool,
    pub open: F,
}
impl<T: Into<Coverage>, F: Fn(Vec3, f32, f32) -> T> Sight<'_, F> {
    /// How brightly glow `i` shines, 0 to 1: what covers or uncovers it does so gradually.
    pub(crate) fn of(&mut self, i: usize, center: Vec3, proxy: f32, aspect: f32) -> f32 {
        let open = || (self.open)(center, proxy, aspect);
        self.seen.update(i, self.elapsed, self.refresh, open)
    }
}

/// The visibility test fades between occlusion results. Clipping follows the camera immediately.
#[derive(Clone, Copy, Default)]
pub struct Coverage {
    pub open: f32,
    pub on_screen: f32,
}

impl From<f32> for Coverage {
    fn from(open: f32) -> Self {
        Self {
            open,
            on_screen: 1.,
        }
    }
}

/// Per-map overlay history indexed by the entity iteration order.
#[derive(Default)]
pub struct Visibility {
    pub fractions: Vec<f32>,
    targets: Vec<Coverage>,
}
impl Visibility {
    pub(crate) fn prepare(&mut self, len: usize) {
        self.fractions.resize(len, 0.);
        self.targets.resize(len, Coverage::default());
    }
    pub(crate) fn clear(&mut self, i: usize) {
        self.fractions[i] = 0.;
        self.targets[i] = Coverage::default();
    }
    pub(crate) fn update<T: Into<Coverage>>(
        &mut self,
        i: usize,
        elapsed: f32,
        refresh: bool,
        sample: impl FnOnce() -> T,
    ) -> f32 {
        if refresh {
            let mut coverage = sample().into();
            if coverage.open >= 0.95 {
                coverage.open = 1.;
            }
            self.targets[i] = coverage;
        }
        // SDK c_pixel_visibility.h default query fade time, in seconds.
        let value = crate::attention::approach(
            self.targets[i].open,
            self.fractions[i],
            elapsed.max(0.) / 0.0625,
        );
        self.fractions[i] = value;
        value * self.targets[i].on_screen
    }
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
        for id in 0..world.entities.len() {
            self.spawn_at(world, id);
        }
    }

    /// `spawn` for entity `id`, when it is an env_lightglow (one that came after the map loaded).
    pub(crate) fn spawn_at(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        if e.class() != "env_lightglow" {
            return;
        }
        let glow = Glow {
            material: variant(e).material_key(MATERIAL),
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

    /// This frame's halos: `pose(id)` gives a live glow's origin and forward.
    pub fn quads<T: Into<Coverage>>(
        &self,
        eye: Vec3,
        mut sight: Sight<'_, impl Fn(Vec3, f32, f32) -> T>,
        pose: impl Fn(usize) -> Option<(Vec3, Vec3)>,
        out: &mut Vec<Quad>,
    ) {
        sight.seen.prepare(self.glows.len());
        for (i, (&id, glow)) in self.glows.iter().enumerate() {
            let Some((origin, forward)) = pose(id) else {
                sight.seen.clear(i);
                continue;
            };
            let color = glow.color * glow.fade(eye - origin, forward);
            if color.length_squared() < 0.00001 {
                sight.seen.clear(i);
                continue;
            }
            let color = color * sight.of(i, origin, glow.proxy, 1.);
            if color == Vec3::ZERO {
                continue;
            }
            let to_glow = (origin - eye).normalize_or_zero();
            out.push(overlay(
                eye,
                to_glow,
                (glow.horizontal, glow.vertical),
                color,
                glow.material.clone(),
            ));
        }
    }
}

pub(crate) fn overlay(
    eye: Vec3,
    direction: Vec3,
    (width, height): (f32, f32),
    color: Vec3,
    material: String,
) -> Quad {
    let right = direction.cross(Vec3::Z).normalize_or(-Vec3::Y);
    let up = right.cross(direction);
    let base = eye + direction * OVERLAY_DISTANCE;
    let (r, u) = (right * width, up * height);
    let shade = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.).round();
    Quad {
        material,
        positions: [base - r - u, base - r + u, base + r + u, base + r - u],
        color: [shade.x as u8, shade.y as u8, shade.z as u8, 255],
        uv: crate::explosion_particles::UV,
    }
}

#[test]
fn clipping_follows_the_frame_without_fading_or_snapping() {
    let mut seen = Visibility::default();
    seen.prepare(1);
    let sample = |open, on_screen| Coverage { open, on_screen };
    assert_eq!(seen.update(0, 0.1, true, || sample(0.96, 0.5)), 0.5);
    assert_eq!(seen.update(0, 0., true, || sample(1., 0.96)), 0.96);
    assert_eq!(seen.update(0, 0., true, || sample(0., 0.)), 0.);
    assert_eq!(seen.update(0, 0.03125, false, || 1.), 0.);
    assert_eq!(seen.update(0, 0., true, || sample(1., 0.5)), 0.25);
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

    fn draw_seen(
        glows: &EnvLightGlows,
        eye: Vec3,
        open: impl Fn(Vec3, f32, f32) -> f32,
    ) -> Vec<Quad> {
        let mut out = Vec::new();
        let sight = Sight {
            seen: &mut Visibility::default(),
            elapsed: 1.,
            refresh: true,
            open,
        };
        glows.quads(eye, sight, |_| Some((Vec3::ZERO, Vec3::X)), &mut out);
        out
    }

    fn draw(glows: &EnvLightGlows, eye: Vec3) -> Vec<Quad> {
        draw_seen(glows, eye, |_, _, _| 1.)
    }

    #[test]
    fn authored_hdr_glow_reuses_visibility_between_ticks() {
        let world = world(&[("HDRColorScale", "2.5")]);
        let mut glows = EnvLightGlows::default();
        glows.spawn(&world);
        let mut history = Visibility::default();
        for (refresh, red) in [(true, 128), (false, 255)] {
            let mut out = Vec::new();
            let sight = Sight {
                seen: &mut history,
                elapsed: 0.03125,
                refresh,
                open: |_, _, _| {
                    assert!(refresh);
                    1.
                },
            };
            let pose = |_| Some((Vec3::ZERO, Vec3::X));
            glows.quads(Vec3::X * 600., sight, pose, &mut out);
            assert_eq!(out[0].color[0], red);
            let (name, mode) = map_materials(&world).next().unwrap();
            assert_eq!(mode, DrawVariant::HdrGlow(2.5_f32.to_bits()));
            assert_eq!(out[0].material, mode.material_key(&name));
        }
    }

    #[test]
    fn partial_proxy_scales_halo_brightness() {
        let mut glows = EnvLightGlows::default();
        glows.spawn(&world(&[("GlowProxySize", "12")]));
        let out = draw_seen(&glows, Vec3::X * 600., |_, r, aspect| {
            assert_eq!((r, aspect), (12., 1.));
            0.5
        });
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
        assert!(draw_seen(&glows, Vec3::X * 600., |_, _, _| 0.).is_empty());
        assert_eq!(map_materials(&world(&[])).count(), 1);
        assert_eq!(map_materials(&World::default()).count(), 0);
    }
}
