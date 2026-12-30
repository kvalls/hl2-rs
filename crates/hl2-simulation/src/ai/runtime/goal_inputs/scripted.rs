//! aiscripted_schedule (Source SDK server/scripted.cpp CAI_ScriptedSchedule): sets an enemy on
//! NPCs, or sends them to a goal entity or along the path_corners that start there (SCHED_SCRIPT_WALK_PATH_GOAL and
//! SCHED_SCRIPT_RUN_PATH_GOAL; server/ai_navigator.cpp AdvancePath and pathcorner.cpp). Each
//! corner an NPC passes fires OnPass with it: d1_trainstation_01's last corners remove whoever
//! the customs queue sent there.

use super::super::{AiClass, AiRuntime, NpcState, PLAYER};
use crate::ai::schedule::{AiNpc, Interruptability};
use crate::entities::Scene;
use crate::npc::Controller;
use glam::Vec3;
use modkit_core::World;
use std::collections::{BTreeMap, BTreeSet};

const MOVE: &str = "SCHED_AISCRIPTED_MOVE_TO_GOAL";
/// An NPC this close to a corner has reached it (units).
const REACHED: f32 = 8.;
/// So has one whose walk ended this close to it.
const ENDED: f32 = 32.;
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
    interrupt: Interruptability,
}

/// What a script does with its goal entity (m_nSchedule).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// SCHED_SCRIPT_WALK_TO_GOAL and SCHED_SCRIPT_RUN_TO_GOAL.
    Go { run: bool },
    /// SCHED_SCRIPT_ENEMY_IS_GOAL, and SCHED_SCRIPT_ENEMY_IS_GOAL_AND_RUN_TO_GOAL.
    Attack { run: bool },
    /// SCHED_SCRIPT_WALK_PATH_GOAL and SCHED_SCRIPT_RUN_PATH_GOAL.
    Follow { run: bool },
}

impl Order {
    fn new(schedule: i32) -> Option<Self> {
        Some(match schedule {
            1 => Self::Go { run: false },
            2 => Self::Go { run: true },
            3 => Self::Attack { run: false },
            4 => Self::Follow { run: false },
            5 => Self::Follow { run: true },
            6 => Self::Attack { run: true },
            _ => return None,
        })
    }
}

/// Whether a script's walk is what the NPC does now.
pub(in crate::ai::runtime) fn on_the_way(npc: &AiNpc) -> bool {
    npc.schedule.as_deref() == Some(MOVE)
}

/// The entity of this targetname.
pub(in crate::ai::runtime) fn named(world: &World, name: &str) -> Option<usize> {
    let is_named = |n: &str| n.eq_ignore_ascii_case(name);
    (world.entities.iter()).position(|e| e.get("targetname").is_some_and(is_named))
}

/// Where a goal entity is now.
pub(in crate::ai::runtime) fn place(world: &World, scene: &Scene, id: usize) -> Vec3 {
    let moved = scene.states.get(id).map(|s| s.origin);
    moved
        .filter(|origin| *origin != Vec3::ZERO)
        .unwrap_or_else(|| world.entities[id].origin())
}

/// GetNextPathcorner: the corner's target.
pub(in crate::ai::runtime) fn next_corner(world: &World, corner: usize) -> Option<usize> {
    let name = world.entities[corner].get("target")?;
    named(world, name).filter(|&next| next != corner && !name.is_empty())
}

