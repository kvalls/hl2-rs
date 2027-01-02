//! `--play-log FILE`: where the player is and looks, what every NPC does and which objects near
//! the player move, tick by tick, one JSON object per line, for comparisons with a demo of the
//! retail game. The system runs only with the option.

use crate::{gameplay::Gameplay, simulation::Simulation};
use bevy::prelude::{App, FixedUpdate, IntoScheduleConfigs, Res, ResMut, Resource};
use std::{collections::HashMap, io::Write};

/// How near the player an object must be to be logged.
const NEAR: f32 = 150.;

/// An NPC's last logged row.
struct Row {
    animation: String,
    clip: f32,
    origin: glam::Vec3,
    yaw: f32,
    /// He was still there when the tick's rows were written.
    here: bool,
}

/// Absolute observations. AI counts contacts, projectile damage includes requests for
/// other targets, and prop blasts also use the grenade counter. None identifies a killer.
#[derive(PartialEq, serde::Serialize)]
struct DamageCounters {
    // An HP change also emits a snapshot. The tick already has its own hp field.
    #[serde(skip)]
    hp: f32,
    armor: f32,
    bullet_hits_on_player: u64,
    player_hits: u64,
    projectile_damage_events: u64,
    grenade_detonations: u64,
}

#[derive(Resource)]
pub struct PlayLog {
    file: std::io::BufWriter<std::fs::File>,
    last_tick: u64,
    last_time: f64,
    damage: Option<DamageCounters>,
    map: String,
    rows: HashMap<usize, Row>,
    objects: HashMap<usize, (glam::Vec3, glam::Quat)>,
    /// The schedule and task every NPC was in at its last row.
    schedules: HashMap<usize, (Option<String>, usize)>,
    /// The pose parameters of every NPC at its last row.
    poses: HashMap<usize, Vec<f32>>,
}

impl PlayLog {
    pub fn create(path: &std::path::Path) -> anyhow::Result<Self> {
        Ok(Self {
            file: std::io::BufWriter::new(std::fs::File::create(path)?),
            last_tick: 0,
            last_time: 0.,
            damage: None,
            map: String::new(),
            rows: HashMap::new(),
            objects: HashMap::new(),
            schedules: HashMap::new(),
            poses: HashMap::new(),
        })
    }
}

/// Short numbers keep the log small.
pub(crate) fn round(value: f32, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (f64::from(value) * scale).round() / scale
}

/// The NPCs whose animation, place or heading changed since their last row, and those who left:
/// killed, removed or without a pose.
fn changed(
    rows: &mut HashMap<usize, Row>,
    game: &Gameplay,
) -> (Vec<serde_json::Value>, Vec<usize>) {
    let mut out = Vec::new();
    for state in game.scene.actor_states(&game.world) {
        // The spawn menu's spare NPCs are not in the map yet.
        let entity = &game.world.entities[state.entity];
        if entity.get(hl2_simulation::ai::spawn::POOL_KEY).is_some() {
            continue;
        }
        let origin = glam::Vec3::from(state.origin);
        // The clip's own running on is not a change; a restart is.
        let same = rows.get_mut(&state.entity).is_some_and(|row| {
            row.here = true;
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
                here: true,
            },
        );
    }
    let mut left = Vec::new();
    rows.retain(|id, row| {
        let here = std::mem::take(&mut row.here);
        if !here {
            left.push(*id);
        }
        here
    });
    (out, left)
}

/// The NPCs in another schedule or task than at their last row: these, the last task that failed
/// and where the NPC walks to, with how that goes.
fn scheduled(
    last: &mut HashMap<usize, (Option<String>, usize)>,
    game: &Gameplay,
) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut walks = None;
    for (id, actor) in &game.ai.actors {
        let npc = &actor.npc;
        if last
            .get(id)
            .is_some_and(|(schedule, task)| *schedule == npc.schedule && *task == npc.task)
        {
            continue;
        }
        let walks = walks.get_or_insert_with(|| game.npcs.snapshots());
        let walk = walks
            .iter()
            .find(|w| w.key.actor == *id && w.key.scene == hl2_simulation::npc::AI_SCENE)
            .map(|w| (w.target_feet.round().to_array(), format!("{:?}", w.state)));
        out.push(serde_json::json!([
            id,
            npc.schedule,
            npc.task,
            npc.last_failed_task,
            walk,
        ]));
        last.insert(*id, (npc.schedule.clone(), npc.task));
    }
    out
}

