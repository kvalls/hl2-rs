//! Entity `renderfx` alpha modulation matching Source SDK `public/const.h` (`RenderFx_t`)
//! and `game/client/c_baseentity.cpp` (`C_BaseEntity::ComputeFxBlend`).

use crate::entities::{number, State};
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

/// Alpha-animating Source `RenderFx_t` modes (`public/const.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RenderFx {
    PulseSlow = 1,
    PulseFast = 2,
    PulseSlowWide = 3,
    PulseFastWide = 4,
    FadeSlow = 5,
    FadeFast = 6,
    SolidSlow = 7,
    SolidFast = 8,
    StrobeSlow = 9,
    StrobeFast = 10,
    StrobeFaster = 11,
    FlickerSlow = 12,
    FlickerFast = 13,
    Distort = 15,
    Hologram = 16,
    PulseFastWider = 24,
}

impl RenderFx {
    /// Parses a numeric Source `renderfx` keyvalue into an alpha-animating effect.
    pub fn parse(code: i32) -> Option<Self> {
        match code {
            1 => Some(Self::PulseSlow),
            2 => Some(Self::PulseFast),
            3 => Some(Self::PulseSlowWide),
            4 => Some(Self::PulseFastWide),
            5 => Some(Self::FadeSlow),
            6 => Some(Self::FadeFast),
            7 => Some(Self::SolidSlow),
            8 => Some(Self::SolidFast),
            9 => Some(Self::StrobeSlow),
            10 => Some(Self::StrobeFast),
            11 => Some(Self::StrobeFaster),
            12 => Some(Self::FlickerSlow),
            13 => Some(Self::FlickerFast),
            15 => Some(Self::Distort),
            16 => Some(Self::Hologram),
            24 => Some(Self::PulseFastWider),
            _ => None,
        }
    }

    pub fn is_fade(self) -> bool {
        matches!(
            self,
            Self::FadeSlow | Self::FadeFast | Self::SolidSlow | Self::SolidFast
        )
    }

    pub fn is_hologram(self) -> bool {
        matches!(self, Self::Hologram)
    }
}

/// Per-entity `renderfx` mode and mutable base alpha (`m_clrRender->a`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderFxEntry {
    pub fx: RenderFx,
    pub base_alpha: u8,
}

impl RenderFxEntry {
    /// Builds an entry from entity keyvalues when `renderfx` actively animates visibility/alpha.
    pub fn from_entity(e: &Entity) -> Option<Self> {
        let mode = number(e, "rendermode", 0.) as i32;
        if matches!(mode, 6 | 10) {
            return None;
        }
        let fx = RenderFx::parse(number(e, "renderfx", 0.) as i32)?;
        let base_alpha = number(e, "renderamt", 255.).round().clamp(0., 255.) as u8;
        if matches!(fx, RenderFx::SolidSlow | RenderFx::SolidFast) && base_alpha == 255 {
            return None;
        }
        Some(Self { fx, base_alpha })
    }

    /// Whether opaque or alpha-tested materials need promotion to `AlphaMode::Blend`.
    pub fn needs_blend_promotion(self) -> bool {
        match self.fx {
            RenderFx::PulseSlow
            | RenderFx::PulseFast
            | RenderFx::PulseSlowWide
            | RenderFx::PulseFastWide
            | RenderFx::PulseFastWider
            | RenderFx::FadeSlow
            | RenderFx::FadeFast
            | RenderFx::Distort
            | RenderFx::Hologram => true,
            RenderFx::SolidSlow
            | RenderFx::SolidFast
            | RenderFx::StrobeSlow
            | RenderFx::StrobeFast
            | RenderFx::StrobeFaster
            | RenderFx::FlickerSlow
            | RenderFx::FlickerFast => self.base_alpha < 255,
        }
    }

    /// Advances `kRenderFxFade*` / `kRenderFxSolid*` per tick toward `0` or `255`.
    pub fn step_fade(&mut self) {
        self.base_alpha = match self.fx {
            RenderFx::FadeSlow => self.base_alpha.saturating_sub(1),
            RenderFx::FadeFast => self.base_alpha.saturating_sub(4),
            RenderFx::SolidSlow => self.base_alpha.saturating_add(1),
            RenderFx::SolidFast => self.base_alpha.saturating_add(4),
            _ => self.base_alpha,
        };
    }

