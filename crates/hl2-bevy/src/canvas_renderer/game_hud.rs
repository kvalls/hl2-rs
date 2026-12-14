//! Gameplay HUD presentation, after the flashlight has updated for the frame.
use super::Hud;
use crate::{gameplay::Gameplay, ui_host::Console};

pub(super) fn draw(hud: &Hud, game: &Gameplay, ui: &Console) {
    hud.source
        .set_poisoned(game.player_damage.hud_poisoned(&game.inventory));
    let hint = game.scene.intro.key_hint.as_ref();
    hud.source.set_key_hint(hint, &ui.source.config.keys);
    let scene = &game.scene;
    let camera =
        scene.view_control.active().is_some() || scene.commentary.view_control_override().is_some();
    if !ui.source.paused() && !camera {
        hud.source.draw_zoom(&game.inventory, game.scene.time);
    }
    hud.source.draw_status(
        &game.inventory,
        &game.weapons,
        &game.selection,
        game.scene.time,
    );
    hud.source.draw_selection(
        &game.selection,
        &game.inventory,
        &game.weapons,
        game.scene.time,
    );
    if !ui.source.paused() {
        // CHudCrosshair::ShouldDraw: only while the player is the view entity (a
        // point_viewcontrol or a commentary node's view position takes it).
        if !camera {
            hud.source.draw_crosshair(&game.inventory);
        }
        if game.scene.commentary.enabled {
            hud.source.draw_commentary(
                game.scene.commentary.active_overlay().as_ref(),
                ui.source.config.audio.captions != hl2_ui::config::Captions::None,
                game.scene.time,
            );
        }
    }
    hud.source.draw_power(
        &game.inventory,
        game.scene.flashlight.state(),
        game.scene.time,
    );
    hud.source.draw_history(
        &game.inventory,
        &game.weapons,
        game.scene.time,
        ui.source.hud_drawhistory_time,
    );
}
