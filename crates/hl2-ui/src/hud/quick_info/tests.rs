use crate::{config::HudAspect, hud::WeaponHud};
use glam::vec2;
use hl2_simulation::gameplay::Inventory;
use source_assets::vpk::Vfs;
use source_ui::canvas::{Canvas, Quad, Rect};

fn bounds(quads: &[Quad]) -> Rect {
    let left = quads
        .iter()
        .map(|q| q.destination.x)
        .fold(f32::INFINITY, f32::min);
    let top = quads
        .iter()
        .map(|q| q.destination.y)
        .fold(f32::INFINITY, f32::min);
    let right = quads
        .iter()
        .map(|q| q.destination.x + q.destination.w)
        .fold(f32::NEG_INFINITY, f32::max);
    let bottom = quads
        .iter()
        .map(|q| q.destination.y + q.destination.h)
        .fold(f32::NEG_INFINITY, f32::max);
    Rect::new(left, top, right - left, bottom - top)
}

#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn owned_quickinfo_arcs_center_on_crosshair_across_layouts_and_states() {
    let root = source_assets::install::discover().expect("installed game");
    let vfs = Vfs::mount(&root).unwrap();
    let canvas = Canvas::default();
    let mut hud = WeaponHud::load(&vfs, canvas.clone()).unwrap();
    let weapons = hl2_simulation::gameplay::definitions(&vfs).unwrap();
    let mut inv = Inventory::default();
    inv.give("weapon_smg1", &weapons, 0.);
    inv.active = "weapon_smg1".into();
    for viewport in [
        vec2(640., 480.),
        vec2(1280., 720.),
        vec2(1920., 1080.),
        vec2(1281., 721.),
        vec2(3440., 1440.),
        vec2(720., 1280.),
    ] {
        for aspect in [
            HudAspect::Fit,
            HudAspect::Normal,
            HudAspect::Wide16x9,
            HudAspect::Wide16x10,
        ] {
            canvas.resize(viewport.x, viewport.y);
            hud.aspect = aspect;
            hud.draw_crosshair(&inv);
            let crosshair = canvas.drain();
            let crosshair_center = bounds(&crosshair).center();
            assert!(
                (crosshair_center.y - viewport.y * 0.5).abs() <= 1.,
                "weapon crosshair must center on the view: {crosshair_center:?}"
            );
            assert!(
                (crosshair_center.x - viewport.x * 0.5).abs() <= 1.,
                "weapon crosshair must center horizontally: {crosshair_center:?}"
            );
            for (health, clip) in [(100., 45), (50., 23), (10., 2)] {
                inv.health = health;
                inv.owned.insert(inv.active.clone(), clip);
                *hud.quick_info.state.borrow_mut() = Default::default();
                let _frame = hud.framed();
                hud.quick_info.draw(&inv, &weapons, 0.2);
                let quads = canvas.drain();
                let arc_quads = &quads[1..];
                assert!(arc_quads.len() >= 2, "both arcs must draw");
                let arcs = bounds(arc_quads);
                // Measured owned retail captures: 720p approx 55x42, 1080p 85x63.
                // Fontdue antialias fringes can extend the bitmap by up to two pixels.
                for (size, retail) in [
                    (vec2(1280., 720.), vec2(55., 42.)),
                    (vec2(1920., 1080.), vec2(85., 63.)),
                ] {
                    if viewport == size {
                        assert!(
                            (arcs.w - retail.x).abs() <= 2.,
                            "retail arc width: {arcs:?}"
                        );
                        assert!(
                            (arcs.h - retail.y).abs() <= 1.,
                            "retail arc height: {arcs:?}"
                        );
                    }
                }
                assert!(
                    (arcs.center().x - viewport.x * 0.5).abs() < 0.01,
                    "horizontal arc center: {viewport:?} {aspect:?}: {arcs:?}"
                );
                // Both follow CHudCrosshair::GetDrawPosition, but the crosshair rounds it
                // (`(int)(y + 0.5f)`) and quick info truncates it (`(int)fY`), so at an odd
                // height they sit a pixel apart, plus half a pixel of the glyph's odd bitmap.
                assert!(
                    (arcs.center().y - crosshair_center.y).abs() <= 1.5,
                    "arc and weapon crosshair must align: {viewport:?} {aspect:?} health={health} clip={clip}: arcs {arcs:?} crosshair {crosshair_center:?}"
                );
                for right in [false, true] {
                    let side: Vec<_> = arc_quads
                        .iter()
                        .filter(|q| (q.destination.x > viewport.x * 0.5) == right)
                        .cloned()
                        .collect();
                    let rect = bounds(&side);
                    assert!((rect.center().y - viewport.y * 0.5).abs() <= 0.5);
                    if side.len() == 2 {
                        assert_eq!(
                            side[0].destination.y + side[0].destination.h,
                            side[1].destination.y,
                            "progress pieces must meet without a gap or overlap"
                        );
                    }
                    assert!(side.iter().all(|q| q.additive));
                }
                assert!(
                    (arcs.center().y - viewport.y * 0.5).abs() <= 0.5,
                    "{viewport:?} {aspect:?} health={health} clip={clip}: {arcs:?}"
                );
                assert!(arcs.x < viewport.x * 0.5 && arcs.x + arcs.w > viewport.x * 0.5);
            }
        }
    }
}

