//! env_sprite (SDK shared/sprite.cpp CSprite; client c_sprite.cpp DrawSprite and
//! StandardGlowBlend). A named sprite starts hidden unless SF_SPRITE_STARTON (1); an unnamed one
//! shows; ShowSprite, HideSprite and ToggleSprite switch it. Drawn as a material-oriented quad the
//! size of its texture times `scale`, additive with rendercolor x renderamt x HDRColorScale:
//! kRenderTransAdd (5) depth-tested; kRenderGlow (3) without depth test, faded by
//! (1200 / distance)^2 (at most 1), hidden by what is drawn before it (the pixel-visibility
//! query, sampled across GlowProxySize) and grown by distance / 200 so it keeps its
//! screen size; kRenderWorldGlow (9) is drawn, fades and hides the same but keeps its world size, as does
//! a glow with kRenderFxNoDissipation (renderfx 14), which also skips the fade. Other
//! render modes and frame animation are not modeled.
use crate::entities::number;
use crate::env_lightglow::{Coverage, Sight};
use crate::projectile_visuals::Quad;
use glam::{Quat, Vec3};
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

const STARTON: u32 = 1;
const GLOW: u8 = 3;
const ADD: u8 = 5;
const WORLD_GLOW: u8 = 9;
const NO_DISSIPATION: u8 = 14;

/// The additive draw variants used by supported map sprites.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DrawVariant {
    DepthTested,
    Glow,
    /// Bits of the authored linear HDR multiplier. Equal scales share a draw.
    HdrGlow(u32),
}

impl DrawVariant {
    /// Keys are separate from other effects that can use the same texture.
    pub fn material_key(self, name: &str) -> String {
        match self {
            Self::DepthTested => format!("env_sprite:add:{name}"),
            Self::Glow => format!("env_sprite:glow:{name}"),
            Self::HdrGlow(bits) => format!("hdr_glow:{bits:08x}:{name}"),
        }
    }
}

#[derive(Clone, Debug)]
struct Sprite {
    material: String,
    draw_key: String,
    scale: f32,
    mode: u8,
    proxy: f32,
    /// kRenderFxNoDissipation: no distance fade or growth.
    steady: bool,
    rgb: [f32; 3],
    alpha: u8,
    /// HDRColorScale: the shader multiplies the color by it.
    hdr: f32,
    on: bool,
}

#[derive(Clone, Debug, Default)]
pub struct EnvSprites {
    sprites: BTreeMap<usize, Sprite>,
}

/// `sprites/x.spr` and `materials/Sprites/x.vmt` name the material `sprites/x`.
pub fn material_name(model: &str) -> String {
    let lower = model.to_ascii_lowercase().replace('\\', "/");
    let name = lower.strip_prefix("materials/").unwrap_or(&lower);
    name.trim_end_matches(".spr")
        .trim_end_matches(".vmt")
        .to_owned()
}

/// DrawSpriteModel's fscale: a size of nothing is the texture's own.
fn drawn_scale(scale: f32) -> f32 {
    if scale > 0. {
        scale
    } else {
        1.
    }
}

fn sprite_material(e: &Entity) -> Option<(String, u8, DrawVariant)> {
    let mode = number(e, "rendermode", 0.) as u8;
    let variant = match mode {
        GLOW | WORLD_GLOW => DrawVariant::Glow,
        ADD => DrawVariant::DepthTested,
        _ => return None,
    };
    let name = material_name(e.get("model")?);
    (!name.is_empty()).then_some((name, mode, variant))
}

/// Includes initially hidden sprites so ShowSprite needs no runtime asset load.
pub fn map_materials(world: &World) -> impl Iterator<Item = (String, DrawVariant)> + '_ {
    entities(world).filter_map(|(_, entity)| {
        let (name, _, variant) = sprite_material(entity)?;
        Some((name, variant))
    })
}

fn entities(world: &World) -> impl Iterator<Item = (usize, &Entity)> {
    world
        .entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.class() == "env_sprite")
}

/// Whether `e` is a sprite that shows only while its middle is in the open.
pub fn is_glow(e: &Entity) -> bool {
    e.class() == "env_sprite"
        && sprite_material(e).is_some_and(|(_, mode, _)| matches!(mode, GLOW | WORLD_GLOW))
}

