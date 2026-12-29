//! `--io-trace PATH`: the scene's entity I/O log, one line per fired output as Source prints it
//! at `developer 2`, for comparisons with native console logs. A `--route` waits for its events
//! with the same lines. Without either option the system below does nothing.

use bevy::prelude::{ResMut, Resource};
use std::io::Write;

#[derive(Resource)]
pub struct IoTraceFile(std::io::BufWriter<std::fs::File>);

impl IoTraceFile {
    pub fn create(path: &std::path::Path) -> anyhow::Result<Self> {
        Ok(Self(std::io::BufWriter::new(std::fs::File::create(path)?)))
    }

    fn append(&mut self, lines: &[String]) {
        // Tracing must never stop the game; a failed write only loses diagnostics.
        let _ = lines
            .iter()
            .try_for_each(|line| writeln!(self.0, "{line}"))
            .and_then(|()| self.0.flush());
    }
}

/// Exit can follow the last step without another fixed update. Only drain the file here.
pub(super) fn finish(world: &mut bevy::prelude::World) {
    let Some(mut file) = world.remove_resource::<IoTraceFile>() else {
        return;
    };
    if let Some(mut game) = world.get_resource_mut::<crate::gameplay::Gameplay>() {
        let game = &mut *game;
        if let Some(trace) = &mut game.scene.io_trace {
            file.append(&trace.take_lines(&game.world));
        }
    }
}

/// Before each fixed step: the current map's scene keeps the log (a new map's from its first
/// tick), and what the last steps fired goes to the file.
pub fn flush(
    file: Option<ResMut<IoTraceFile>>,
    game: Option<ResMut<crate::gameplay::Gameplay>>,
    mut simulation: ResMut<crate::simulation::Simulation>,
) {
    if file.is_none() && simulation.route.is_none() {
        return;
    }
    let Some(mut game) = game else {
        return;
    };
    let game = &mut *game;
    let trace = game.scene.io_trace.get_or_insert_with(Default::default);
    let lines = trace.take_lines(&game.world);
    if lines.is_empty() {
        return;
    }
    if let Some(route) = &mut simulation.route {
        route.hear(&lines);
    }
    if let Some(mut file) = file {
        file.append(&lines);
    }
}

#[cfg(test)]
mod tests {
    use super::{IoTraceFile, finish};
    use crate::gameplay::Gameplay;
    use modkit_core::{Entity, World};

    #[test]
    fn shutdown_saves_an_output_from_the_last_step_once() {
        let file = std::env::temp_dir().join(format!("hl2rs-last-io-{}.txt", std::process::id()));
        let mut game = Gameplay::synthetic(World {
            entities: vec![Entity {
                properties: vec![
                    ("classname".into(), "logic_relay".into()),
                    ("targetname".into(), "start".into()),
                    ("OnTrigger".into(), "other,Trigger,,0,-1".into()),
                ],
            }],
            ..Default::default()
        });
        game.scene.io_trace = Some(Default::default());
        game.scene.fire(0, "OnTrigger", 0);
        let mut world = bevy::prelude::World::new();
        world.insert_resource(game);
        world.insert_resource(IoTraceFile::create(&file).unwrap());
        finish(&mut world);
        finish(&mut world);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(
            text.matches("output: (logic_relay,start) -> (other,Trigger)")
                .count(),
            1
        );
        assert!(text.ends_with('\n'));
    }
}
