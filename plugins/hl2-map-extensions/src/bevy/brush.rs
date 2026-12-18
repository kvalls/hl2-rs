//! `map_ext brush` and `map_ext materials` in the game: commands resolved from the player's eye
//! on the world on screen, edits checked against the installed materials, and commands that
//! arrive while a map loads queued until it is in.

use super::Live;
use hl2_bevy::extensions::Context;
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use hl2_map_edit::command::{Outcome, View};
use hl2_map_edit::edit::Edit;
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
        match outcome {
            Outcome::Report(lines) => Ok(Done::Report(lines)),
            Outcome::Grid(units) => {
                self.grid = units;
                Ok(Done::Report(vec![format!("map_ext brush: grid {units}")]))
            }
            Outcome::Edit(edit) => {
                self.check_materials(&edit)?;
                self.extensions
                    .brush_edit(&game.world.name, &edit)
                    .map(Done::Edited)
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
