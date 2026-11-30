//! Console script effects: an `exec` read and the effects of delayed remote commands.
use super::Simulation;
use crate::gameplay::Gameplay;
use crate::ui_host::Console;
use hl2_ui::console::Effect;

/// `give <classname>` (CBasePlayer::GiveNamedItem): an owned weapon is not given again; a
/// weapon still loading arrives when its assets are in; items follow their touch rules, so one
/// the player does not need is simply not taken.
pub(super) fn give(ui: &mut Console, game: &mut Gameplay, class: &str) {
    if game.weapons.contains_key(class) {
        if game.inventory.owned.contains_key(class) {
            return;
        }
        if game.precached_weapons.contains(class) {
            game.inventory.give(class, &game.weapons, game.scene.time);
        } else {
            game.weapon_requests
                .push(crate::runtime_weapons::PendingWeaponGrant {
                    weapon_id: class.to_owned(),
                    give: true,
                    equip: true,
                    refill_ammo: false,
                    priority: true,
                    attachments: Vec::new(),
                });
        }
        return;
    }
    if game.inventory.take_item(class, &game.weapons).is_none() {
        ui.source.log(format!(
            "give: {class} is not a weapon or item the player can carry"
        ));
    }
}

/// Starts reading an `exec`'d file off the frame thread (`ui_system` delivers it).
pub(super) fn exec(ui: &mut Console, path: String) {
    ui.pending_exec = Some(crate::exec_script::start(
        path,
        ui.source.extensions.script_folders.clone(),
        ui.exec_vfs.clone(),
    ));
}

impl Simulation {
    /// A delayed remote command's effect, handled with the remote origin in scope so handlers
    /// that refuse remote callers (`agent_rcon`) still do.
    pub(super) fn remote_effect(&mut self, ui: &mut Console, game: &mut Gameplay, effect: Effect) {
        let outer = std::mem::replace(&mut ui.source.remote.from_rcon, true);
        self.console_effects(ui, game, vec![effect]);
        ui.source.remote.from_rcon = outer;
        if !outer {
            ui.source.flush_remote_snapshot();
        }
    }
}