#[test]
fn quickinfo_dims_after_one_second_and_brightens_after_activity() {
    let mut state = super::QuickInfoState::default();
    state.observe(100, 18, 18, 0., false);
    state.observe(100, 18, 18, 1., false);
    assert!(!state.dimmed);
    state.observe(100, 18, 18, 1.1, false);
    state.observe(100, 18, 18, 2.1, false);
    assert!((state.alpha - 159.5).abs() < 0.001);
    state.observe(100, 18, 18, 3.1, false);
    assert_eq!(state.alpha, 64.);
    state.observe(100, 17, 18, 3.2, false);
    state.observe(100, 17, 18, 3.3, false);
    assert!(!state.dimmed);
    state.observe(100, 17, 18, 3.8, false);
    assert_eq!(state.alpha, 255.);
}

#[test]
fn quickinfo_warns_at_twenty_five_health_and_quarter_of_clip() {
    let mut state = super::QuickInfoState::default();
    state.observe(26, 5, 18, 0., false);
    assert!(!state.warn_health && !state.warn_ammo);
    state.observe(25, 4, 18, 0.1, false);
    assert!(state.warn_health && state.warn_ammo);
    assert_eq!(state.health_warning, 255.);
    state.observe(100, 1, 1, 0.2, false);
    assert!(!state.warn_health && !state.warn_ammo);
    state.observe(100, -1, -1, 0.3, false);
    assert!(!state.warn_ammo);
}

#[test]
fn quickinfo_audio_emits_once_per_warning_latch_and_drain_removes_events() {
    let mut state = super::QuickInfoState::default();
    state.observe(26, 5, 18, 0., false);
    assert!(state.drain_sounds().is_empty());
    state.observe(25, 4, 18, 0.1, false);
    assert_eq!(
        state.drain_sounds(),
        ["HUDQuickInfo.LowHealth", "HUDQuickInfo.LowAmmo"]
    );
    assert!(state.drain_sounds().is_empty());
    state.observe(24, 3, 18, 0.2, false);
    state.observe(10, 0, 18, 1.2, false);
    assert!(state.drain_sounds().is_empty());
    state.observe(26, 5, 18, 1.3, false);
    state.observe(25, 4, 18, 1.4, false);
    assert_eq!(
        state.drain_sounds(),
        ["HUDQuickInfo.LowHealth", "HUDQuickInfo.LowAmmo"]
    );
}

#[test]
fn changing_weapons_with_the_same_clip_count_does_not_recheck_quickinfo_warning() {
    let mut state = super::QuickInfoState::default();
    state.observe(100, 5, 18, 0., false);
    state.observe(100, 5, 45, 0.1, false);
    // Retail compares Clip1 to m_lastAmmo before computing the new maximum's fraction.
    assert!(!state.warn_ammo && state.drain_sounds().is_empty());
    state.observe(100, 4, 45, 0.2, false);
    assert_eq!(state.drain_sounds(), ["HUDQuickInfo.LowAmmo"]);
}

#[test]
fn quickinfo_fades_out_while_zoomed_and_restores_on_exit() {
    let mut state = super::QuickInfoState::default();
    state.observe(100, 18, 18, 0., false);
    state.observe(100, 18, 18, 1., true);
    state.observe(100, 18, 18, 1.125, true);
    assert!((state.alpha - 127.5).abs() < 0.01);
    state.observe(100, 18, 18, 1.25, true);
    assert_eq!(state.alpha, 0.);
    // Staying zoomed past 1s keeps alpha at 0 rather than running idle dim.
    state.observe(100, 18, 18, 3., true);
    assert_eq!(state.alpha, 0.);
    // Unzooming restores alpha to 255 over 0.5s.
    state.observe(100, 18, 18, 3., false);
    state.observe(100, 18, 18, 3.25, false);
    assert!((state.alpha - 127.5).abs() < 0.01);
    state.observe(100, 18, 18, 3.5, false);
    assert_eq!(state.alpha, 255.);
}
