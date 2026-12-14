//! HEV suit zoom overlay (`CHudZoom` in SDK `client/hl2/hud_zoom.cpp`).
use super::{alpha, color, number, WeaponHud};
use glam::{vec2, Vec2};
use hl2_simulation::gameplay::Inventory;
use source_assets::{keyvalues::Entry, vpk::Vfs};
use source_ui::canvas::{
    draw_texture_ex, texture, Canvas, Color, DrawTextureParams, MutexCell, Rect, Texture2D,
};

const ZOOM_FADE_TIME: f64 = 0.4;
const ZOOM_CIRCLE_1_SEGMENTS: usize = 48;
const ZOOM_CIRCLE_2_SEGMENTS: usize = 64;
const DEFAULT_RETICLE_COLOR: Color = Color::from_rgba(255, 220, 0, 255);

#[derive(Clone, Copy, Debug)]
struct HudZoomLayout {
    circle1_radius: f32,
    circle2_radius: f32,
    dash_gap: f32,
    dash_height: f32,
    reticle_color: Color,
}

impl Default for HudZoomLayout {
    fn default() -> Self {
        Self {
            circle1_radius: 66.,
            circle2_radius: 74.,
            dash_gap: 16.,
            dash_height: 4.,
            reticle_color: DEFAULT_RETICLE_COLOR,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ZoomOverlayState {
    zoom_on: bool,
    zoom_start_time: f64,
    painted: bool,
    last_time: f64,
}

/// Owned `HudZoom` layout, scheme color, `vgui/zoom` vignette texture, and fade state.
pub(super) struct HudZoom {
    layout: HudZoomLayout,
    vignette: Option<Texture2D>,
    state: MutexCell<ZoomOverlayState>,
}

impl HudZoom {
    pub(super) fn load(vfs: &Vfs, layout_root: &Entry, colors: &Entry) -> Self {
        let layout = layout_root
            .get("HudZoom")
            .map(|entry| HudZoomLayout {
                circle1_radius: number(entry, "Circle1Radius", 66.),
                circle2_radius: number(entry, "Circle2Radius", 74.),
                dash_gap: number(entry, "DashGap", 16.),
                dash_height: number(entry, "DashHeight", 4.),
                reticle_color: color(colors, "ZoomReticleColor", DEFAULT_RETICLE_COLOR),
            })
            .unwrap_or(HudZoomLayout {
                reticle_color: color(colors, "ZoomReticleColor", DEFAULT_RETICLE_COLOR),
                ..HudZoomLayout::default()
            });
        Self {
            layout,
            vignette: texture(vfs, "vgui/zoom").ok(),
            state: MutexCell::new(ZoomOverlayState::default()),
        }
    }

    fn evaluate(&self, zooming: bool, time: f64) -> Option<(f32, f32)> {
        let mut state = self.state.borrow_mut();
        if time < state.last_time {
            *state = ZoomOverlayState::default();
        }
        state.last_time = time;
        if zooming && !state.zoom_on {
            state.zoom_on = true;
            state.zoom_start_time = time;
        } else if !zooming && state.zoom_on {
            state.zoom_on = false;
            state.zoom_start_time = time;
        }

        let elapsed = (time - state.zoom_start_time).max(0.);
        if state.zoom_on {
            let frac = (elapsed / ZOOM_FADE_TIME).clamp(0., 1.) as f32;
            state.painted = true;
            return Some((frac, frac));
        }
        if !state.painted {
            return None;
        }
        let frac = (elapsed / ZOOM_FADE_TIME).clamp(0., 1.) as f32;
        if frac >= 1. {
            state.painted = false;
            return None;
        }
        Some(((1. - frac) * 0.25, 1. - frac * 0.5))
    }

    fn reset(&self) {
        *self.state.borrow_mut() = ZoomOverlayState::default();
    }

    pub(super) fn draw(&self, canvas: &Canvas, inv: &Inventory, time: f64) {
        if !inv.suit || inv.health <= 0. || !time.is_finite() {
            self.reset();
            return;
        }
        let Some((alpha_val, scale)) = self.evaluate(inv.is_suit_zooming(), time) else {
            return;
        };
        if alpha_val <= 0. {
            return;
        }
        let wide = canvas.width();
        let tall = canvas.height();
        if wide <= 0. || tall <= 0. {
            return;
        }
        let center = vec2(wide * 0.5, tall * 0.5);
        let prop = crate::proportional::scale(vec2(wide, tall));
        let reticle = alpha(
            Color {
                a: 64. / 255.,
                ..self.layout.reticle_color
            },
            alpha_val,
        );
        canvas.additive(false);
        draw_outlined_circle(
            canvas,
            center,
            self.layout.circle1_radius * prop * scale,
            ZOOM_CIRCLE_1_SEGMENTS,
            reticle,
        );
        draw_outlined_circle(
            canvas,
            center,
            self.layout.circle2_radius * prop * scale,
            ZOOM_CIRCLE_2_SEGMENTS,
            reticle,
        );

        let dash_h = (self.layout.dash_height * prop).max(1.);
        let ypos = center.y - dash_h * 0.5;
        let gap = (self.layout.dash_gap * prop * scale.max(0.1)).max(1.);
        let dash_max = (center.x.max(wide - center.x) / gap) as i32;
        for dash in 2..dash_max {
            let offset = gap * dash as f32;
            let left = (center.x - offset + 0.5).floor();
            let right = (center.x + offset + 0.5).floor();
            canvas.rectangle(left, ypos, 1., dash_h, reticle);
            canvas.rectangle(right, ypos, 1., dash_h, reticle);
        }

        if let Some(tex) = &self.vignette {
            draw_vignette(canvas, tex, wide, tall, alpha_val);
        }
    }
}

fn draw_outlined_circle(canvas: &Canvas, center: Vec2, radius: f32, segments: usize, color: Color) {
    if radius <= 0. || segments < 3 || color.a <= 0. {
        return;
    }
    let half_thickness = 0.5;
    let step = std::f32::consts::TAU / segments as f32;
    for i in 0..segments {
        let a0 = i as f32 * step;
        let a1 = (i + 1) as f32 * step;
        let d0 = vec2(a0.cos(), a0.sin());
        let d1 = vec2(a1.cos(), a1.sin());
        let p0 = center + d0 * radius;
        let p1 = center + d1 * radius;
        let edge = p1 - p0;
        let len = edge.length();
        if len <= 1e-4 {
            continue;
        }
        let normal = vec2(-edge.y / len, edge.x / len) * half_thickness;
        canvas.polygon([
            (p0 - normal, color),
            (p0 + normal, color),
            (p1 + normal, color),
            (p1 - normal, color),
        ]);
    }
}

fn draw_vignette(canvas: &Canvas, tex: &Texture2D, wide: f32, tall: f32, alpha_val: f32) {
    let cx = wide * 0.5;
    let cy = tall * 0.5;
    if cx <= 0. || cy <= 0. || wide - cx <= 0. || tall - cy <= 0. || alpha_val <= 0. {
        return;
    }
    let uv1 = 1. - (1. / 255.);
    let uv2 = 1. / 255.;
    let (tw, th) = (tex.width(), tex.height());
    let (u1, u2) = (uv1 * tw, uv2 * tw);
    let (v1, v2) = (uv1 * th, uv2 * th);
    let tint = Color::new(0., 0., 0., alpha_val);
    let corners = [
        (
            Rect::new(0., 0., cx, cy),
            Rect::new(u1, v2, u2 - u1, v1 - v2),
        ),
        (
            Rect::new(cx, 0., wide - cx, cy),
            Rect::new(u2, v2, u1 - u2, v1 - v2),
        ),
        (
            Rect::new(cx, cy, wide - cx, tall - cy),
            Rect::new(u2, v1, u1 - u2, v2 - v1),
        ),
        (
            Rect::new(0., cy, cx, tall - cy),
            Rect::new(u1, v1, u2 - u1, v2 - v1),
        ),
    ];
    for (dest, source) in corners {
        draw_texture_ex(
            canvas,
            tex,
            dest.x,
            dest.y,
            tint,
            DrawTextureParams {
                source: Some(source),
                dest_size: Some(dest.size()),
            },
        );
    }
}

impl WeaponHud {
    /// Draws `CHudZoom`: concentric reticle rings, horizontal dashed ticks, and the four
    /// mirrored `vgui/zoom` darkened vignette corners.
    pub fn draw_zoom(&self, inv: &Inventory, time: f64) {
        self.overlays.zoom.draw(&self.canvas, inv, time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_zoom() -> (Canvas, HudZoom) {
        let canvas = Canvas::default();
        canvas.resize(1280., 720.);
        let zoom = HudZoom {
            layout: HudZoomLayout::default(),
            vignette: Some(Texture2D::from_rgba8(64, 64, &[255; 64 * 64 * 4])),
            state: MutexCell::new(ZoomOverlayState::default()),
        };
        (canvas, zoom)
    }

    #[test]
    fn zoom_overlay_emits_nothing_when_inactive_and_draws_rings_dashes_and_vignette() {
        let (canvas, zoom) = test_zoom();
        let mut inv = Inventory::default();
        inv.suit = true;
        inv.health = 100.;

        zoom.draw(&canvas, &inv, 1.);
        assert!(canvas.drain().is_empty(), "inactive zoom emits zero quads");

        assert!(inv.start_suit_zoom(1.));
        zoom.draw(&canvas, &inv, 1.);
        assert!(canvas.drain().is_empty(), "t=0 fade-in has 0 alpha");

        // Halfway through 0.4s fade-in: alpha = 0.5, scale = 0.5.
        zoom.draw(&canvas, &inv, 1.2);
        let quads = canvas.drain();
        let vignette: Vec<_> = quads.iter().filter(|q| q.texture.is_some()).collect();
        assert_eq!(vignette.len(), 4, "4 corner vignette quads");
        assert!((vignette[0].color.a - 0.5).abs() < 1e-4);
        assert!(vignette[0].source.w < 0. && vignette[0].source.h > 0.);
        assert!(vignette[1].source.w > 0. && vignette[1].source.h > 0.);
        assert!(vignette[2].source.w > 0. && vignette[2].source.h < 0.);
        assert!(vignette[3].source.w < 0. && vignette[3].source.h < 0.);

        let ring_segments = quads.iter().filter(|q| q.vertices.is_some()).count();
        assert_eq!(
            ring_segments,
            ZOOM_CIRCLE_1_SEGMENTS + ZOOM_CIRCLE_2_SEGMENTS
        );
        let dashes = quads
            .iter()
            .filter(|q| q.texture.is_none() && q.vertices.is_none())
            .count();
        assert!(
            dashes >= 4 && dashes % 2 == 0,
            "symmetric horizontal dashes"
        );
    }

    #[test]
    fn zoom_overlay_fades_out_and_resets_without_suit_or_when_dead() {
        let (canvas, zoom) = test_zoom();
        let mut inv = Inventory::default();
        inv.suit = true;
        inv.health = 100.;

        assert!(inv.start_suit_zoom(5.));
        zoom.draw(&canvas, &inv, 5.);
        canvas.drain();
        zoom.draw(&canvas, &inv, 5.4);
        let full = canvas.drain();
        let full_vig = full.iter().find(|q| q.texture.is_some()).unwrap();
        assert!((full_vig.color.a - 1.).abs() < 1e-4);

        // Release at t=6.0 -> halfway through 0.4s fade-out alpha = 0.125.
        assert!(inv.stop_suit_zoom(6.));
        zoom.draw(&canvas, &inv, 6.);
        canvas.drain();
        zoom.draw(&canvas, &inv, 6.2);
        let mid_out = canvas.drain();
        let mid_vig = mid_out.iter().find(|q| q.texture.is_some()).unwrap();
        assert!((mid_vig.color.a - 0.125).abs() < 1e-4);

        // Past 0.4s fade-out -> stops painting.
        zoom.draw(&canvas, &inv, 6.41);
        assert!(canvas.drain().is_empty());

        // Death clears immediately.
        assert!(inv.start_suit_zoom(7.));
        zoom.draw(&canvas, &inv, 7.);
        canvas.drain();
        zoom.draw(&canvas, &inv, 7.4);
        assert!(!canvas.drain().is_empty());
        inv.health = 0.;
        zoom.draw(&canvas, &inv, 7.5);
        assert!(canvas.drain().is_empty());
    }

    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn owned_hud_zoom_loads_layout_color_and_vignette_texture() {
        let root = source_assets::install::discover().expect("installed game");
        let vfs = Vfs::mount(&root).unwrap();
        let hud = WeaponHud::load(&vfs, Canvas::default()).unwrap();
        let zoom = &hud.overlays.zoom;
        assert_eq!(zoom.layout.circle1_radius, 66.);
        assert_eq!(zoom.layout.circle2_radius, 74.);
        assert_eq!(zoom.layout.dash_gap, 16.);
        assert!(zoom.vignette.is_some(), "vgui/zoom vignette must load");
        assert!(zoom.layout.reticle_color.a > 0.);
    }
}