fn integer(e: &modkit_core::Entity, key: &str) -> i32 {
    e.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

impl AiRuntime {
    /// StartSchedule and StopSchedule for the m_iszEntity NPC(s).
    pub(super) fn scripted_schedule_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        (script, input): (usize, &str),
        player_feet: Vec3,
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
        let follow = matches!(
            Order::new(integer(e, "schedule")),
            Some(Order::Follow { .. })
        );
        let (who, path) = (e.get("m_iszEntity"), e.get("goalent"));
        if follow && input == "startschedule" {
            let striders = &mut scene.parts.striders;
            if striders.follow(world, who.unwrap_or(""), path.unwrap_or("")) {
                self.scripted.fired.insert(script);
                return;
            }
        }
        let targets = self.scripted_targets(world, scene, script);
        if input == "stopschedule" {
            for id in targets {
                let actor = self.actors.get_mut(&id).expect("actor");
                let walked = self.scripted.walks.remove(&id).is_some();
                if actor.npc.script_goal.take().is_some() || walked {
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
        let goal = if goal_name.eq_ignore_ascii_case("!player") {
            Some((PLAYER, player_feet))
        } else {
            named(world, goal_name)
                .or_else(|| self.run_goal_hint(world, scene, e, goal_name))
                .map(|id| (id, place(world, scene, id)))
        };
        let Some(goal) = goal else {
            return self.unknown_goal(format!("aiscripted goal {goal_name}"));
        };
        for id in targets {
            self.start_scripted_schedule(e, id, goal, scene.time);
        }
    }

    /// StartSchedule can fall back to a hint group for a run. It searches by position
    /// without an NPC, so there is no busy activity, state, range or nearest-node filter.
    /// Use the first available ground hint until the shared recent-hint cache exists.
    fn run_goal_hint(
        &self,
        world: &World,
        scene: &Scene,
        script: &modkit_core::Entity,
        group: &str,
    ) -> Option<usize> {
        if group.trim().is_empty()
            || Order::new(integer(script, "schedule")) != Some(Order::Go { run: true })
        {
            return None;
        }
        let hint = self.busy_hints.iter().find(|h| {
            h.group.eq_ignore_ascii_case(group)
                && !h.disabled
                && scene.states.get(h.entity).is_some_and(|s| !s.killed)
                && !self.hint_locks.contains_key(&h.entity)
        })?;
        // A classname is also an entity lookup in Source. Do not mask an unresolved
        // class destination with a group of the same name.
        (!world
            .entities
            .iter()
            .any(|e| e.class().eq_ignore_ascii_case(group)))
        .then_some(hint.entity)
    }

    /// CAI_ScriptedSchedule::StartSchedule: forcestate first, then the goal as the enemy, then
    /// the walk (ScheduledMoveToGoalEntity, ScheduledFollowPath with SCHED_IDLE_WALK's
    /// interrupts, less those the script's interruptability takes away).
    fn start_scripted_schedule(
        &mut self,
        script: &modkit_core::Entity,
        id: usize,
        (goal, at): (usize, Vec3),
        now: f64,
    ) {
        let combatant = goal == PLAYER || self.actors.contains_key(&goal);
        let schedule = integer(script, "schedule");
        let actor = self.actors.get_mut(&id).expect("actor");
        let state = match integer(script, "forcestate") {
            1 => Some(NpcState::Idle),
            2 => Some(NpcState::Alert),
            3 => Some(NpcState::Combat),
            _ => None,
        };
        if let Some(state) = state {
            actor.npc.set_state(state);
        }
        let Some(order) = Order::new(schedule) else {
            if schedule != 0 {
                self.unknown_goal(format!("aiscripted schedule {schedule}"));
            }
            return;
        };
        if let (Order::Attack { .. }, true) = (order, combatant) {
            // SetEnemy, UpdateEnemyMemory and COND_SCHEDULE_DONE.
            actor.squad_new_enemy |= actor.npc.enemy != Some(goal);
            actor.npc.set_enemy(Some(goal), now);
            actor.npc.enemies.update(Some(goal), at, 0., true, now);
            actor.npc.schedule = None;
        }
        let (Order::Go { run } | Order::Attack { run } | Order::Follow { run }) = order;
        if order == (Order::Attack { run: false }) {
            return;
        }
        let interrupt = Interruptability::new(integer(script, "interruptability"));
        if let (AiClass::Scanner(s), Order::Follow { .. }) = (&mut actor.class, order) {
            s.follow_corners(&mut actor.npc, goal, at);
            return actor.npc.ignore_interrupts(interrupt);
        }
        actor.npc.script_goal = Some((at, run));
        actor.npc.force_schedule(MOVE);
        actor.npc.ignore_interrupts(interrupt);
        self.scripted.walks.remove(&id);
        if let Order::Follow { .. } = order {
            let walk = PathWalk {
                corner: goal,
                run,
                interrupt,
            };
            self.scripted.walks.insert(id, walk);
        }
    }

    pub(super) fn unknown_goal(&mut self, what: String) {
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

    /// AdvancePath: who passes a corner sends it InPass and goes on to the next one. What takes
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
            let walking = on_the_way(&actor.npc);
            let to_corner = place(world, scene, walk.corner) - scene.states[id].origin;
            let next = next_corner(world, walk.corner);
            // CNPC_Manhack flies past a corner within its strict tolerance of 64 units.
            let (away, reached) = match &actor.class {
                AiClass::Manhack(_) if next.is_some() => (to_corner.length(), PASSING),
                AiClass::Manhack(_) => (to_corner.length(), ENDED),
                _ => (to_corner.truncate().length(), REACHED),
            };
            let there = away <= reached
                || !walking && away <= ENDED
                || walking && next.is_some() && away <= PASSING && controller.slows_for_goal(id);
            if !there {
                if walking {
                    self.scripted.walks.insert(id, walk);
                }
                continue;
            }
            if let Some(next) = next {
                actor.npc.script_goal = Some((place(world, scene, next), walk.run));
                actor.npc.force_schedule(MOVE);
                actor.npc.ignore_interrupts(walk.interrupt);
                let walk = PathWalk {
                    corner: next,
                    ..walk
                };
                self.scripted.walks.insert(id, walk);
            }
            scene.pass_corner(walk.corner, id);
        }
    }
}

#[cfg(test)]
mod tests;