/// The pose parameters (0 to 1, as Source sends them) that changed since the last row.
fn turned<'a>(
    last: &mut Vec<f32>,
    names: impl Iterator<Item = &'a str>,
    values: &[f32],
) -> serde_json::Map<String, serde_json::Value> {
    last.resize(values.len(), f32::NAN);
    let mut out = serde_json::Map::new();
    for ((name, value), last) in names.zip(values).zip(last) {
        // What was never logged is not a number: no distance to it is small.
        let same = (value - *last).abs() < 0.004;
        if !same {
            *last = *value;
            out.insert(name.to_owned(), round(*value, 4).into());
        }
    }
    out
}

/// Where the NPCs with a row turn head, spine, body and gun.
fn posed(log: &mut PlayLog, game: &Gameplay) -> Vec<serde_json::Value> {
    log.poses.retain(|id, _| log.rows.contains_key(id));
    let mut out = Vec::new();
    for instance in &game.world.model_instances {
        let Some(id) = instance.entity.filter(|id| log.rows.contains_key(id)) else {
            continue;
        };
        if let Some(rig) = game.world.rigs.get(&instance.asset_key()) {
            let names = rig.pose_parameters.iter().map(|pose| pose.name.as_str());
            let values = game.scene.actor_pose_values(rig, id);
            let changed = turned(log.poses.entry(id).or_default(), names, &values);
            if !changed.is_empty() {
                out.push(serde_json::json!([id, changed]));
            }
        }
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

pub(super) fn install(app: &mut App) {
    app.add_systems(FixedUpdate, write.after(crate::simulation::fixed_step));
}

/// The application exits without dropping its resources, including the buffered writer.
pub(super) fn finish(world: &mut bevy::prelude::World) {
    if let Some(mut log) = world.get_resource_mut::<PlayLog>()
        && let Err(error) = log.file.flush()
    {
        eprintln!("Could not flush play log: {error}");
    }
}

/// Adds a list to the line unless it is empty. Its key must be its own, also while the list is
/// empty: the line begins with the player's values.
fn add<T: Into<serde_json::Value>>(line: &mut serde_json::Value, key: &str, list: Vec<T>) {
    debug_assert!(line.get(key).is_none(), "{key} is taken");
    if !list.is_empty() {
        line[key] = list.into();
    }
}

/// One line per advanced host tick, even when the fixed schedule runs while a script waits.
fn write(mut log: ResMut<PlayLog>, simulation: Res<Simulation>, game: Option<Res<Gameplay>>) {
    // A transition can start loading at the end of a valid tick on the old map.
    let Some(game) = game else {
        return;
    };
    let log = &mut *log;
    if simulation.host_tick == log.last_tick {
        return;
    }
    let rewound = simulation.host_tick < log.last_tick || game.scene.time < log.last_time;
    log.last_tick = simulation.host_tick;
    log.last_time = game.scene.time;
    if log.map != game.world.name {
        log.damage = None;
        log.map.clone_from(&game.world.name);
        log.rows.clear();
        log.objects.clear();
        log.schedules.clear();
        log.poses.clear();
        let _ = writeln!(log.file, "{}", serde_json::json!({"map": log.map}));
    }
    let mut line = simulation.play_line();
    line["t"] = serde_json::json!((game.scene.time * 1000.).round() / 1000.);
    let ai = &game.ai.diagnostics;
    let projectiles = &game.projectiles.diagnostics;
    let damage = DamageCounters {
        hp: game.inventory.health.round(),
        armor: game.inventory.armor,
        bullet_hits_on_player: ai.bullet_hits_on_player,
        player_hits: ai.player_hits,
        projectile_damage_events: projectiles.damage_events,
        grenade_detonations: projectiles.grenade_detonations,
    };
    line["hp"] = serde_json::json!(damage.hp);
    if rewound || log.damage.as_ref() != Some(&damage) {
        line["damage_counters"] = serde_json::json!(&damage);
        log.damage = Some(damage);
    }
    // The requested key and the device drawing power can differ, especially over a load.
    line["sprint"] = simulation.input.sprint.into();
    if game.inventory.suit
        && let Some(light) = game.scene.flashlight.state()
    {
        let power = &light.suit_power;
        line["aux"] = serde_json::json!({
            "sprint": power.on(hl2_simulation::suit_power::Device::Sprint),
            "power": round(power.power, 3),
        });
    }
    let (actors, left) = changed(&mut log.rows, &game);
    add(&mut line, "a", actors);
    add(&mut line, "left", left);
    add(&mut line, "s", scheduled(&mut log.schedules, &game));
    add(&mut line, "poses", posed(log, &game));
    add(&mut line, "o", moved(log, &simulation, &game));
    // A log must never stop the game; a failed write only loses diagnostics.
    let _ = writeln!(log.file, "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings, Schedules};
    use hl2_simulation::suit_power::Device;
    use modkit_core::{Entity, World};
    use std::path::PathBuf;

    #[test]
    fn fixed_updates_with_logging_have_no_ambiguous_access() {
        let mut app = App::new();
        app.add_plugins((
            crate::simulation::MovementPlugin,
            crate::tick_blend::TickBlendPlugin,
        ));
        install(&mut app);
        let world = app.world_mut();
        let mut schedule = world
            .resource_mut::<Schedules>()
            .remove(FixedUpdate)
            .expect("fixed schedule");
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..Default::default()
        });
        schedule.initialize(world).expect("fixed schedule order");
    }

    fn logging(label: &str, game: Gameplay) -> (App, PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "hl2rs-play-log-{label}-{}.jsonl",
            std::process::id()
        ));
        let sim = Simulation::new(&game.world, glam::Vec3::ZERO, 0., 0., false, vec![]);
        let mut app = App::new();
        app.insert_resource(sim)
            .insert_resource(game)
            .insert_resource(PlayLog::create(&path).unwrap())
            .add_systems(FixedUpdate, write);
        (app, path)
    }

    fn recorded(mut app: App, path: PathBuf) -> Vec<serde_json::Value> {
        finish(app.world_mut());
        let text = std::fs::read_to_string(&path).unwrap();
        drop(app);
        std::fs::remove_file(path).unwrap();
        assert!(text.ends_with('\n'));
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn play_log_damage_follows_advanced_ticks_and_resets() {
        let game = |name: &str| {
            Gameplay::synthetic(World {
                name: name.into(),
                ..Default::default()
            })
        };
        let (mut app, path) = logging("damage", game("one"));
        let advance = |app: &mut App, tick| {
            app.world_mut().resource_mut::<Simulation>().host_tick = tick;
            app.world_mut().run_schedule(FixedUpdate);
        };
        // Several fixed ticks in one frame. A repeated tick must not consume evidence.
        advance(&mut app, 1);
        advance(&mut app, 2);
        {
            let mut game = app.world_mut().resource_mut::<Gameplay>();
            game.ai.diagnostics.bullet_hits_on_player = 3;
            game.ai.diagnostics.player_hits = 1;
            game.projectiles.diagnostics.damage_events = 4;
            game.projectiles.diagnostics.grenade_detonations = 2;
        }
        advance(&mut app, 2);
        advance(&mut app, 3);
        app.world_mut().resource_mut::<Gameplay>().inventory.armor = 9.;
        advance(&mut app, 4);
        app.world_mut().resource_mut::<Gameplay>().inventory.health = 97.;
        advance(&mut app, 5);
        // Same map, counters drop to zero. A time rewind with unchanged totals also
        // needs a baseline. So does the first advanced tick on a different map.
        app.insert_resource(game("one"));
        app.world_mut().resource_mut::<Gameplay>().scene.time = 3.;
        advance(&mut app, 6);
        app.world_mut().resource_mut::<Gameplay>().scene.time = 0.;
        advance(&mut app, 7);
        app.insert_resource(game("two"));
        advance(&mut app, 7);
        advance(&mut app, 8);
        let rows = recorded(app, path);
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[1]["p"].as_array().map(Vec::len), Some(3));
        assert_eq!(rows[1]["damage_counters"]["armor"], 0.);
        assert!(rows[2].get("damage_counters").is_none());
        assert_eq!(rows[3]["k"], 3);
        assert_eq!(
            rows[3]["damage_counters"],
            serde_json::json!({
                "armor": 0., "bullet_hits_on_player": 3, "player_hits": 1,
                "projectile_damage_events": 4, "grenade_detonations": 2
            })
        );
        assert_eq!(rows[4]["damage_counters"]["armor"], 9.);
        assert_eq!(rows[5]["hp"], 97.);
        assert_eq!(rows[5]["damage_counters"], rows[4]["damage_counters"]);
        assert_eq!(rows[8]["map"], "two");
        for i in [6, 7, 9] {
            assert_eq!(rows[i]["damage_counters"], rows[1]["damage_counters"]);
        }
    }

    #[test]
    fn play_log_flushes_one_row_per_advanced_tick_before_resources_drop() {
        let mut game = Gameplay::synthetic(World {
            name: "test".into(),
            ..Default::default()
        });
        game.inventory.suit = true;
        game.scene.flashlight.step(
            0,
            true,
            None,
            hl2_simulation::flashlight::Context {
                suit: true,
                ..Default::default()
            },
        );
        let (mut app, path) = logging("sprint", game);
        for tick in [0, 1, 1, 2, 2] {
            // Deliberately separate the key and the power state in both directions.
            app.world_mut()
                .resource_mut::<Gameplay>()
                .scene
                .flashlight
                .power()
                .unwrap()
                .set(Device::Sprint, tick == 1, 0.);
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.host_tick = tick;
            sim.input.sprint = tick == 2;
            sim.loading = tick == 2;
            app.world_mut().run_schedule(FixedUpdate);
        }
        app.insert_resource(Gameplay::synthetic(World {
            name: "next".into(),
            ..Default::default()
        }));
        let mut sim = app.world_mut().resource_mut::<Simulation>();
        sim.loading = false;
        sim.input.sprint = false;
        for tick in [2, 3, 3] {
            app.world_mut().resource_mut::<Simulation>().host_tick = tick;
            app.world_mut().run_schedule(FixedUpdate);
        }
        let rows = recorded(app, path);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0]["map"], "test");
        assert_eq!(rows[1]["k"], 1);
        assert_eq!(rows[1]["sprint"], false);
        assert_eq!(rows[1]["aux"]["sprint"], true);
        assert_eq!(rows[1]["aux"]["power"], 100.0);
        assert_eq!(rows[2]["k"], 2);
        assert_eq!(rows[2]["sprint"], true);
        assert_eq!(rows[2]["aux"]["sprint"], false);
        assert!(rows[2]["aux"]["power"].as_f64().unwrap() < 100.0);
        assert_eq!(rows[3]["map"], "next");
        assert_eq!(rows[4]["k"], 3);
        assert_eq!(rows[4]["sprint"], false);
        assert!(rows[4].get("aux").is_none());
    }

    #[test]
    fn a_pose_is_logged_when_it_turns() {
        let (mut last, names) = (Vec::new(), ["head_yaw", "aim_yaw"]);
        let mut log = |values: [f32; 2]| {
            serde_json::Value::from(turned(&mut last, names.into_iter(), &values))
        };
        let none = serde_json::json!({});
        assert_eq!(
            log([0.5, 0.25]),
            serde_json::json!({"head_yaw": 0.5, "aim_yaw": 0.25})
        );
        assert_eq!(log([0.502, 0.25]), none);
        assert_eq!(log([0.505, 0.25]), serde_json::json!({"head_yaw": 0.505}));
        assert_eq!(log([0.505, 0.75]), serde_json::json!({"aim_yaw": 0.75}));
        assert_eq!(log([0.505, 0.75]), none);
    }

    #[test]
    fn an_actor_is_logged_when_he_changes_and_when_he_leaves() {
        let citizen = Entity {
            properties: vec![("classname".into(), "npc_citizen".into())],
        };
        let mut game = Gameplay::synthetic(World {
            entities: vec![citizen.clone(), citizen],
            ..Default::default()
        });
        for state in &mut game.scene.states {
            state.animation = "walk_all".into();
        }
        let mut rows = HashMap::new();
        let ids = |rows: &[serde_json::Value]| -> Vec<_> {
            rows.iter().map(|row| row[0].as_u64().unwrap()).collect()
        };
        let (all, left) = changed(&mut rows, &game);
        assert_eq!((ids(&all), left), (vec![0, 1], vec![]));
        assert_eq!(changed(&mut rows, &game), (vec![], vec![]));
        game.scene.states[0].origin.x += 3.;
        game.scene.states[1].killed = true;
        let (moved, left) = changed(&mut rows, &game);
        assert_eq!((ids(&moved), left), (vec![0], vec![1]));
        assert_eq!(changed(&mut rows, &game), (vec![], vec![]));
    }
}
