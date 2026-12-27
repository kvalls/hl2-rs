//! Who takes part in a goal (SDK 2013 ai_goalentity.cpp). Activate and Deactivate mean nothing to
//! a goal that already is what they ask for, except that Deactivate of a busy goal always lets
//! everyone it names go (`actbusy_goal_input`). An active goal looks again for the NPCs it names
//! 0.1 s after one appeared, and switches on only those that are new to it: a behavior that has
//! ended does not begin again because somebody else came.
use super::AiRuntime;
use crate::entities::Scene;
use modkit_core::World;
use std::collections::{BTreeMap, BTreeSet};

/// CAI_GoalEntity::OnEntityCreated's DelayedRefresh.
const REFRESH: f64 = 0.1;

/// The active goals, each with the NPCs it has switched on.
#[derive(Clone, Debug, Default)]
pub(super) struct Members {
    active: BTreeMap<usize, BTreeSet<usize>>,
    /// Which NPCs were in the world at the last look, in order.
    population: Vec<usize>,
    refresh_at: Option<f64>,
}
impl Members {
    pub fn is_active(&self, goal: usize) -> bool {
        self.active.contains_key(&goal)
    }
}

/// Whose behavior an input of a goal switches on and off.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Change {
    pub on: Vec<usize>,
    pub off: Vec<usize>,
}

/// In the world (no held template) and not dead.
pub(super) fn alive(scene: &Scene, id: usize) -> bool {
    (scene.states.get(id)).is_some_and(|s| s.visible && !s.killed)
}

impl AiRuntime {
    /// ResolveNames: the living NPCs a goal's `actor` names now.
    fn named_actors(&self, world: &World, scene: &Scene, goal: usize) -> BTreeSet<usize> {
        let named = self.goal_actors(world, goal).into_iter();
        named.filter(|&id| alive(scene, id)).collect()
    }

    /// GetActor for all of them: an active goal's own, else those it names now.
    pub(super) fn goal_members(&self, world: &World, scene: &Scene, goal: usize) -> Vec<usize> {
        match self.map_goals.members.active.get(&goal) {
            Some(own) => (own.iter().copied())
                .filter(|&id| alive(scene, id))
                .collect(),
            None => self.named_actors(world, scene, goal).into_iter().collect(),
        }
    }

    /// InputActivate, InputDeactivate and InputUpdateActors.
    pub(super) fn goal_change(
        &mut self,
        world: &World,
        scene: &Scene,
        goal: usize,
        input: &str,
    ) -> Change {
        let own = self.goal_members(world, scene, goal);
        let active = self.map_goals.members.is_active(goal);
        match input {
            "activate" if !active => {
                let members = own.iter().copied().collect();
                self.map_goals.members.active.insert(goal, members);
                Change {
                    on: own,
                    ..Default::default()
                }
            }
            "deactivate" if active => {
                self.map_goals.members.active.remove(&goal);
                Change {
                    off: own,
                    ..Default::default()
                }
            }
            "updateactors" if active => {
                let named = self.named_actors(world, scene, goal);
                let before: BTreeSet<usize> = own.into_iter().collect();
                let change = Change {
                    on: named.difference(&before).copied().collect(),
                    off: before.difference(&named).copied().collect(),
                };
                self.map_goals.members.active.insert(goal, named);
                change
            }
            _ => Change::default(),
        }
    }

    /// Before the thinks of a tick: active goals take in the NPCs that appeared
    /// (OnEntityCreated), and one that was removed lets its own go (UpdateOnRemove).
    pub(super) fn refresh_goals(&mut self, world: &World, scene: &mut Scene) {
        let Self {
            actors, map_goals, ..
        } = self;
        let members = &mut map_goals.members;
        if members.active.is_empty() {
            return;
        }
        let present = (actors.keys().copied()).filter(|&id| alive(scene, id));
        if !present.clone().eq(members.population.iter().copied()) {
            let known = |id: usize| members.population.binary_search(&id).is_ok();
            if present.clone().any(|id| !known(id)) {
                members.refresh_at = Some(scene.time + REFRESH);
            }
            members.population = present.collect();
        }
        let removed = |goal: &usize| scene.states.get(*goal).is_none_or(|s| s.killed);
        let mut due: Vec<(usize, &str)> = (members.active.keys().copied())
            .filter(removed)
            .map(|goal| (goal, "deactivate"))
            .collect();
        if members.refresh_at.is_some_and(|at| scene.time + 1e-9 >= at) {
            members.refresh_at = None;
            due.extend(members.active.keys().map(|&goal| (goal, "updateactors")));
        }
        for (goal, input) in due {
            match world.entities[goal].class() {
                "ai_goal_assault" => self.assault_goal_input(world, scene, goal, input),
                "ai_goal_standoff" => self.standoff_input(world, scene, goal, (input, "")),
                _ => self.actbusy_goal_input(world, scene, goal, input, ""),
            }
        }
    }
}
