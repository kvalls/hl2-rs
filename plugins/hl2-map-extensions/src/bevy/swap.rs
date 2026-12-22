//! The running map follows the set: the host builds what the set makes of it and puts in only
//! the difference, so everything else keeps its state. A change it cannot make on a running map
//! loads the map again where the player stands.

use super::brush::refused_looks;
use super::{Live, Pose, enabled, leaf, settle_circuits};
use crate::circuits;
use crate::door_light::DoorLight;
use hl2_bevy::extensions::Context;
use hl2_bevy::gameplay::{Gameplay, Swapped};
use hl2_bevy::simulation::Simulation;

impl Live {
    /// Makes the running map what the set in use makes of it; `finish_swap` sees to the rest.
    pub(super) fn show(&mut self, context: &mut Context<'_>) {
        if context.simulation.loading {
            // The map on its way in may have been built already; it has nothing to restore.
            self.restore = false;
            self.changed_while_loading = true;
            return;
        }
        let playing = !context.simulation.background_level;
        let game = context.gameplay.as_deref_mut().filter(|_| playing);
        if let Some((game, shown)) = game.zip(self.extensions.shown()) {
            game.swap_world(shown, std::mem::take(&mut self.restore));
            self.swapping = true;
        } else if let Some(ui) = context.console.as_deref_mut() {
            self.reload_in_place(context.simulation, context.gameplay.as_deref(), ui);
        }
    }

    /// Reports the change the host finished, with the placed brushes following. Called every
    /// frame.
    pub(super) fn finish_swap(&mut self, context: &mut Context<'_>) {
        if !self.swapping {
            return;
        }
        let game = context.gameplay.as_deref_mut();
        let Some((map, outcome)) =
            game.and_then(|game| Some((game.world.name.clone(), game.take_world_swap()?)))
        else {
            // The map changes at once and play goes on until then.
            if let Some(game) = context.gameplay.as_deref() {
                self.circuits = circuits::states(&game.world, enabled(game));
            }
            return;
        };
        self.swapping = false;
        let states = std::mem::take(&mut self.circuits);
        let mut lines = self.extensions.take_report();
        let refused = outcome.is_err();
        match outcome {
            Ok(swapped) => {
                self.extensions.on_screen(&map);
                if let Some(game) = context.gameplay.as_deref_mut() {
                    settle_circuits(game, &states);
                    let doors = DoorLight::of(&game.world, Some(&self.door_light), leaf(game));
                    self.door_light = doors;
                    game.scene.lightstyles.follow(&[]);
                }
                let game = context.gameplay.as_deref().zip(self.vfs.as_deref());
                lines.extend(
                    game.into_iter()
                        .flat_map(|(game, vfs)| refused_looks(&game.world, vfs)),
                );
                let page = |page: usize| match page.checked_sub(swapped.base_pages) {
                    Some(own) => swapped.pages.get(own).copied().unwrap_or(page),
                    None => page,
                };
                lines.push(summary(&swapped));
                lines.extend(self.follow_records(context, &map, page));
            }
            Err(why) => lines.push(format!("map_ext: loading the map again: {why}")),
        }
        let Some(ui) = context.console.as_deref_mut() else {
            return;
        };
        lines.into_iter().for_each(|line| ui.source.log(line));
        if refused {
            self.reload_in_place(context.simulation, context.gameplay.as_deref(), ui);
        }
    }

    /// The next queued command, once no map is loading or changing. Called every frame.
    pub(super) fn run_queued(&mut self, context: &mut Context<'_>) {
        if context.simulation.loading || self.swapping {
            return;
        }
        if std::mem::take(&mut self.changed_while_loading) {
            self.show(context);
        } else if let Some(op) = self.queued.pop_front() {
            let done = self.run(context, op);
            self.finish(context, done);
        }
    }

    /// Loads the gameplay map again and remembers where the player stands and looks.
    fn reload_in_place(
        &mut self,
        sim: &Simulation,
        game: Option<&Gameplay>,
        ui: &mut hl2_bevy::ui_host::Console,
    ) {
        let map = game
            .filter(|_| !sim.loading && !sim.background_level)
            .map(|game| game.world.name.clone());
        let Some(map) = map else {
            ui.source
                .log("map_ext: no gameplay map; the set applies at the next map load");
            return;
        };
        let pose = Pose {
            feet: sim.player.feet,
            yaw: sim.yaw,
            pitch: sim.pitch,
        };
        self.pending = Some((map.clone(), pose));
        for effect in ui.source.execute(&format!("map {map}")) {
            ui.source.defer(effect);
        }
    }
}

fn summary(swapped: &Swapped) -> String {
    let [came, went, stayed] = swapped.entities;
    let [back, taken] = swapped.props;
    let changes = [
        (swapped.surfaces, "surfaces changed"),
        (swapped.brushes, "brushes changed"),
        (swapped.repainted, "brush entities repainted"),
        (
            swapped.outdoors,
            "of the map's sky, sun, fog and shadows changed",
        ),
        (came, "entities added"),
        (went, "entities removed"),
        (taken, "static props removed"),
        (back, "static props put back"),
        (swapped.reflections, "reflections changed"),
    ];
    let changes = changes.iter().filter(|(n, _)| *n > 0);
    let changes: Vec<String> = changes.map(|(n, what)| format!("{n} {what}")).collect();
    let changes = match changes.is_empty() {
        true => "nothing differs".to_owned(),
        false => changes.join(", "),
    };
    format!(
        "map_ext: live: {changes}; {stayed} entities kept ({:.0} ms beside the game, {:.1} ms in it)",
        swapped.worker_ms, swapped.install_ms
    )
}

#[cfg(test)]
mod tests {
    use super::{Swapped, summary};

    #[test]
    fn a_swap_is_reported_by_what_it_changed() {
        let nothing = summary(&Swapped::default());
        assert!(nothing.contains("nothing differs"), "{nothing}");
        let some = summary(&Swapped {
            surfaces: 12,
            entities: [2, 0, 5],
            reflections: 1,
            ..Default::default()
        });
        let expected =
            "live: 12 surfaces changed, 2 entities added, 1 reflections changed; 5 entities kept";
        assert!(some.contains(expected), "{some}");
    }
}
