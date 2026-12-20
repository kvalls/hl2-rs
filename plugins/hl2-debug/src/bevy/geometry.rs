//! Geometry in the game: `<shot>.json` beside every `screenshot` (`crate::geometry::dump`,
//! written on a thread), `debug_pick` from the last shot's camera, and the `debug_geometry`
//! mode.

use crate::geometry::{Camera, Details, Survey, dump, pick};
use glam::Vec2;
use hl2_bevy::extensions::{Context, Shot, WorldView};
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::ui_host::Console;
use std::path::PathBuf;

#[derive(Default)]
pub struct Geometry {
    /// The camera of the last screenshot, for `debug_pick`.
    last: Option<(PathBuf, Camera)>,
    /// `debug_geometry`: 0 off, 1 what is under the crosshair, 2 also the rest of the screen.
    mode: u8,
    survey: Survey,
}

impl Geometry {
    /// Writes the dump beside a shot the `screenshot` command is taking.
    pub fn screenshot(&mut self, context: &mut Context<'_>, shot: &Shot<'_>) {
        let (Some(game), Some(view)) = (context.gameplay.as_deref(), shot.camera) else {
            return;
        };
        let camera = camera(view, shot.size);
        let mut value = dump(&game.world, &camera, context.simulation.player.feet);
        value.image = shot
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        let path = shot.path.with_extension("json");
        self.last = Some((shot.path.to_path_buf(), camera));
        let write = move || {
            let text = value.to_text();
            let done = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, text));
            if let Err(error) = done {
                bevy::log::warn!("screenshot geometry {}: {error}", path.display());
            }
        };
        if let Err(error) = std::thread::Builder::new()
            .name("hl2-shot-geometry".into())
            .spawn(write)
        {
            bevy::log::warn!("screenshot geometry thread: {error}");
        }
    }

    /// `debug_pick <x> <y>`: the brush a pixel of the last shot shows.
    pub fn pick(&self, game: Option<&Gameplay>, ui: &mut Console, [x, y]: [f32; 2]) {
        let Some((path, camera)) = &self.last else {
            ui.source.log("debug_pick: take a screenshot first");
            return;
        };
        let Some(game) = game else {
            ui.source.log("debug_pick: no gameplay map");
            return;
        };
        let [w, h] = camera.size.map(|v| v as f32);
        if x >= w || y >= h {
            ui.source
                .log(format!("debug_pick: the last shot is {w} x {h}"));
            return;
        }
        ui.source.log(format!(
            "debug_pick {x} {y} on {}:",
            path.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        ));
        for line in pick(&game.world, camera, Vec2::new(x, y)) {
            ui.source.log(line);
        }
    }

    /// `debug_geometry`: outlines over the frame, from its world camera. Returns what is under
    /// the crosshair, for the panel (`OverlayPainter::draw_details`).
    pub fn draw(
        &mut self,
        game: &Gameplay,
        ui: &hl2_ui::console::Console,
        view: Option<WorldView>,
        [width, height]: [f32; 2],
    ) -> Option<Details> {
        let view = view.filter(|_| self.mode > 0)?;
        let camera = camera(view, [width as u32, height as u32]);
        let pose = |id: usize| pose(game, id);
        let (outlines, details) = self.survey.look(&game.world, &camera, &pose, self.mode);
        crate::overlay::OverlayPainter {
            canvas: &ui.canvas,
            font: ui.overlay_font(),
        }
        .draw_outlines(&outlines);
        details
    }

    /// `debug_geometry [mode]`.
    pub fn set_mode(&mut self, ui: &mut Console, mode: Option<u8>) {
        if let Some(mode) = mode {
            self.mode = mode;
        }
        ui.source.log(format!("debug_geometry {}", self.mode));
    }
}

/// Where an entity is seen; `None` while it is hidden, gone or worn by another.
pub(super) fn pose(game: &Gameplay, id: usize) -> Option<(glam::Vec3, glam::Quat)> {
    let state = game.scene.states.get(id).filter(|s| s.is_visible())?;
    let worn = (state.parent.as_ref()).is_some_and(|p| p.attachment.is_some());
    (!worn).then_some((state.origin, state.rotation))
}

pub(super) fn camera(view: WorldView, size: [u32; 2]) -> Camera {
    Camera {
        origin: view.origin,
        forward: view.forward,
        right: view.right,
        up: view.up,
        vertical_fov: view.vertical_fov,
        size,
    }
}
