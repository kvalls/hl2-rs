//! Agent link on the host: answers `ui_dump`, `npc_dump`, and `agent_resume` from the console
//! and the simulation.
use std::collections::BTreeMap;

use crate::agent::{UI_DUMP_PREFIX, World, equipment::Equipment, npc_dump_line, ui_state};
use crate::commands::NpcDumpQuery;

const MAX_NEARBY_NPCS: usize = 12;

/// Prints the `ui_dump` line.
pub fn ui_dump(sim: &hl2_bevy::simulation::Simulation, ui: &mut hl2_bevy::ui_host::Console) {
    let state = ui_value(sim, ui);
    ui.source.log(format!("{UI_DUMP_PREFIX}{state}"));
}

/// What `ui_dump` prints.
pub(super) fn ui_value(
    sim: &hl2_bevy::simulation::Simulation,
    ui: &mut hl2_bevy::ui_host::Console,
) -> serde_json::Value {
    let eye = sim.eye();
    // The report holds the whole output history, which is left out here: spare the copy.
    let output = std::mem::take(&mut ui.source.shell.panel.output);
    let report = ui.report();
    ui.source.shell.panel.output = output;
    let world = World {
        map: ui.source.loaded_map.as_ref().map(|map| map.map.as_str()),
        eye: [eye.x, eye.y, eye.z],
        angles: [-sim.pitch.to_degrees(), sim.yaw.to_degrees()],
        paused: sim.paused,
        loading: sim.loading,
        background_level: sim.background_level,
    };
    ui_state(report, &world)
}

/// Prints the `agent_resume` line: the arguments that restart where the player is.
pub fn agent_resume(
    sim: &hl2_bevy::simulation::Simulation,
    game: Option<&hl2_bevy::gameplay::Gameplay>,
    ui: &mut hl2_bevy::ui_host::Console,
) {
    let args = resume_line(sim, game, ui);
    ui.source
        .log(format!("{}{args}", crate::agent::RESUME_PREFIX));
}

/// The launch arguments `agent_resume` prints.
pub(super) fn resume_line(
    sim: &hl2_bevy::simulation::Simulation,
    game: Option<&hl2_bevy::gameplay::Gameplay>,
    ui: &hl2_bevy::ui_host::Console,
) -> String {
    let eye = sim.eye();
    let mut windows = ui.source.open_windows();
    if ui.source.live_console_open() {
        windows.push(hl2_ui::console::Window::Console);
    }
    let resume = crate::agent::Resume {
        map: ui.source.loaded_map.as_ref().map(|map| map.map.as_str()),
        background_level: sim.background_level,
        eye: [eye.x, eye.y, eye.z],
        yaw: sim.yaw.to_degrees(),
        pitch: sim.pitch.to_degrees(),
        mode: ui.source.mode(),
        windows,
    };
    let mut args = crate::agent::resume_args(&resume);
    if !sim.background_level
        && !sim.loading
        && let (Some(map), Some(game)) = (resume.map, game)
        && let Some(token) = Equipment::capture(map, &game.inventory).encode()
    {
        args.extend(["+agent_restore_equipment".into(), token]);
    }
    args.join(" ")
}

pub fn restore_equipment(
    game: Option<&mut hl2_bevy::gameplay::Gameplay>,
    ui: &mut hl2_bevy::ui_host::Console,
    equipment: Equipment,
) {
    let Some(game) = game.filter(|game| {
        ui.source
            .loaded_map
            .as_ref()
            .is_some_and(|map| map.map == equipment.map)
            && equipment
                .owned
                .keys()
                .all(|class| game.weapons.contains_key(class))
    }) else {
        ui.source
            .log("agent_restore_equipment: snapshot does not match the loaded map or weapons");
        return;
    };
    let mut inventory = hl2_simulation::gameplay::Inventory::default();
    inventory.pickup_blocked = std::mem::take(&mut game.inventory.pickup_blocked);
    inventory.health = equipment.health;
    inventory.armor = equipment.armor;
    inventory.suit = equipment.suit;
    inventory.owned = equipment.owned;
    inventory.pistol_ammo = equipment.pistol_ammo;
    inventory.reserve_ammo = equipment.reserve_ammo;
    game.inventory = inventory;
    let active = equipment.active;
    if game.precached_weapons.contains(&active) {
        game.inventory.give(&active, &game.weapons, game.scene.time);
    } else if !active.is_empty() {
        game.weapon_requests
            .push(hl2_bevy::runtime_weapons::PendingWeaponGrant {
                weapon_id: active,
                give: true,
                equip: true,
                refill_ammo: false,
                priority: true,
                attachments: Vec::new(),
            });
    }
    ui.source
        .log("agent_restore_equipment: restored suit, health, armor and ammunition");
}

