//! aiscripted_schedule (Source SDK server/scripted.cpp CAI_ScriptedSchedule): sends NPCs to a
//! goal entity, or along the path_corners that start there (SCHED_SCRIPT_WALK_PATH_GOAL and
//! SCHED_SCRIPT_RUN_PATH_GOAL; server/ai_navigator.cpp AdvancePath and pathcorner.cpp). Each
//! corner an NPC passes fires OnPass with it: d1_trainstation_01's last corners remove whoever
//! the customs queue sent there.

use super::super::{AiRuntime, NpcState};
use crate::entities::Scene;
use crate::npc::Controller;
use glam::Vec3;
use modkit_core::World;
use std::collections::{BTreeMap, BTreeSet};

const MOVE: &str = "SCHED_AISCRIPTED_MOVE_TO_GOAL";
/// An NPC this close to a corner has reached it (units).
const REACHED: f32 = 8.;
/// A walk goes on to the next corner when it would brake for this one, from here on (units).
/// In Source the next corner is part of the route, so nothing brakes between two of them.
const PASSING: f32 = 64.;

/// What the aiscripted_schedules have done so far.
#[derive(Clone, Debug, Default)]
pub(in crate::ai::runtime) struct ScriptedSchedules {
    /// The controllers that found their actor (m_bDidFireOnce).
    fired: BTreeSet<usize>,
    /// The NPCs on their way along path_corners.
    walks: BTreeMap<usize, PathWalk>,
}

/// The path_corner an NPC is walking or running to.
#[derive(Clone, Copy, Debug)]
struct PathWalk {
    corner: usize,
    run: bool,
}

/// The entity of this targetname.
fn named(world: &World, name: &str) -> Option<usize> {
    let is_named = |n: &str| n.eq_ignore_ascii_case(name);
    (world.entities.iter()).position(|e| e.get("targetname").is_some_and(is_named))
}

/// Where a goal entity is now.
fn place(world: &World, scene: &Scene, id: usize) -> Vec3 {
    let moved = scene.states.get(id).map(|s| s.origin);
    moved
        .filter(|origin| *origin != Vec3::ZERO)
        .unwrap_or_else(|| world.entities[id].origin())
}

/// GetNextPathcorner: the corner's target.
fn next_corner(world: &World, corner: usize) -> Option<usize> {
    let name = world.entities[corner].get("target")?;
    named(world, name).filter(|&next| next != corner && !name.is_empty())
}

fn integer(e: &modkit_core::Entity, key: &str) -> i32 {
    e.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

impl AiRuntime {
    /// StartSchedule and StopSchedule: the m_iszEntity NPC(s) walk or run to the goal entity
    /// (ScheduledMoveToGoalEntity, ScheduledFollowPath with SCHED_IDLE_WALK's interrupts);
    /// forcestate sets the NPC state first.
    pub(super) fn scripted_schedule_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        script: usize,
        input: &str,
    ) {
        let e = &world.entities[script];
        // InputStartSchedule: once, unless SF_SCRIPT_REPEATABLE (4); StopSchedule does
        // nothing before the first start.
        let fired = self.scripted.fired.contains(&script);
        if (input == "startschedule" && fired && integer(e, "spawnflags") & 4 == 0)
            || (input == "stopschedule" && !fired)
        {
            return;
        }
        let targets = self.scripted_targets(world, scene, script);
        if input == "stopschedule" {
            for id in targets {
                let actor = self.actors.get_mut(&id).expect("actor");
                let walked = self.scripted.walks.remove(&id).is_some();
                if actor.class.script_goal_mut().take().is_some() || walked {
                    actor.npc.schedule = None;
                }
            }
            return;
        }
        if targets.is_empty() {
            // ScriptThink: no actor yet, try again in a second.
            scene.send_delayed(script, "StartSchedule", "", 1.);
            return;
        }
        self.scripted.fired.insert(script);
        let goal_name = e.get("goalent").unwrap_or("");
        let schedule = integer(e, "schedule");
        // Walk to the goal 1, run 2, along the path that starts there 4 and 5, an enemy that is
        // the goal and run to it 6; an enemy that is the goal alone (3) is not modeled.
        let (run, path) = match schedule {
            1 => (false, false),
            2 | 6 => (true, false),
            4 => (false, true),
            5 => (true, true),
            other => return self.unknown_goal(format!("aiscripted schedule {other}")),
        };
        let Some(goal) = named(world, goal_name) else {
            return self.unknown_goal(format!("aiscripted goal {goal_name}"));
        };
        let state = match integer(e, "forcestate") {
            1 => Some(NpcState::Idle),
            2 => Some(NpcState::Alert),
            3 => Some(NpcState::Combat),
            _ => None,
        };
        for id in targets {
            let actor = self.actors.get_mut(&id).expect("actor");
            if let Some(state) = state {
                actor.npc.set_state(state);
            }
            *actor.class.script_goal_mut() = Some((place(world, scene, goal), run));
            actor.npc.force_schedule(MOVE);
            self.scripted.walks.remove(&id);
            if path {
                let walk = PathWalk { corner: goal, run };
                self.scripted.walks.insert(id, walk);
            }
        }
    }

    fn unknown_goal(&mut self, what: String) {
        *self.diagnostics.unknown_goals.entry(what).or_default() += 1;
    }

    /// The live NPCs of m_iszEntity within m_flRadius of the controller (0: anywhere): all of
    /// them with graball, else one.
    fn scripted_targets(&self, world: &World, scene: &Scene, script: usize) -> Vec<usize> {
        let e = &world.entities[script];
        let name = e.get("m_iszEntity").unwrap_or("").to_lowercase();
        let radius = (e.get("m_flRadius"))
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(0.);
        let at = e.origin();
        let count = match integer(e, "graball") {
            1 => usize::MAX,
            _ => 1,
        };
        let is_named = |a: &modkit_core::Entity| {
            let targetname = a.get("targetname").unwrap_or("").to_lowercase();
            crate::entities::glob(&name, &targetname) || crate::entities::glob(&name, a.class())
        };
        (self.actors.keys().copied())
            .filter(|&id| {
                let state = &scene.states[id];
                !state.killed
                    && state.visible
                    && (radius <= 0. || state.origin.distance(at) <= radius)
                    && world.entities.get(id).is_some_and(is_named)
            })
            .take(count)
            .collect()
    }

    /// AdvancePath: who passes a corner fires its OnPass and goes on to the next one. What takes
    /// an NPC out of its schedule ends its walk.
    pub(in crate::ai::runtime) fn think_path_walks(
        &mut self,
        world: &World,
        scene: &mut Scene,
        controller: &Controller,
    ) {
        for (id, walk) in std::mem::take(&mut self.scripted.walks) {
            let Some(actor) = self.actors.get_mut(&id) else {
                continue;
            };
            let walking = actor.npc.schedule.as_deref() == Some(MOVE);
            let corner = place(world, scene, walk.corner);
            let away = (scene.states[id].origin.truncate() - corner.truncate()).length();
            let next = next_corner(world, walk.corner);
            let passing =
                walking && next.is_some() && away <= PASSING && controller.slows_for_goal(id);
            if away > REACHED && !passing {
                if walking {
                    self.scripted.walks.insert(id, walk);
                }
                continue;
            }
            if let Some(next) = next {
                *actor.class.script_goal_mut() = Some((place(world, scene, next), walk.run));
                actor.npc.force_schedule(MOVE);
                let walk = PathWalk {
                    corner: next,
                    ..walk
                };
                self.scripted.walks.insert(id, walk);
            }
            scene.fire(walk.corner, "OnPass", id);
        }
    }
}