fn spawn_one(e: &Entity) -> Option<Sprite> {
    let (material, mode, variant) = sprite_material(e)?;
    let rgb = modkit_core::parse_vec3(e.get("rendercolor").unwrap_or("255 255 255"))
        .unwrap_or(Vec3::splat(255.));
    let alpha = number(e, "renderamt", 255.).round().clamp(0., 255.) as u8;
    let named = e.get("targetname").is_some_and(|n| !n.is_empty());
    Some(Sprite {
        draw_key: variant.material_key(&material),
        material,
        scale: drawn_scale(number(e, "scale", 1.)),
        mode,
        proxy: proxy_size(e),
        steady: number(e, "renderfx", 0.) as u8 == NO_DISSIPATION,
        rgb: (rgb / 255.).to_array(),
        alpha,
        hdr: number(e, "HDRColorScale", 1.).max(0.),
        on: !named || number(e, "spawnflags", 0.) as u32 & STARTON != 0,
    })
}

impl EnvSprites {
    /// CSprite::Spawn of every env_sprite in a supported render mode.
    pub fn spawn(&mut self, world: &World) {
        self.sprites = entities(world)
            .filter_map(|(id, e)| Some((id, spawn_one(e)?)))
            .collect();
    }

    /// `spawn` for entity `id`, when it is an env_sprite (one that came after the map loaded).
    pub(crate) fn spawn_at(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        if let Some(sprite) = spawn_one(e).filter(|_| e.class() == "env_sprite") {
            self.sprites.insert(id, sprite);
        }
    }

    /// ShowSprite, HideSprite, ToggleSprite, Color, Alpha and SetScale.
    pub fn input(&mut self, id: usize, input: &str, value: &str) -> bool {
        let Some(sprite) = self.sprites.get_mut(&id) else {
            return false;
        };
        sprite.on = match input {
            "showsprite" => true,
            "hidesprite" => false,
            "togglesprite" => !sprite.on,
            "color" => {
                if let Some(rgb) = modkit_core::parse_vec3(value) {
                    sprite.rgb = (rgb / 255.).clamp(Vec3::ZERO, Vec3::ONE).to_array();
                }
                return true;
            }
            // A sprite draws with the brightness it took from renderamt at spawn.
            "alpha" => return true,
            "setscale" => {
                sprite.scale = drawn_scale(value.trim().parse().unwrap_or(0.));
                return true;
            }
            _ => return false,
        };
        true
    }

    /// This frame's quads. `view` is (eye, right, up); `position` gives a sprite entity's
    /// current origin and rotation. The texture supplies size and orientation.
    pub fn quads<T: Into<Coverage>>(
        &self,
        (eye, right, up): (Vec3, Vec3, Vec3),
        (render_fx, time): (&crate::render_fx::RenderFxTable, f64),
        position: impl Fn(usize) -> Option<(Vec3, Quat)>,
        size: impl Fn(&str) -> Option<(f32, f32, Orientation)>,
        mut sight: Sight<'_, impl Fn(Vec3, f32, f32) -> T>,
        out: &mut Vec<Quad>,
    ) {
        let forward = up.cross(right);
        sight.seen.prepare(self.sprites.len());
        for (i, (&id, s)) in self.sprites.iter().enumerate() {
            let (Some((center, rotation)), Some((width, height, orientation))) =
                (s.on.then(|| position(id)).flatten(), size(&s.material))
            else {
                sight.seen.clear(i);
                continue;
            };
            let fx_alpha = render_fx
                .blend(id, time, Some((center - eye).dot(forward)))
                .unwrap_or(s.alpha);
            if fx_alpha == 0 {
                sight.seen.clear(i);
                continue;
            }
            let Some((right, up)) = orientation.axes(center - eye, rotation, right, up) else {
                continue;
            };
            let distance = center.distance(eye);
            let (mut scale, mut blend) = (s.scale, f32::from(fx_alpha) / 255.);
            if s.mode != ADD {
                blend *= sight.of(i, center, s.proxy, width / height.max(1.));
                if distance <= 0. || blend <= 0. {
                    continue;
                }
                if !s.steady {
                    blend *= (1200. * 1200. / (distance * distance)).min(1.);
                    if s.mode == GLOW {
                        scale *= distance / 200.;
                    }
                }
            }
            let color = s
                .rgb
                .map(|c| (c * s.hdr * blend * 255.).round().clamp(0., 255.) as u8);
            if color == [0; 3] {
                continue;
            }
            let (r, u) = (right * width * 0.5 * scale, up * height * 0.5 * scale);
            out.push(Quad {
                material: s.draw_key.clone(),
                positions: [
                    center - r - u,
                    center - r + u,
                    center + r + u,
                    center + r - u,
                ],
                color: [color[0], color[1], color[2], 255],
                uv: [[0., 1.], [0., 0.], [1., 0.], [1., 1.]],
            });
        }
    }
}

pub(crate) fn proxy_size(e: &Entity) -> f32 {
    number(e, "GlowProxySize", 2.).clamp(0., 64.)
}

