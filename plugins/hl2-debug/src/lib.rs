//! Optional hl2-debug extension; portable policy and separately enabled Bevy integration.
pub mod agent;
#[cfg(feature = "bevy")]
pub mod bevy;
mod chat_mode;
pub mod commands;
pub mod console_editing;
pub mod geometry;
pub mod messages;
pub mod objectives;
pub mod overlay;
pub mod perf_record;
pub mod spawn;
pub mod spawn_panel;
pub mod standard_background;
pub mod viewmodel;
/// Additional default bindings installed only by the debug feature.
/// `debug_quit` exits at once.
pub const DEFAULT_BINDINGS: &[(&str, &str)] = &[("loadout", "F3"), ("debug_quit", "F10")];

/// Earlier builds saved a `push` binding (a G-key prop shove) that no longer exists.
fn drop_retired_bindings(console: &mut hl2_ui::console::Console) {
    console.config.keys.remove("push");
}

pub fn register(extensions: &mut hl2_ui::extensions::Extensions) -> Result<(), String> {
    extensions.localization.extend([
        ("HL2RS_AgentThinking", "Thinking..."),
        ("HL2RS_AgentWaiting", "Still waiting for a reply..."),
        (
            "HL2RS_AgentRconLocal",
            "Run agent_rcon in the local developer console.",
        ),
        ("HL2RS_AgentRconReady", "Agent session ready on"),
        ("HL2RS_AgentRconFailed", "Could not enable agent session"),
        ("HL2RS_Console_ReverseSearch", "reverse-i-search"),
    ]);
    extensions
        .localization
        .extend(objectives::hud_text::PLACEHOLDERS.iter().copied());
    extensions.commands(&commands::specs::<hl2_ui::console::Console>())?;
    extensions.commands(&[
        objectives::command::spec::<hl2_ui::console::Console>(),
        perf_record::spec::<hl2_ui::console::Console>(),
        messages::spec::<hl2_ui::console::Console>(),
    ])?;
    chat_mode::install(extensions)?;
    extensions.select_standard_background(standard_background::forced)?;
    extensions.select_console_input(
        "hl2-debug",
        console_editing::handle,
        Some(console_editing::CONSOLE_REVERSE_SEARCH),
    )?;
    extensions.bindings.extend_from_slice(DEFAULT_BINDINGS);
    extensions.initialize.push(drop_retired_bindings);
    // `exec` and `objectives load` find scenario files (such as `cfg/manhack_trilogy.json`) beside the launch folder.
    extensions.script_folders.push(".".into());
    // The session watcher sets the agent status on every message: not worth a log line each.
    // A message prints its own line.
    extensions
        .quiet_remote
        .extend(["agent_status", "say_as", messages::COMMAND]);
    Ok(())
}
pub fn painter(console: &hl2_ui::console::Console) -> overlay::OverlayPainter<'_> {
    overlay::OverlayPainter {
        canvas: &console.canvas,
        font: console.overlay_font(),
    }
}

#[cfg(test)]
mod ui_tests;