    /// Evaluates Source SDK `C_BaseEntity::ComputeFxBlend` (`0..=255`).
    pub fn blend(self, id: usize, time: f64, hologram_forward_dist: Option<f32>) -> u8 {
        let offset = (id as f64) * 363.0;
        let alpha = f64::from(self.base_alpha);
        let value = match self.fx {
            RenderFx::PulseSlow => (alpha + 16.0 * (time * 2.0 + offset).sin()) as i32,
            RenderFx::PulseFast => (alpha + 16.0 * (time * 8.0 + offset).sin()) as i32,
            RenderFx::PulseSlowWide => (alpha + 64.0 * (time * 2.0 + offset).sin()) as i32,
            RenderFx::PulseFastWide => (alpha + 64.0 * (time * 8.0 + offset).sin()) as i32,
            RenderFx::PulseFastWider => (255.0 * (time * 12.0 + offset).sin().abs()) as i32,
            RenderFx::FadeSlow | RenderFx::FadeFast | RenderFx::SolidSlow | RenderFx::SolidFast => {
                i32::from(self.base_alpha)
            }
            RenderFx::StrobeSlow => {
                strobe_step((20.0 * (time * 4.0 + offset).sin()) as i32, self.base_alpha)
            }
            RenderFx::StrobeFast => strobe_step(
                (20.0 * (time * 16.0 + offset).sin()) as i32,
                self.base_alpha,
            ),
            RenderFx::StrobeFaster => strobe_step(
                (20.0 * (time * 36.0 + offset).sin()) as i32,
                self.base_alpha,
            ),
            RenderFx::FlickerSlow => strobe_step(
                (20.0 * ((time * 2.0).sin() + (time * 17.0 + offset).sin())) as i32,
                self.base_alpha,
            ),
            RenderFx::FlickerFast => strobe_step(
                (20.0 * ((time * 16.0).sin() + (time * 23.0 + offset).sin())) as i32,
                self.base_alpha,
            ),
            RenderFx::Distort => 180 + jitter(id, time),
            RenderFx::Hologram => {
                let dist = hologram_forward_dist.unwrap_or(1.0);
                if dist <= 0.0 {
                    0
                } else {
                    let base = if dist <= 100.0 {
                        180
                    } else {
                        ((1.0 - (dist - 100.0) / 400.0) * 180.0) as i32
                    };
                    base + jitter(id, time)
                }
            }
        };
        value.clamp(0, 255) as u8
    }
}

fn strobe_step(signal: i32, base_alpha: u8) -> i32 {
    if signal < 0 {
        0
    } else {
        i32::from(base_alpha)
    }
}

fn jitter(id: usize, time: f64) -> i32 {
    let frame = (time * 60.0).floor().max(0.0) as u64;
    let mut x = (id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ frame;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    (x & 63) as i32 - 32
}

/// The render color and alpha (`m_clrRender`) of an entity that took `Alpha` or `Color`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderColor {
    pub rgb: [u8; 3],
    alpha: u8,
    /// `kRenderNormal`: ComputeFxBlend draws it opaque whatever its alpha.
    opaque: bool,
}

impl RenderColor {
    fn from_entity(e: &Entity) -> Self {
        let rgb = e.get("rendercolor").and_then(modkit_core::parse_vec3);
        Self {
            rgb: rgb.map_or([255; 3], color_bytes),
            alpha: byte(number(e, "renderamt", 255.)),
            // A beam draws with its alpha in every mode.
            opaque: number(e, "rendermode", 0.) as i32 == 0 && e.class() != "env_beam",
        }
    }
}

/// An integer input held to 0..=255.
fn byte(value: f32) -> u8 {
    value.clamp(0., 255.) as u8
}

fn color_bytes(color: glam::Vec3) -> [u8; 3] {
    color.to_array().map(byte)
}

/// The first three numbers of a color input; a missing or malformed one is 0, as
/// UTIL_StringToColor32 leaves it.
pub(crate) fn input_color(value: &str) -> [u8; 3] {
    let mut numbers = value.split_whitespace();
    std::array::from_fn(|_| byte(numbers.next().and_then(|n| n.parse().ok()).unwrap_or(0.)))
}

