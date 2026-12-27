//! Geometry in the game: `<shot>.json` beside every `screenshot` (`crate::geometry::dump`,
//! written on a thread), `debug_pick` from the last shot's camera, and the `debug_geometry`
//! mode.

use crate::geometry::movement::{Ink, Mover, Scene};
use crate::geometry::{Camera, Details, Survey, dump, pick};
use glam::Vec2;
use hl2_bevy::extensions::{Context, Shot, WorldView};
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::ui_host::Console;
use hl2_map_edit::geometry::Aabb;
use hl2_simulation::physics::{Physics, hitboxes::NpcBoxes};
use std::path::PathBuf;

/// The mode that shows what NPCs move by.
const MOVEMENT: u8 = 3;
/// What ended an NPC's move is shown this long, in seconds: a blocked walk tries again within it.
const STOP_SHOWN: f64 = 2.;

#[derive(Default)]
pub struct Geometry {
    /// The camera of the last screenshot, for `debug_pick`.
    last: Option<(PathBuf, Camera)>,
    /// `debug_geometry`: 0 off, 1 what is under the crosshair, 2 also the rest of the screen,
    /// 3 instead what NPCs move by.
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
        let mut value = dump(&game.world, &camera, context.simulation.feet());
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
        (game, physics): (&Gameplay, &Physics),
        ui: &hl2_ui::console::Console,
        view: Option<WorldView>,
        [width, height]: [f32; 2],
    ) -> Option<Details> {
        let view = view.filter(|_| self.mode > 0)?;
        let camera = camera(view, [width as u32, height as u32]);
        let pose = |id: usize| pose(game, id);
        let boxes = physics.npc_boxes();
        let movers = match self.mode {
            MOVEMENT => movers(game, physics, &boxes),
            _ => Vec::new(),
        };
        self.survey.set_npcs(boxes);
        let (outlines, details) = self.survey.look(&game.world, &camera, &pose, self.mode);
        let painter = crate::painter(ui);
        // First, so that a brush under the crosshair keeps the colour of an NPC's contact.
        painter.draw_outlines(&outlines);
        if self.mode == MOVEMENT {
            let scene = Scene {
                world: &game.world,
                network: game.npcs.network(),
                link_state: &|link| game.npcs.link_state(link),
                movers: &movers,
                pose: &|id| solid_pose(game, id),
                clear: &|from, to| !physics.sight_blocked(from, to, &[]),
            };
            let (lines, labels) = self.survey.movement(&scene, &camera);
            painter.draw_movement(lines, labels);
        }
        details
    }

    /// `debug_geometry <mode>`.
    pub fn set_mode(&mut self, mode: u8) {
        self.mode = mode;
    }
}

/// The NPCs with a collider, as they move, with what each is in contact with.
fn movers(game: &Gameplay, physics: &Physics, boxes: &[NpcBoxes]) -> Vec<Mover> {
    let mover = |npc: &NpcBoxes| {
        let id = npc.entity;
        // One that walks is traced with its own hull; the others move the box physics has.
        let walks = (game.npcs.actor_hull(id)).zip(game.scene.states.get(id));
        let bounds = walks.map_or((npc.mins, npc.maxs), |(hull, state)| {
            (state.origin + hull.mins, state.origin + hull.maxs)
        });
        let stop = physics.npc_stop(id, physics.time - STOP_SHOWN);
        let footing = walks.and_then(|(hull, s)| physics.npc_footing(id, s.origin, hull));
        let mut contacts: Vec<_> = stop.map(|s| (Ink::Stopped, s.solid)).into_iter().collect();
        contacts.extend(physics.npc_touching(id).map(|solid| (Ink::Touching, solid)));
        contacts.extend(footing.map(|solid| (Ink::Footing, solid)));
        Mover {
            bounds: Aabb {
                min: bounds.0,
                max: bounds.1,
            },
            contacts,
        }
    };
    boxes.iter().map(mover).collect()
}

/// Where an entity stands in the way, drawn or not.
fn solid_pose(game: &Gameplay, id: usize) -> Option<(glam::Vec3, glam::Quat)> {
    let state = game.scene.states.get(id).filter(|s| !s.killed)?;
    Some((state.origin, state.rotation))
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
