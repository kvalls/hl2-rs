//! `map_ext brush` and `map_ext materials` in the game: commands resolved from the player's eye
//! on the world on screen, edits checked against the installed materials, and commands that
//! arrive while a map loads queued until it is in.

use super::Live;
use glam::Vec3;
use hl2_bevy::extensions::Context;
use hl2_bevy::gameplay::{Gameplay, WorldChange};
use hl2_bevy::simulation::Simulation;
use hl2_map_edit::command::{Outcome, View};
use hl2_map_edit::edit::Edit;
use hl2_map_edit::entity::{self, BrushEntity, Pose, Size};
use source_assets::vpk::Vfs;

/// Most materials `map_ext materials` lists.
const MATERIALS_LIMIT: usize = 40;

/// What a brush command came to.
pub(super) enum Done {
    /// Lines to print; nothing to reload.
    Report(Vec<String>),
    /// Stored: reload in place, printing this line.
    Edited(String),
}

impl Live {
    /// Runs a brush command now, or queues it while a map loads.
    pub(super) fn brush(
        &mut self,
        context: &mut Context<'_>,
        words: Vec<String>,
    ) -> Result<Done, String> {
        if context.simulation.loading {
            let line = format!(
                "map_ext brush: queued until the map is in: {}",
                words.join(" ")
            );
            self.queued.push_back(words);
            return Ok(Done::Report(vec![line]));
        }
        let game = editable(context.simulation, context.gameplay.as_deref())
            .map_err(|why| format!("map_ext brush: {why}"))?;
        let command = hl2_map_edit::command::parse(&words)?;
        let view = View {
            origin: context.simulation.eye(),
            direction: context.simulation.forward(),
            grid: self.grid,
        };
        let outcome = hl2_map_edit::command::resolve(&command, &game.world, view)
            .map_err(|e| format!("map_ext brush: {e}"))?;
        let map = game.world.name.clone();
        match outcome {
            Outcome::Spawn(spec) => spawn(context, &spec).map(Done::Report),
            Outcome::Kill(id) => kill(context, id).map(Done::Report),
            Outcome::Place(pose) => place(context, pose).map(Done::Report),
            Outcome::Size(size) => resize(context, size).map(Done::Report),
            Outcome::Report(lines) => Ok(Done::Report(lines)),
            Outcome::Grid(units) => {
                self.grid = units;
                Ok(Done::Report(vec![format!("map_ext brush: grid {units}")]))
            }
            Outcome::Edit(edit) => {
                self.check_materials(&edit)?;
                match live_edit(context, &edit) {
                    Some(change) => change.and_then(|lines| {
                        let stored = self.extensions.brush_edit_live(&map, &edit)?;
                        Ok(Done::Report([lines, vec![stored]].concat()))
                    }),
                    None => self.extensions.brush_edit(&map, &edit).map(Done::Edited),
                }
            }
        }
    }

    /// The next queued command, once no map is loading. Called every frame.
    pub(super) fn run_queued(&mut self, context: &mut Context<'_>) {
        if context.simulation.loading {
            return;
        }
        let Some(words) = self.queued.pop_front() else {
            return;
        };
        let done = self.brush(context, words);
        self.finish(context, done);
    }

    /// Refuses an edit naming a material the installation does not have.
    fn check_materials(&self, edit: &Edit) -> Result<(), String> {
        let Some(vfs) = &self.vfs else {
            return Ok(());
        };
        for material in edit.materials() {
            if !installed(vfs, material) {
                return Err(format!(
                    "map_ext brush: no material {material}; map_ext materials <part of a name> lists them"
                ));
            }
        }
        Ok(())
    }

    /// Installed materials whose name contains `pattern`.
    pub(super) fn materials(&self, pattern: &str) -> Vec<String> {
        let Some(vfs) = &self.vfs else {
            return vec!["map_ext materials: no map is mounted yet".into()];
        };
        let pattern = pattern.to_ascii_lowercase();
        let found: Vec<String> = vfs
            .list_files("materials/", ".vmt")
            .into_iter()
            .filter_map(|path| {
                let name = path.strip_prefix("materials/")?.strip_suffix(".vmt")?;
                name.contains(&pattern).then(|| name.to_owned())
            })
            .collect();
        let mut lines: Vec<String> = found.iter().take(MATERIALS_LIMIT).cloned().collect();
        match found.len() {
            0 => lines.push(format!("map_ext materials: none contain {pattern}")),
            n if n > MATERIALS_LIMIT => lines.push(format!("... {} more", n - MATERIALS_LIMIT)),
            _ => {}
        }
        lines
    }
}

fn installed(vfs: &Vfs, material: &str) -> bool {
    let path = format!("materials/{}.vmt", material.to_ascii_lowercase());
    matches!(vfs.read_prefix(&path, 1), Ok(Some(_)))
}

