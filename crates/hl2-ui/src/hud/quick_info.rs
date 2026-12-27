//! Health and ammunition arcs around the view crosshair.
use super::{alpha, color, number, HudFont};
use anyhow::{Context, Result};
use glam::{vec2, Vec2};
use hl2_simulation::gameplay::{Inventory, Weapon};
use source_assets::{
    keyvalues::{self, Entry},
    vpk::Vfs,
};
use source_ui::{
    canvas::{
        draw_texture_ex, texture, Canvas, Color, DrawTextureParams, MutexCell, Rect, Texture2D,
    },
    font::FontFace,
};
use std::collections::BTreeMap;

struct QuickInfoFade {
    at: f64,
    duration: f64,
    from: f32,
    target: f32,
}

pub(super) struct QuickInfoState {
    pub(super) health: i32,
    pub(super) ammo: i32,
    pub(super) event_at: f64,
    pub(super) time: f64,
    pub(super) alpha: f32,
    pub(super) dimmed: bool,
    pub(super) faded_out: bool,
    fade: Option<QuickInfoFade>,
    pub(super) warn_health: bool,
    pub(super) warn_ammo: bool,
    pub(super) health_warning: f32,
    pub(super) ammo_warning: f32,
    pending_sounds: Vec<String>,
}

impl Default for QuickInfoState {
    fn default() -> Self {
        Self {
            health: 100,
            ammo: 0,
            event_at: 0.,
            time: 0.,
            alpha: 255.,
            dimmed: false,
            faded_out: false,
            fade: None,
            warn_health: false,
            warn_ammo: false,
            health_warning: 0.,
            ammo_warning: 0.,
            pending_sounds: Vec::new(),
        }
    }
}

impl QuickInfoState {
    pub(super) fn observe(
        &mut self,
        health: i32,
        ammo: i32,
        maximum: i32,
        time: f64,
        zoomed: bool,
    ) -> f32 {
        if time < self.time {
            *self = Self::default();
        }
        let dt = (time - self.time).max(0.) as f32;
        self.time = time;
        if let Some(fade) = &self.fade {
            let position = ((time - fade.at) / fade.duration).clamp(0., 1.) as f32;
            self.alpha = fade.from + (fade.target - fade.from) * position;
        }
        // CHUDQuickInfo::OnThink: fade completely out while zoomed, restore on exit.
        if zoomed != self.faded_out {
            self.faded_out = zoomed;
            self.dimmed = false;
            self.event_at = time;
            self.fade = Some(QuickInfoFade {
                at: time,
                duration: if zoomed { 0.25 } else { 0.5 },
                from: self.alpha,
                target: if zoomed { 0. } else { 255. },
            });
        } else if !self.faded_out {
            // Published OnThink runs before Paint updates the activity timestamp.
            let dimmed = time - self.event_at > 1.;
            if dimmed != self.dimmed {
                self.dimmed = dimmed;
                self.fade = Some(QuickInfoFade {
                    at: time,
                    duration: if dimmed { 2. } else { 0.5 },
                    from: self.alpha,
                    target: if dimmed { 64. } else { 255. },
                });
            }
        }
        if health != self.health {
            self.health = health;
            self.event_at = time;
            let warn = health <= 25;
            if warn && !self.warn_health {
                self.health_warning = 255.;
                self.pending_sounds.push("HUDQuickInfo.LowHealth".into());
            }
            self.warn_health = warn;
        }
        if ammo != self.ammo {
            self.ammo = ammo;
            self.event_at = time;
            // Retail client float at 0x10370f58 is 0.25, corroborating the SDK threshold.
            let warn = maximum > 1 && ammo as f32 / maximum as f32 <= 0.25;
            if warn && !self.warn_ammo {
                self.ammo_warning = 255.;
                self.pending_sounds.push("HUDQuickInfo.LowAmmo".into());
            }
            self.warn_ammo = warn;
        }
        dt
    }

    pub(super) fn drain_sounds(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_sounds)
    }

    pub(super) fn warning_color(
        warn: bool,
        remaining: &mut f32,
        time: f64,
        dt: f32,
        normal: Color,
        caution: Color,
    ) -> Option<(Color, bool)> {
        let pulse = ((time as f32 * 8.).sin().abs() * 128.) as i32;
        let full = *remaining > 0.;
        if full {
            if *remaining <= dt * 200. {
                if pulse < 40 {
                    *remaining = 0.;
                    return None;
                }
                *remaining += dt * 200.;
            }
            *remaining -= dt * 200.;
        }
        let mut color = if full || warn { caution } else { normal };
        // The original Color constructor stores this product in an unsigned byte.
        color.a = f32::from(if full || warn {
            (pulse * 255) as u8
        } else {
            138
        }) / 255.;
        Some((color, full))
    }
}