/// Prints the `npc_dump` line: live AI, actbusy, and goal state for nearby or selected NPCs.
pub fn npc_dump(
    sim: &hl2_bevy::simulation::Simulation,
    game: Option<&hl2_bevy::gameplay::Gameplay>,
    ui: &mut hl2_bevy::ui_host::Console,
    query: NpcDumpQuery,
) {
    let Some(game) = game else {
        ui.source.log(npc_dump_line(
            serde_json::json!({"error": "no gameplay world"}),
        ));
        return;
    };
    ui.source.log(npc_dump_line(npc_value(sim, game, query)));
}

/// What `npc_dump` prints.
pub(super) fn npc_value(
    sim: &hl2_bevy::simulation::Simulation,
    game: &hl2_bevy::gameplay::Gameplay,
    query: NpcDumpQuery,
) -> serde_json::Value {
    npc_value_from(sim.eye().to_array().into(), game, query)
}

/// What `npc_dump` prints with the distances taken from `eye`.
pub(super) fn npc_value_from(
    eye: glam::Vec3,
    game: &hl2_bevy::gameplay::Gameplay,
    query: NpcDumpQuery,
) -> serde_json::Value {
    let goals: BTreeMap<usize, _> = game
        .npcs
        .snapshots()
        .into_iter()
        .map(|g| (g.key.actor, g))
        .collect();
    let ids = select_npcs(game, eye, query);
    let npcs: Vec<_> = ids
        .into_iter()
        .map(|(id, dist)| npc_entry(game, id, dist, goals.get(&id)))
        .collect();
    serde_json::json!({
        "time": game.scene.time,
        "eye": eye.to_array(),
        "count": npcs.len(),
        "npcs": npcs,
    })
}

fn select_npcs(
    game: &hl2_bevy::gameplay::Gameplay,
    eye: glam::Vec3,
    query: NpcDumpQuery,
) -> Vec<(usize, f32)> {
    match query {
        NpcDumpQuery::Entity(id) => game
            .scene
            .states
            .get(id)
            .map(|state| vec![(id, state.origin.distance(eye))])
            .unwrap_or_default(),
        NpcDumpQuery::Nearby(radius) => {
            let mut found: Vec<(usize, f32)> = game
                .world
                .entities
                .iter()
                .enumerate()
                .filter_map(|(id, entity)| {
                    if !entity.class().starts_with("npc_") {
                        return None;
                    }
                    let state = game.scene.states.get(id)?;
                    if state.killed || !state.visible || state.corpse {
                        return None;
                    }
                    let dist = state.origin.distance(eye);
                    (dist <= radius).then_some((id, dist))
                })
                .collect();
            found.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            found.truncate(MAX_NEARBY_NPCS);
            found
        }
    }
}

fn npc_entry(
    game: &hl2_bevy::gameplay::Gameplay,
    id: usize,
    distance: f32,
    goal: Option<&hl2_simulation::npc::GoalSnapshot>,
) -> serde_json::Value {
    let entity = &game.world.entities[id];
    let state = &game.scene.states[id];
    let actor = (game.ai.actors.get(&id)).and_then(|a| serde_json::to_value(a).ok());
    let actor = actor.as_ref();
    let npc = actor.and_then(|a| a.get("npc"));
    let actbusy = actor
        .and_then(|a| a.get("class"))
        .and_then(serde_json::Value::as_object)
        .and_then(|class_map| class_map.values().next())
        .and_then(|inner| inner.get("actbusy"));
    let goal_json = goal.map(|g| {
        serde_json::json!({
            "state": g.state,
            "target_feet": g.target_feet.to_array(),
            "feet": g.feet.to_array(),
            "yaw_degrees": g.yaw_degrees,
            "tolerance": g.tolerance,
            "next_waypoint": g.next_waypoint,
            "route_len": g.route_feet.len(),
            "next_point": g.route_feet.get(g.next_waypoint).map(|v| v.to_array()),
            "sequence": g.sequence,
            "contact_normal": g.contact_normal.to_array(),
            "traversal": g.traversal,
        })
    });
    serde_json::json!({
        "id": id,
        "class": entity.class(),
        "name": entity.get("targetname").unwrap_or(""),
        "model": entity.get("model").unwrap_or(""),
        "distance": (distance * 10.0).round() / 10.0,
        "origin": state.origin.to_array(),
        "yaw": actor.and_then(|a| a.get("yaw")),
        "animation": state.animation,
        "health": state.value,
        "visible": state.visible,
        "killed": state.killed,
        "corpse": state.corpse,
        "schedule": npc.and_then(|n| n.get("schedule")),
        "task": npc.and_then(|n| n.get("task")),
        "activity": npc.and_then(|n| n.get("activity")),
        "ai_state": npc.and_then(|n| n.get("state")),
        "schedule_changes": npc.and_then(|n| n.get("schedule_changes")),
        "last_failed_task": npc.and_then(|n| n.get("last_failed_task")),
        "conditions": npc.and_then(|n| n.get("conditions")),
        "enemy": npc.and_then(|n| n.get("enemy")),
        "actbusy": actbusy,
        "goal": goal_json,
    })
}
