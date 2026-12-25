//! `--play-log FILE`: where the player is and looks, what every NPC does and which objects near
//! the player move, tick by tick, one JSON object per line, for comparisons with a demo of the
//! retail game. The system runs only with the option.

use crate::{gameplay::Gameplay, simulation::Simulation};
use bevy::prelude::{Res, ResMut, Resource};
use std::{collections::HashMap, io::Write};

/// How near the player an object must be to be logged.
const NEAR: f32 = 150.;

/// An NPC's last logged row.
struct Row {
    animation: String,
    clip: f32,
    origin: glam::Vec3,
    yaw: f32,
}

#[derive(Resource)]
pub struct PlayLog {
    file: std::io::BufWriter<std::fs::File>,
    map: String,
    rows: HashMap<usize, Row>,
    objects: HashMap<usize, (glam::Vec3, glam::Quat)>,
}

impl PlayLog {
    pub fn create(path: &std::path::Path) -> anyhow::Result<Self> {
        Ok(Self {
            file: std::io::BufWriter::new(std::fs::File::create(path)?),
            map: String::new(),
            rows: HashMap::new(),
            objects: HashMap::new(),
        })
    }
}

/// Short numbers keep the log small.
pub(crate) fn round(value: f32, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (f64::from(value) * scale).round() / scale
}

/// The NPCs whose animation, place or heading changed since their last row.
fn changed(rows: &mut HashMap<usize, Row>, game: &Gameplay) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for state in game.scene.actor_states(&game.world) {
        // The spawn menu's spare NPCs are not in the map yet.
        let entity = &game.world.entities[state.entity];
        if entity.get(hl2_simulation::ai::spawn::POOL_KEY).is_some() {
            continue;
        }
        let origin = glam::Vec3::from(state.origin);
        let last = rows.get(&state.entity);
        // The clip's own running on is not a change; a restart is.
        let same = last.is_some_and(|row| {
            row.animation == state.animation
                && state.sample_time >= row.clip
                && row.origin.distance_squared(origin) < 0.25
                && (row.yaw - state.yaw_degrees).abs() < 1.
        });
        if same {
            continue;
        }
        out.push(serde_json::json!([
            state.entity,
            entity.class(),
            state.targetname,
            state.animation,
            round(state.sample_time, 3),
            state.origin.map(|v| round(v, 2)),
            round(state.yaw_degrees, 1),
        ]));
        rows.insert(
            state.entity,
            Row {
                animation: state.animation,
                clip: state.sample_time,
                origin,
                yaw: state.yaw_degrees,
            },
        );
    }
    out
}

/// The objects physics moves near the player that went somewhere since their last row: entity,
/// name or else model, place and how far each one leans over.
fn moved(log: &mut PlayLog, simulation: &Simulation, game: &Gameplay) -> Vec<serde_json::Value> {
    let feet = simulation.player.feet;
    let mut out = Vec::new();
    for id in simulation.physics.dynamic.keys() {
        let Some((place, turn)) = simulation.physics.entity_pose(*id) else {
            continue;
        };
        let last = log.objects.get(id);
        let still = last.is_some_and(|(at, was)| {
            at.distance_squared(place) < 0.01 && was.angle_between(turn) < 0.01
        });
        let Some(entity) = game.world.entities.get(*id) else {
            continue;
        };
        if still || place.distance_squared(feet) > NEAR * NEAR {
            continue;
        }
        let name = entity.get("targetname").or(entity.get("model"));
        let leans = (turn * glam::Vec3::Z).z.clamp(-1., 1.).acos().to_degrees();
        out.push(serde_json::json!([
            id,
            name,
            place.to_array().map(|v| round(v, 2)),
            round(leans, 1),
        ]));
        log.objects.insert(*id, (place, turn));
    }
    out
}

/// After each fixed step: one line.
pub fn write(mut log: ResMut<PlayLog>, simulation: Res<Simulation>, game: Option<Res<Gameplay>>) {
    let Some(game) = game.filter(|_| !simulation.loading()) else {
        return;
    };
    let log = &mut *log;
    if log.map != game.world.name {
        log.map.clone_from(&game.world.name);
        log.rows.clear();
        log.objects.clear();
        let _ = writeln!(log.file, "{}", serde_json::json!({"map": log.map}));
    }
    let mut line = simulation.play_line();
    line["t"] = serde_json::json!((game.scene.time * 1000.).round() / 1000.);
    line["hp"] = serde_json::json!(game.inventory.health.round());
    let actors = changed(&mut log.rows, &game);
    if !actors.is_empty() {
        line["a"] = actors.into();
    }
    let objects = moved(log, &simulation, &game);
    if !objects.is_empty() {
        line["o"] = objects.into();
    }
    // A log must never stop the game; a failed write only loses diagnostics.
    let _ = writeln!(log.file, "{line}");
}
