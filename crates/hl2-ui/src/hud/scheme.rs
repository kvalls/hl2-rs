//! Scheme-entry readers shared by the HUD panels (numbers and colors from
//! the installed clientscheme/HudLayout entries).
use super::PanelLayout;
use anyhow::Context;
use hl2_simulation::gameplay::Weapon;
use source_assets::keyvalues::Entry;
use source_ui::canvas::Color;

pub(super) fn number(entry: &Entry, key: &str, fallback: f32) -> f32 {
    entry
        .get(key)
        .and_then(Entry::text)
        .and_then(|s| s.parse().ok())
        .unwrap_or(fallback)
}

pub(super) fn rgba(value: &str) -> Option<Color> {
    let components = value
        .split_whitespace()
        .map(str::parse::<u8>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .ok()?;
    (components.len() == 4)
        .then(|| Color::from_rgba(components[0], components[1], components[2], components[3]))
}

pub(super) fn color(settings: &Entry, name: &str, fallback: Color) -> Color {
    settings
        .get(name)
        .and_then(Entry::text)
        .and_then(rgba)
        .unwrap_or(fallback)
}

pub(super) fn alpha(mut color: Color, amount: f32) -> Color {
    color.a *= amount;
    color
}

/// The HudAmmoSecondary panel layout (required).
pub(super) fn secondary_panel(layout: &Entry) -> anyhow::Result<PanelLayout> {
    Ok(PanelLayout::read(
        layout
            .get("HudAmmoSecondary")
            .context("Secondary ammo HUD layout missing")?,
    ))
}

pub(super) fn uses_secondary_ammo(weapon: &Weapon) -> bool {
    !weapon.secondary_ammo_type.is_empty()
        && !weapon.secondary_ammo_type.eq_ignore_ascii_case("none")
}
