use super::State;
use hl2_bevy::extensions::Context;
const OVERLAY_GAP: f32 = 5.;
impl State {
    pub(super) fn draw(
        &mut self,
        context: &mut Context<'_>,
        hud: &mut hl2_bevy::canvas_renderer::Hud,
        status: &hl2_bevy::Status,
    ) {
        self.adopt_finished_usable();
        self.adopt_finished_props();
        let (Some(game), Some(ui)) = (
            context.gameplay.as_deref_mut(),
            context.console.as_deref_mut(),
        ) else {
            return;
        };
        self.keep_one_panel(ui);
        let sim = &*context.simulation;
        let (width, height) = (hud.source.canvas.width(), hud.source.canvas.height());
        self.developer = Default::default();
        self.profiling_lines.clear();
        if self.dev_overlay > 0 {
            if self.dev_overlay == crate::overlay::HINTS {
                self.profiling_lines = profiling_rows(hud.profiling());
            }
            let (triangles, materials, textures) = status.geometry_statistics();
            let feet = sim.feet();
            let (yaw, pitch) = sim.view_angles();
            let frame = crate::overlay::DeveloperFrame {
                map: &game.world.name,
                triangles,
                textures,
                entities: game.world.entities.len(),
                flying: sim.flying(),
                fps: hud.frame_statistics().0,
                friendly_fire: game.scene.player_hurts_friendlies,
                feet: feet.to_array(),
                angles: [-pitch.to_degrees(), yaw.to_degrees()],
                frame_ms: hud.frame_statistics().1,
                materials,
                colliders: sim.physics.colliders.len(),
                bodies: sim.physics.bodies.len(),
            };
            self.developer = match self.dev_overlay {
                crate::overlay::HINTS => frame.with_hints(&ui.source.config),
                _ => frame.minimal(),
            };
        }
        // Overlays stack down from the top in the order F1, live console, viewmodel tweak, F4
        // (never with the console); hidden ones leave no gap.
        {
            let stack_top = draw_debug_overlays(self, ui, sim, width, height);
            self.overlay_bottom = stack_top;
            // F4 NPC spawn panel (ours, outside the hl2-ui menus).
            self.panel_switches = Some((game.ai.enabled, game.ai.ignore_player));
            refresh_loading_status(&mut self.loading_status, game.spawn_log.len());
            let panel = self
                .overlay
                .open
                .then(|| self.overlay.panel(game.ai.enabled, game.ai.ignore_player));
            let font = crate::spawn_panel::PanelFont::of(&crate::painter(&ui.source));
            let hits = if let (Some(font), Some(panel)) = (&font, &panel) {
                let message = footer_message(&mut self.loading_status, &game.spawn_log);
                font.draw(&hud.source.canvas, panel, message, stack_top)
            } else {
                vec![]
            };
            self.hits = hits;
            self.rows = font
                .as_ref()
                .map_or(0, |font| font.rows_fit(stack_top, self.geometry_top));
        }
        // Last, so its popups lie over the panels below it.
        draw_live_console(ui);
    }
    /// The F4 panel and the console close each other: the one opened last stays.
    pub(super) fn keep_one_panel(&mut self, ui: &mut hl2_bevy::ui_host::Console) {
        let shown = ui.source.console_shown();
        if shown && self.overlay.open {
            if self.console_was_shown {
                ui.source.close_live_console();
            } else {
                self.overlay.key(crate::spawn::OverlayKey::Toggle);
            }
        }
        self.console_was_shown = ui.source.console_shown();
    }
    /// `debug_geometry`: outlines and their panel, under the menus and the console.
    pub(super) fn draw_geometry(
        &mut self,
        context: &mut Context<'_>,
        hud: &hl2_bevy::canvas_renderer::Hud,
    ) {
        let (Some(game), Some(ui)) = (context.gameplay.as_deref(), context.console.as_deref_mut())
        else {
            return;
        };
        let (width, height) = (hud.source.canvas.width(), hud.source.canvas.height());
        let view = hud.world_view();
        let details = {
            let world = (game, &context.simulation.physics);
            self.geometry.draw(world, &ui.source, view, [width, height])
        };
        self.geometry_top = details.map_or(height, |d| draw_details(self, ui, &d, height));
    }
}
pub(super) fn refresh_loading_status(
    loading_status: &mut Option<(usize, String)>,
    spawn_log_len: usize,
) {
    if loading_status
        .as_ref()
        .is_some_and(|(len, _)| *len != spawn_log_len)
    {
        *loading_status = None;
    }
}
pub(super) fn footer_message<'a>(
    loading_status: &'a mut Option<(usize, String)>,
    spawn_log: &'a [serde_json::Value],
) -> Option<&'a str> {
    refresh_loading_status(loading_status, spawn_log.len());
    loading_status
        .as_ref()
        .map(|(_, msg)| msg.as_str())
        .or_else(|| spawn_log.last().and_then(|entry| entry["message"].as_str()))
}
/// F1 header rows from the host's profiler status; none when no profiler runs.
fn profiling_rows(
    snapshot: Option<hl2_bevy::performance::status::ProfilingSnapshot>,
) -> Vec<String> {
    use crate::overlay::{ProfilerState, StageProfiler, TraceProfiler};
    use hl2_bevy::performance::status::RecorderState;
    let Some(snapshot) = snapshot else {
        return vec![];
    };
    let state = |state| match state {
        RecorderState::Idle => ProfilerState::Idle,
        RecorderState::Recording => ProfilerState::Profiling,
        RecorderState::Finished => ProfilerState::Finished,
    };
    crate::overlay::profiling_lines(
        snapshot.stages.map(|s| StageProfiler {
            state: state(s.state),
            elapsed: s.elapsed,
            frames: s.frames,
        }),
        snapshot.trace.map(|t| TraceProfiler {
            state: state(t.state),
            elapsed: t.elapsed,
            bytes: t.bytes,
        }),
    )
}
/// The geometry panel stacks up from the bottom edge, above the F1 footer when the last frame
/// showed that (it is drawn later, over the menus).
/// Returns where it starts.
fn draw_details(
    state: &State,
    ui: &hl2_bevy::ui_host::Console,
    details: &crate::geometry::Details,
    height: f32,
) -> f32 {
    let painter = crate::painter(&ui.source);
    let bottom = match painter.footer_height(&state.developer) {
        0. => height,
        footer => height - footer - OVERLAY_GAP,
    };
    painter.draw_details(details, bottom)
}
fn draw_debug_overlays(
    state: &State,
    ui: &mut hl2_bevy::ui_host::Console,
    _sim: &hl2_bevy::simulation::Simulation,

    width: f32,
    height: f32,
) -> f32 {
    let mut stack_top = 0.;
    if !state.developer.header.is_empty() {
        stack_top = crate::painter(&ui.source).draw_debug(&state.developer, &state.profiling_lines)
            + OVERLAY_GAP;
    }
    ui.source.place_live_console(stack_top);
    if ui.source.live_console_visible() {
        stack_top += ui.source.live_console_bounds().h + OVERLAY_GAP;
    }
    let painter = crate::painter(&ui.source);
    if state.viewmodel_debug.enabled
        && let Some(profile) = state.viewmodel_debug.profile
    {
        let value = state.viewmodel_debug.framing;
        let lines = vec![
            format!("aspect_ratio: {}", profile),
            format!("weapon: {}", state.viewmodel_debug.weapon),
            format!("fov_offset: {:.2}    [ ]", value.fov_offset),
            format!("offset.x: {:.2}    ,/.", value.offset[0]),
            format!("offset.y: {:.2}    L/R", value.offset[1]),
            format!("offset.z: {:.2}    U/D", value.offset[2]),
            "Shift = 1.0  Alt = 0.01    hold to repeat    0: reset".to_owned(),
        ];
        stack_top = painter.draw_viewmodel_debug(&lines, stack_top) + OVERLAY_GAP;
    }
    if state.background_debug.enabled {
        let aspect = width / height.max(1.);
        let lines = state.background_debug.lines(
            hl2_bevy::camera::background_fov(
                aspect,
                crate::standard_background::forced(&ui.source.config.video),
            )
            .to_degrees(),
            crate::standard_background::forced(&ui.source.config.video),
        );
        stack_top = painter.draw_background_debug(&lines, stack_top) + OVERLAY_GAP;
    }
    stack_top
}
/// The console over the game, in the colors of the other overlays.
fn draw_live_console(ui: &hl2_bevy::ui_host::Console) {
    if ui.source.live_console_visible() {
        let look = hl2_ui::console::LiveLook {
            backing: crate::overlay::PANEL_BACKING,
            popup: crate::overlay::POPUP_BACKING,
            highlight: crate::overlay::PANEL_CURSOR,
        };
        ui.source.draw_live_console(ui.source.clock(), look);
    }
}