/// Active `renderfx` entries for the loaded map, indexed by entity id, and the colors that
/// inputs have changed. An entity no input reached has no color here.
#[derive(Clone, Debug, Default)]
pub struct RenderFxTable {
    entries: BTreeMap<usize, RenderFxEntry>,
    colors: BTreeMap<usize, RenderColor>,
    /// Entities whose first color input the host has not seen yet.
    recolored: Vec<usize>,
    /// Shadows that `EnableShadow` and `DisableShadow` switched on or off.
    shadows: BTreeMap<usize, bool>,
    has_fade: bool,
    has_hologram: bool,
}

impl RenderFxTable {
    pub fn spawn(&mut self, world: &World) {
        self.entries.clear();
        self.colors.clear();
        self.recolored.clear();
        self.shadows.clear();
        self.has_fade = false;
        self.has_hologram = false;
        for (id, entity) in world.entities.iter().enumerate() {
            self.spawn_one(id, entity);
        }
    }

    pub fn spawn_one(&mut self, id: usize, e: &Entity) {
        if let Some(entry) = RenderFxEntry::from_entity(e) {
            self.has_fade |= entry.fx.is_fade();
            self.has_hologram |= entry.fx.is_hologram();
            self.entries.insert(id, entry);
        }
    }

    pub fn tick(&mut self, states: &[State]) {
        if !self.has_fade {
            return;
        }
        for (&id, entry) in &mut self.entries {
            if !entry.fx.is_fade() {
                continue;
            }
            if let Some(state) = states.get(id) {
                if state.visible && !state.killed {
                    entry.step_fade();
                }
            }
        }
    }

    /// CBaseEntity's `Alpha`, `Color`, `EnableShadow` and `DisableShadow` inputs (Source SDK
    /// `game/server/baseentity.cpp`); false for any other input.
    pub fn input(&mut self, id: usize, e: &Entity, input: &str, value: &str) -> bool {
        if matches!(input, "enableshadow" | "disableshadow") {
            self.shadows.insert(id, input == "enableshadow");
            return true;
        }
        if !matches!(input, "alpha" | "color") {
            return false;
        }
        let color = self.colors.entry(id).or_insert_with(|| {
            self.recolored.push(id);
            RenderColor::from_entity(e)
        });
        if input == "color" {
            color.rgb = input_color(value);
            return true;
        }
        color.alpha = byte(value.trim().parse().unwrap_or(0.));
        if let Some(entry) = self.entries.get_mut(&id) {
            entry.base_alpha = color.alpha;
        }
        true
    }

    /// Whether an input left the entity's shadow on or off; `None` when none reached it.
    pub fn shadow(&self, id: usize) -> Option<bool> {
        self.shadows.get(&id).copied()
    }

    /// The color inputs gave an entity; `None` when none reached it.
    pub fn color(&self, id: usize) -> Option<RenderColor> {
        self.colors.get(&id).copied()
    }

    pub fn has_colors(&self) -> bool {
        !self.colors.is_empty()
    }

    /// Whether [`Self::take_recolored`] has anything to give.
    pub fn has_recolored(&self) -> bool {
        !self.recolored.is_empty()
    }

