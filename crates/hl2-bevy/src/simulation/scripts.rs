//! Console script effects: an `exec` read and the effects of delayed remote commands.
use super::Simulation;
use crate::gameplay::Gameplay;
use crate::ui_host::Console;
use hl2_ui::console::Effect;

/// Starts reading an `exec`'d file off the frame thread (`ui_system` delivers it).
pub(super) fn exec(ui: &mut Console, path: String) {
    ui.pending_exec = Some(crate::exec_script::start(path, ui.exec_vfs.clone()));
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