/// The gameplay map brush commands read and edit, or why there is none now.
fn editable<'a>(
    sim: &Simulation,
    game: Option<&'a Gameplay>,
) -> Result<&'a Gameplay, &'static str> {
    match game {
        _ if sim.background_level => Err("the menu background map is not editable"),
        None => Err("no gameplay map"),
        Some(game) => Ok(game),
    }
}

/// Creates a brush entity now: no reload, every other entity keeps its state.
fn spawn(context: &mut Context<'_>, spec: &BrushEntity) -> Result<Vec<String>, String> {
    let game = context
        .gameplay
        .as_deref_mut()
        .ok_or("map_ext brush: no gameplay map")?;
    if !loaded(&game.world, &spec.material) {
        return Err(format!(
            "map_ext brush spawn: {} is not a material this map loaded (others load later)",
            spec.material
        ));
    }
    let (model, entity) = spec.build();
    let id = game
        .insert_brush_entity(model, entity, &mut context.simulation.physics)
        .map_err(|e| format!("map_ext brush spawn: {e}"))?;
    let [a, b] = [spec.min, spec.max].map(|p| p.map(|v| v.to_string()).join(" "));
    Ok(vec![format!(
        "map_ext brush: spawned entity {id}, {a} to {b}, {}",
        spec.material
    )])
}

/// Removes a brush entity now, a spawned one or the map's.
fn kill(context: &mut Context<'_>, id: usize) -> Result<Vec<String>, String> {
    let game = context
        .gameplay
        .as_deref_mut()
        .ok_or("map_ext brush: no gameplay map")?;
    game.remove_brush_entity(id, &mut context.simulation.physics)
        .map_err(|e| format!("map_ext brush kill: {e}"))?;
    Ok(vec![format!("map_ext brush: killed entity {id}")])
}

/// Moves or turns a brush entity now, a spawned one or the map's.
fn place(context: &mut Context<'_>, pose: Pose) -> Result<Vec<String>, String> {
    let game = context
        .gameplay
        .as_deref_mut()
        .ok_or("map_ext brush: no gameplay map")?;
    let origin = pose.origin.map(Vec3::from);
    let angles = pose.angles.map(Vec3::from);
    let physics = &mut context.simulation.physics;
    game.place_brush_entity(pose.entity, origin, angles, physics)
        .map_err(|e| format!("map_ext brush: {e}"))?;
    let show = |p: [f32; 3]| p.map(|v| v.to_string()).join(" ");
    let moved = pose.origin.map(|p| format!(" to {}", show(p)));
    let turned = pose.angles.map(|a| format!(" turned to {}", show(a)));
    Ok(vec![format!(
        "map_ext brush: entity {}{}{}",
        pose.entity,
        moved.unwrap_or_default(),
        turned.unwrap_or_default()
    )])
}

/// Resizes a placed brush entity now, to bounds about its own origin.
fn resize(context: &mut Context<'_>, size: Size) -> Result<Vec<String>, String> {
    let game = context
        .gameplay
        .as_deref_mut()
        .ok_or("map_ext brush: no gameplay map")?;
    let physics = &mut context.simulation.physics;
    game.reshape_brush_entity(size.entity, physics, |model| {
        entity::resized(model, size.min, size.max)
    })
    .map_err(|e| format!("map_ext brush size: {e}"))?;
    let [a, b] = [size.min, size.max].map(|p| p.map(|v| v.to_string()).join(" "));
    Ok(vec![format!(
        "map_ext brush: entity {} sized {a} to {b} about its origin",
        size.entity
    )])
}

/// A material some face of the map's draws, so its textures are on the GPU.
fn loaded(world: &modkit_core::World, material: &str) -> bool {
    let models = world.brush_models.iter().flat_map(|m| &m.surfaces);
    world
        .surfaces
        .iter()
        .chain(models)
        .any(|s| s.material.eq_ignore_ascii_case(material))
}

/// Applies an edit the live map takes without a reload (`hl2_map_edit::edit::apply_live`),
/// the same way the next load will from the stored file; `None` for edits that need a reload.
fn live_edit(context: &mut Context<'_>, edit: &Edit) -> Option<Result<Vec<String>, String>> {
    if !hl2_map_edit::edit::takes_live(edit) {
        return None;
    }
    let game = context.gameplay.as_deref_mut()?;
    let physics = &mut context.simulation.physics;
    let applied = game.edit_world(physics, |world| {
        let change = hl2_map_edit::edit::apply_live(world, edit);
        let change = change.unwrap_or_else(|| Err("not a live edit".into()))?;
        Ok::<_, String>(WorldChange {
            removed_brushes: change.removed,
            surfaces: change.surfaces,
        })
    });
    let report = |change: WorldChange| {
        let brushes: Vec<_> = change
            .removed_brushes
            .iter()
            .map(usize::to_string)
            .collect();
        let surfaces = change.surfaces.len();
        let brushes = brushes.join(" ");
        vec![format!(
            "map_ext brush: removed brush {brushes} live ({surfaces} surfaces changed)"
        )]
    };
    Some(
        applied
            .map(report)
            .map_err(|e| format!("map_ext brush: {e}")),
    )
}