    /// Entities that took their first color input since the last call.
    pub fn take_recolored(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.recolored)
    }

    /// Whether an input left the entity with nothing to draw.
    pub fn faded_out(&self, id: usize) -> bool {
        self.colors
            .get(&id)
            .is_some_and(|c| c.alpha == 0 && !c.opaque && !self.entries.contains_key(&id))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.colors.is_empty()
    }

    pub fn contains(&self, id: usize) -> bool {
        self.entries.contains_key(&id)
    }

    pub fn get(&self, id: usize) -> Option<RenderFxEntry> {
        self.entries.get(&id).copied()
    }

    pub fn has_hologram(&self) -> bool {
        self.has_hologram
    }

    pub fn blend(&self, id: usize, time: f64, hologram_forward_dist: Option<f32>) -> Option<u8> {
        if let Some(entry) = self.entries.get(&id) {
            return Some(entry.blend(id, time, hologram_forward_dist));
        }
        let color = self.colors.get(&id)?;
        Some(if color.opaque { 255 } else { color.alpha })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ent(props: &[(&str, &str)]) -> Entity {
        Entity {
            properties: props
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    #[test]
    fn skips_none_nodissipation_hidden_and_already_solid() {
        assert!(RenderFxEntry::from_entity(&ent(&[])).is_none());
        assert!(RenderFxEntry::from_entity(&ent(&[("renderfx", "14")])).is_none());
        assert!(RenderFxEntry::from_entity(&ent(&[("renderfx", "19")])).is_none());
        assert!(RenderFxEntry::from_entity(&ent(&[
            ("rendermode", "6"),
            ("renderfx", "2"),
            ("renderamt", "150")
        ]))
        .is_none());
        assert!(RenderFxEntry::from_entity(&ent(&[
            ("rendermode", "10"),
            ("renderfx", "2"),
            ("renderamt", "150")
        ]))
        .is_none());
        assert!(
            RenderFxEntry::from_entity(&ent(&[("renderfx", "8"), ("renderamt", "255")])).is_none()
        );
        let solid = RenderFxEntry::from_entity(&ent(&[("renderfx", "8"), ("renderamt", "64")]))
            .expect("partial solid entity is animated");
        assert!(solid.needs_blend_promotion());
    }

    #[test]
    fn inputs_switch_a_shadow_and_leave_the_colors_alone() {
        let (mut table, prop) = (RenderFxTable::default(), ent(&[("disableshadows", "1")]));
        assert_eq!(table.shadow(4), None);
        for (input, on) in [("enableshadow", true), ("disableshadow", false)] {
            assert!(table.input(4, &prop, input, ""));
            assert_eq!(table.shadow(4), Some(on));
        }
        assert!(!table.has_colors() && table.shadow(5).is_none());
    }

    #[test]
    fn pulse_strobe_and_flicker_match_compute_fx_blend() {
        let pulse_fast = RenderFxEntry::from_entity(&ent(&[
            ("rendermode", "2"),
            ("renderfx", "2"),
            ("renderamt", "150"),
        ]))
        .unwrap();
        assert!(pulse_fast.needs_blend_promotion());
        let samples: Vec<u8> = (0..16)
            .map(|step| pulse_fast.blend(8, f64::from(step) * 0.05, None))
            .collect();
        let min = *samples.iter().min().unwrap();
        let max = *samples.iter().max().unwrap();
        assert!(min < 140 && max > 160 && min >= 134 && max <= 166);

        let pulse_slow = RenderFxEntry {
            fx: RenderFx::PulseSlow,
            base_alpha: 100,
        };
        assert_ne!(
            pulse_slow.blend(0, 0.25, None),
            pulse_slow.blend(1, 0.25, None)
        );

        let slow_wide = RenderFxEntry {
            fx: RenderFx::PulseSlowWide,
            base_alpha: 128,
        };
        let fast_wide = RenderFxEntry {
            fx: RenderFx::PulseFastWide,
            base_alpha: 128,
        };
        let faster_wider = RenderFxEntry {
            fx: RenderFx::PulseFastWider,
            base_alpha: 10,
        };
        assert!(slow_wide.blend(0, std::f64::consts::FRAC_PI_4, None) >= 190);
        assert!(fast_wide.blend(0, 3.0 * std::f64::consts::FRAC_PI_8 / 2.0, None) <= 66);
        assert!(faster_wider.blend(0, std::f64::consts::FRAC_PI_2 / 12.0, None) >= 254);

        for (fx, rate) in [
            (RenderFx::StrobeSlow, 4.0),
            (RenderFx::StrobeFast, 16.0),
            (RenderFx::StrobeFaster, 36.0),
        ] {
            let entry = RenderFxEntry {
                fx,
                base_alpha: 200,
            };
            assert_eq!(
                entry.blend(0, (std::f64::consts::FRAC_PI_2) / rate, None),
                200
            );
            assert_eq!(
                entry.blend(0, (3.0 * std::f64::consts::FRAC_PI_2) / rate, None),
                0
            );
            assert!(entry.needs_blend_promotion());
        }

        let opaque_strobe = RenderFxEntry {
            fx: RenderFx::StrobeFast,
            base_alpha: 255,
        };
        assert!(!opaque_strobe.needs_blend_promotion());

        let flicker_slow = RenderFxEntry {
            fx: RenderFx::FlickerSlow,
            base_alpha: 190,
        };
        let flicker_fast = RenderFxEntry {
            fx: RenderFx::FlickerFast,
            base_alpha: 190,
        };
        assert!((0..40)
            .map(|i| flicker_slow.blend(3, f64::from(i) * 0.05, None))
            .any(|a| a == 0));
        assert!((0..40)
            .map(|i| flicker_slow.blend(3, f64::from(i) * 0.05, None))
            .any(|a| a == 190));
        assert!((0..40)
            .map(|i| flicker_fast.blend(3, f64::from(i) * 0.02, None))
            .any(|a| a == 0));
    }

    #[test]
    fn fades_step_only_when_visible_and_alive_and_hologram_fades_with_distance() {
        let world = World {
            entities: vec![
                ent(&[("renderfx", "5"), ("renderamt", "10")]),
                ent(&[("renderfx", "6"), ("renderamt", "6")]),
                ent(&[("renderfx", "7"), ("renderamt", "250")]),
                ent(&[("renderfx", "8"), ("renderamt", "250")]),
                ent(&[("renderfx", "15")]),
                ent(&[("renderfx", "16")]),
            ],
            ..Default::default()
        };
        let mut scene = crate::entities::Scene::new(&world);
        assert!(scene.render_fx.has_fade);
        assert!(scene.render_fx.has_hologram());

        for s in &mut scene.states {
            s.visible = true;
        }
        scene.states[2].visible = false;
        scene.states[3].killed = true;

        scene.render_fx.tick(&scene.states);
        assert_eq!(scene.render_fx.blend(0, 0.0, None), Some(9));
        assert_eq!(scene.render_fx.blend(1, 0.0, None), Some(2));
        assert_eq!(scene.render_fx.blend(2, 0.0, None), Some(250));
        assert_eq!(scene.render_fx.blend(3, 0.0, None), Some(250));
        scene.render_fx.tick(&scene.states);
        assert_eq!(scene.render_fx.blend(1, 0.0, None), Some(0));

        let distort = scene.render_fx.blend(4, 0.5, None).unwrap();
        assert!((148..=211).contains(&distort));
        assert_eq!(scene.render_fx.blend(5, 0.5, Some(0.0)), Some(0));
        assert_eq!(scene.render_fx.blend(5, 0.5, Some(-10.0)), Some(0));
        assert!((148..=211).contains(&scene.render_fx.blend(5, 0.5, Some(50.0)).unwrap()));
        assert_eq!(
            scene.render_fx.blend(5, 0.5, Some(500.0)).unwrap() as i32,
            jitter(5, 0.5).clamp(0, 255)
        );
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_ep1_background01_and_canals_c17_03_register_render_fx() {
        let install = source_assets::install::discover().expect("HL2 install");
        for (game, map, target_model, expected_fx, expected_promo) in [
            (
                "episodic",
                "ep1_background01",
                "*8",
                RenderFx::PulseFast,
                true,
            ),
            ("hl2", "d3_c17_03", "*16", RenderFx::FlickerSlow, false),
        ] {
            let bsp_path = install.join(game).join("maps").join(format!("{map}.bsp"));
            let bsp = std::fs::read(&bsp_path).expect("bsp");
            let world = source_assets::bsp::Bsp::parse(&bsp)
                .expect("parsed bsp")
                .world(map)
                .expect("world");
            let mut table = RenderFxTable::default();
            table.spawn(&world);
            let id = world
                .entities
                .iter()
                .position(|e| e.get("model") == Some(target_model))
                .expect("target brush entity");
            let entry = table.get(id).expect("renderfx entry");
            assert_eq!(entry.fx, expected_fx);
            assert_eq!(entry.needs_blend_promotion(), expected_promo);
            if expected_fx == RenderFx::PulseFast {
                let mut vals = std::collections::BTreeSet::new();
                for step in 0..20 {
                    vals.insert(entry.blend(id, f64::from(step) * 0.05, None));
                }
                assert!(
                    vals.len() > 4
                        && *vals.iter().min().unwrap() >= 134
                        && *vals.iter().max().unwrap() <= 166
                );
            } else {
                let vals: std::collections::BTreeSet<u8> = (0..40)
                    .map(|step| entry.blend(id, f64::from(step) * 0.05, None))
                    .collect();
                assert!(vals.contains(&0) && vals.contains(&255));
            }
        }
    }
}
