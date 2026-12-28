//! The plaque over the picture a level change leaves standing (SDK client/vgui_loadingdiscpanel.cpp
//! CLoadingDiscPanel): `resource/loadingdiscpanel.res`, centred in the view.
use super::super::{
    font::{HudFont, PreparedText},
    scheme::number,
    WeaponHud,
};
use crate::gameui::localize::Localization;
use glam::{vec2, Vec2};
use source_assets::keyvalues::{self, Entry};
use source_assets::vpk::Vfs;
use source_ui::canvas::{Color, Rect, WHITE};

/// PaintBackground's colour.
const BACKGROUND: Color = Color::from_rgba(0, 0, 0, 128);

pub(in crate::hud) struct LoadingDisc {
    /// In 480-line units.
    size: Vec2,
    label: String,
    text: PreparedText,
}

impl LoadingDisc {
    pub(super) fn load(vfs: &Vfs, font: HudFont, loc: &Localization) -> Self {
        let file = (vfs.read("resource/loadingdiscpanel.res").ok().flatten())
            .and_then(|data| keyvalues::parse_resource(&data).ok())
            .and_then(|roots| roots.into_iter().next());
        let entry = |name: &str| file.as_ref().and_then(|root| root.get(name));
        let size = |key, fallback| {
            entry("CLoadingDiscPanel").map_or(fallback, |panel| number(panel, key, fallback))
        };
        let token = (entry("LoadingLabel").and_then(|label| label.get("labeltext")))
            .and_then(Entry::text)
            .unwrap_or("#GameUI_LoadingGame");
        let label = loc.text(token);
        Self {
            size: vec2(size("wide", 84.), size("tall", 32.)),
            text: PreparedText::new(font, &[&label]),
            label,
        }
    }
}

/// A panel of `size` (480-line units) in the middle of `view`.
fn centred(size: Vec2, view: Vec2) -> Rect {
    let size = (size * crate::proportional::scale(view)).round();
    let at = ((view - size) * 0.5).floor();
    Rect::new(at.x, at.y, size.x, size.y)
}

impl WeaponHud {
    /// The LOADING plaque of a level change.
    pub fn draw_loading_disc(&self) {
        let disc = &self.overlays.loading;
        let panel = centred(disc.size, self.canvas_size());
        self.rounded_box(panel, BACKGROUND);
        let text = vec2(self.labels.width(&disc.label), self.labels.gdi_height());
        let at = vec2(panel.x, panel.y) + (vec2(panel.w, panel.h) - text) * 0.5;
        disc.text.draw(0, at.round(), WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plaque_stands_in_the_middle_as_large_as_in_retail() {
        // The box of a retail picture at 1920x1080.
        let panel = centred(vec2(84., 32.), vec2(1920., 1080.));
        assert_eq!(
            (panel.x, panel.y, panel.w, panel.h),
            (865., 504., 189., 72.)
        );
    }

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn the_installed_plaque_has_the_games_own_word() {
        let root = source_assets::install::discover().expect("owned install");
        let vfs = Vfs::mount(&root).expect("mount");
        let canvas = source_ui::canvas::Canvas::default();
        canvas.resize(1920., 1080.);
        let hud = WeaponHud::load(&vfs, canvas.clone()).expect("HUD");
        assert_eq!(hud.overlays.loading.size, vec2(84., 32.));
        assert_eq!(hud.overlays.loading.label, "LOADING");
        canvas.drain();
        hud.draw_loading_disc();
        assert!(canvas.drain().len() > "LOADING".len());
    }
}