pub(super) struct QuickInfoHud {
    canvas: Canvas,
    font: HudFont,
    center: Texture2D,
    center_rect: Rect,
    left: String,
    left_empty: String,
    right: String,
    right_empty: String,
    pub(super) normal: Color,
    pub(super) caution: Color,
    pub(super) state: MutexCell<QuickInfoState>,
}
impl QuickInfoHud {
    pub(super) fn load(vfs: &Vfs, fonts: &Entry, colors: &Entry, canvas: Canvas) -> Result<Self> {
        let face = FontFace::load(
            &vfs.read("resource/HL2crosshairs.ttf")?
                .context("QuickInfo font missing")?,
            canvas.clone(),
        )?;
        let resources = keyvalues::parse_resource(
            &vfs.read("scripts/hud_textures.txt")?
                .context("HUD textures missing")?,
        )?;
        let textures = resources
            .first()
            .and_then(|e| e.get("TextureData"))
            .context("HUD TextureData missing")?;
        let character = |name| -> Result<String> {
            Ok(textures
                .get(name)
                .and_then(|e| e.get("character"))
                .and_then(Entry::text)
                .context("QuickInfo glyph missing")?
                .into())
        };
        let center = textures
            .get("crosshair")
            .context("QuickInfo center missing")?;
        let file = center
            .get("file")
            .and_then(Entry::text)
            .context("QuickInfo center material missing")?;
        Ok(Self {
            canvas,
            font: HudFont::read(fonts, "QuickInfo", face, 28.),
            center: texture(vfs, file)?,
            center_rect: Rect::new(
                number(center, "x", 0.),
                number(center, "y", 0.),
                number(center, "width", 40.),
                number(center, "height", 40.),
            ),
            left: character("crosshair_left_full")?,
            left_empty: character("crosshair_left_empty")?,
            right: character("crosshair_right_full")?,
            right_empty: character("crosshair_right_empty")?,
            normal: color(colors, "Normal", Color::from_rgba(255, 208, 64, 255)),
            caution: color(colors, "Caution", Color::from_rgba(255, 48, 0, 255)),
            state: MutexCell::new(QuickInfoState::default()),
        })
    }
    fn progress(&self, full: &str, empty: &str, origin: Vec2, percentage: f32, color: Color) {
        let p = percentage.clamp(0., 1.);
        (p > 0.).then(|| self.font.draw_cropped(empty, origin, vec2(0., p), color));
        (p < 1.).then(|| self.font.draw_cropped(full, origin, vec2(p, 1.), color));
    }
    fn arc_origins(&self) -> [Vec2; 2] {
        let size = self.font.size();
        let effects = self.font.effects();
        let bounds = [&self.left, &self.right].map(|glyph| {
            self.font.face.glyph_bounds(
                glyph.chars().next().expect("installed quick-info glyph"),
                size,
                effects,
            )
        });
        let mut origins = [
            -self.font.width(&self.left) * 2.,
            self.font.width(&self.right),
        ];
        // Preserve authored spacing, but account for side bearings when centering the pair.
        let left = origins[0] + bounds[0].x;
        let right = origins[1] + bounds[1].x + bounds[1].w;
        let offset = self.canvas.width() * 0.5 - (left + right) * 0.5;
        origins.iter_mut().for_each(|x| *x += offset);
        std::array::from_fn(|i| {
            vec2(
                origins[i],
                (self.canvas.height() * 0.5).trunc() - bounds[i].center().y,
            )
        })
    }
    pub(super) fn draw(&self, inv: &Inventory, weapons: &BTreeMap<String, Weapon>, time: f64) {
        let Some(weapon) = weapons.get(&inv.active) else {
            return;
        };
        if inv.health <= 0. || !time.is_finite() {
            return;
        }
        let ammo = inv.owned.get(&inv.active).copied().unwrap_or(-1);
        let mut state = self.state.borrow_mut();
        let dt = state.observe(
            inv.health as i32,
            ammo,
            weapon.magazine,
            time,
            inv.is_suit_zooming(),
        );
        let opacity = state.alpha.clamp(0., 255.) / 255.;
        let x = (self.canvas.width() * 0.5).trunc();
        let y = (self.canvas.height() * 0.5).trunc() - self.font.size().round() * 0.5;
        self.canvas.additive(true);
        draw_texture_ex(
            &self.canvas,
            &self.center,
            x,
            y,
            alpha(
                Color {
                    a: 138. / 255.,
                    ..self.normal
                },
                opacity,
            ),
            DrawTextureParams {
                source: Some(self.center_rect),
                ..Default::default()
            },
        );
        let [left_origin, right_origin] = self.arc_origins();
        let warn_health = state.warn_health;
        if let Some((color, full)) = QuickInfoState::warning_color(
            warn_health,
            &mut state.health_warning,
            time,
            dt,
            self.normal,
            self.caution,
        ) {
            let origin = left_origin;
            let color = alpha(color, opacity);
            if full {
                self.font.draw(&self.left, origin.x, origin.y, color);
            } else {
                self.progress(
                    &self.left,
                    &self.left_empty,
                    origin,
                    1. - inv.health / 100.,
                    color,
                );
            }
        }
        let warn_ammo = state.warn_ammo;
        if let Some((color, full)) = QuickInfoState::warning_color(
            warn_ammo,
            &mut state.ammo_warning,
            time,
            dt,
            self.normal,
            self.caution,
        ) {
            let origin = right_origin;
            let color = alpha(color, opacity);
            if full {
                self.font.draw(&self.right, origin.x, origin.y, color);
            } else {
                let percentage = if weapon.magazine <= 0 {
                    0.
                } else {
                    1. - ammo as f32 / weapon.magazine as f32
                };
                self.progress(&self.right, &self.right_empty, origin, percentage, color);
            }
        }
        self.canvas.additive(false);
    }
}

#[cfg(test)]
mod tests;