/// Sprite shader names from sprite_dx9.cpp. The two parallel modes
/// share the same math because the client also rolls vp_parallel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Parallel,
    ParallelUpright,
    FacingUpright,
    Oriented,
}
impl Orientation {
    pub fn parse(name: Option<&str>) -> Self {
        match name
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "vp_parallel" | "vp_parallel_oriented" => Self::Parallel,
            "oriented" => Self::Oriented,
            "facing_upright" => Self::FacingUpright,
            _ => Self::ParallelUpright,
        }
    }
    fn axes(self, to_sprite: Vec3, rotation: Quat, right: Vec3, up: Vec3) -> Option<(Vec3, Vec3)> {
        match self {
            Self::Oriented => Some((rotation * (-Vec3::Y), rotation * Vec3::Z)),
            Self::Parallel => {
                if rotation == Quat::IDENTITY {
                    return Some((right, up));
                }
                let (_, _, roll) = rotation.to_euler(glam::EulerRot::ZYX);
                let (sin, cos) = roll.sin_cos();
                Some((right * cos + up * sin, up * cos - right * sin))
            }
            Self::FacingUpright | Self::ParallelUpright => {
                let direction = if self == Self::FacingUpright {
                    to_sprite.try_normalize()?
                } else {
                    up.cross(right)
                };
                // The upright axis is singular within one degree of vertical.
                if direction.z.abs() > 0.999848 {
                    return None;
                }
                Some((direction.cross(Vec3::Z).try_normalize()?, Vec3::Z))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_lightglow::Visibility;

    /// Looks again after `elapsed` seconds.
    fn sight<F: Fn(Vec3, f32, f32) -> f32>(
        seen: &mut Visibility,
        elapsed: f32,
        open: F,
    ) -> Sight<'_, F> {
        Sight {
            seen,
            elapsed,
            refresh: true,
            open,
        }
    }

    #[test]
    fn axes_follow_material_camera_and_authored_roll() {
        let axes = |name, rotation| {
            Orientation::parse(Some(name))
                .axes(Vec3::Y, rotation, -Vec3::Y, Vec3::Z)
                .unwrap()
        };
        let id = Quat::IDENTITY;
        assert_eq!(axes("parallel_upright", id), (-Vec3::Y, Vec3::Z));
        assert_eq!(axes("facing_upright", id), (Vec3::X, Vec3::Z));
        let yaw = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        assert!(axes("ORIENTED", yaw).0.abs_diff_eq(Vec3::X, 0.00001));
        for name in ["vp_parallel", "vp_parallel_oriented"] {
            let roll = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            assert!(axes(name, roll).0.abs_diff_eq(Vec3::Z, 0.00001));
        }
        assert!(Orientation::parse(None)
            .axes(Vec3::Y, id, -Vec3::Y, -Vec3::X)
            .is_none());
    }
    fn sprite(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: [("classname", "env_sprite")]
                .iter()
                .chain(pairs)
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    #[test]
    fn named_glows_wait_for_show_keep_their_screen_size_and_hide_behind_walls() {
        let world = World {
            entities: vec![
                sprite(&[
                    ("targetname", "glow_1"),
                    ("model", "sprites/flare1.spr"),
                    ("rendermode", "3"),
                    ("origin", "400 0 0"),
                ]),
                sprite(&[
                    ("model", "materials/Sprites/light_glow03.vmt"),
                    ("rendermode", "5"),
                    ("renderamt", "128"),
                    ("HDRColorScale", ".5"),
                    ("origin", "0 0 100"),
                ]),
                sprite(&[("model", "sprites/glow01.spr"), ("rendermode", "0")]),
            ],
            ..Default::default()
        };
        assert_eq!(
            map_materials(&world).collect::<Vec<_>>(),
            vec![
                ("sprites/flare1".into(), DrawVariant::Glow),
                ("sprites/light_glow03".into(), DrawVariant::DepthTested),
            ]
        );
        // A lamp's halo lies inside its housing, so neither glow asks for the depth.
        let halo = sprite(&[("model", "sprites/glow06.spr"), ("rendermode", "9")]);
        assert_eq!(sprite_material(&halo).unwrap().2, DrawVariant::Glow);
        let mut sprites = EnvSprites::default();
        sprites.spawn(&world);
        let fx = crate::render_fx::RenderFxTable::default();
        let view = (Vec3::ZERO, Vec3::Y, Vec3::Z);
        let at = |id: usize| Some((world.entities[id].origin(), Quat::IDENTITY));
        let size = |_: &str| Some((32., 32., Orientation::Parallel));
        let mut out = Vec::new();
        let seen = &mut Visibility::default();
        let open = |_: Vec3, _, _| 1.;
        sprites.quads(view, (&fx, 0.), at, size, sight(seen, 1., open), &mut out);
        // Only the unnamed additive one shows, half of half bright, 32 units across.
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].material,
            DrawVariant::DepthTested.material_key("sprites/light_glow03")
        );
        assert_eq!(out[0].color, [64, 64, 64, 255]);
        assert!((out[0].positions[2].y - out[0].positions[0].y - 32.).abs() < 1e-4);
        assert!(sprites.input(0, "showsprite", ""));
        out.clear();
        sprites.quads(view, (&fx, 0.), at, size, sight(seen, 1., open), &mut out);
        // The glow at 400 units is twice its texture size, without depth test.
        let glow = out
            .iter()
            .find(|q| q.material == DrawVariant::Glow.material_key("sprites/flare1"))
            .expect("glow");
        assert!((glow.positions[2].y - glow.positions[0].y - 64.).abs() < 1e-3);
        // SetScale, as d1_canals_08's gate sends it to its sprites.
        for (scale, across) in [("0.1", 3.2), ("0", 32.)] {
            assert!(sprites.input(1, "setscale", scale));
            out.clear();
            let hidden = |_: Vec3, _, _| 0.;
            sprites.quads(view, (&fx, 0.), at, size, sight(seen, 1., hidden), &mut out);
            assert!((out[0].positions[2].y - out[0].positions[0].y - across).abs() < 1e-4);
        }
        assert_eq!(out.len(), 1);
        // kRenderFxNoDissipation keeps the world size.
        sprites.sprites.get_mut(&0).expect("glow").steady = true;
        out.clear();
        sprites.quads(view, (&fx, 0.), at, size, sight(seen, 1., open), &mut out);
        let glow = out
            .iter()
            .find(|q| q.material == DrawVariant::Glow.material_key("sprites/flare1"))
            .expect("glow");
        assert!((glow.positions[2].y - glow.positions[0].y - 32.).abs() < 1e-3);
        let full = glow.color[0];
        // Half covered it is half as bright; covered whole it takes a sixteenth of a second to go.
        for (covered, elapsed, share) in [(0.5, 1., 0.5), (0., 0.015625, 0.25), (1., 1., 1.)] {
            out.clear();
            let open = |_: Vec3, _, _| covered;
            sprites.quads(
                view,
                (&fx, 0.),
                at,
                size,
                sight(seen, elapsed, open),
                &mut out,
            );
            let glow = DrawVariant::Glow.material_key("sprites/flare1");
            let glow = out.iter().find(|q| q.material == glow).unwrap();
            assert!((f32::from(glow.color[0]) - f32::from(full) * share).abs() <= 1.);
        }
        // Shown again it comes up from nothing.
        assert!(sprites.input(0, "hidesprite", ""));
        sprites.quads(view, (&fx, 0.), at, size, sight(seen, 1., open), &mut out);
        assert_eq!(seen.fractions[0], 0.);
    }

    #[test]
    fn strobe_and_pulse_sprites_follow_render_fx() {
        let world = World {
            entities: vec![sprite(&[
                ("model", "sprites/glow01.spr"),
                ("rendermode", "5"),
                ("renderamt", "200"),
                ("renderfx", "10"),
                ("origin", "100 0 0"),
            ])],
            ..Default::default()
        };
        let mut sprites = EnvSprites::default();
        sprites.spawn(&world);
        let mut fx = crate::render_fx::RenderFxTable::default();
        fx.spawn(&world);
        let view = (Vec3::ZERO, Vec3::Y, Vec3::Z);
        let at = |id: usize| Some((world.entities[id].origin(), Quat::IDENTITY));
        let size = |_: &str| Some((32., 32., Orientation::Parallel));
        let mut out = Vec::new();
        let seen = &mut Visibility::default();
        let open = |_: Vec3, _, _| 1.;
        let bright = std::f64::consts::FRAC_PI_2 / 16.;
        let look = sight(seen, 1., open);
        sprites.quads(view, (&fx, bright), at, size, look, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].color, [200, 200, 200, 255]);
        out.clear();
        let look = sight(seen, 1., open);
        sprites.quads(view, (&fx, 3. * bright), at, size, look, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn color_and_scale_change_in_play() {
        let properties = [("classname", "env_sprite"), ("rendermode", "9")];
        let properties = properties.map(|(k, v)| (k.into(), v.into())).into();
        let mut sprite = Entity { properties };
        sprite
            .properties
            .push(("model".into(), "sprites/glow1.vmt".into()));
        let world = World {
            entities: vec![sprite],
            ..Default::default()
        };
        let mut sprites = EnvSprites::default();
        sprites.spawn(&world);
        assert!(sprites.input(0, "color", "255 0 51"));
        assert!(sprites.input(0, "setscale", "0.5"));
        assert_eq!(sprites.sprites[&0].rgb, [1., 0., 0.2]);
        assert_eq!(sprites.sprites[&0].scale, 0.5);
    }
}
