//! ai_goal_standoff and ai_battle_line (SDK 2013 ai_behavior_standoff.cpp, ai_goalentity.cpp):
//! which NPCs a goal makes stand off, which lines hold for whom, and what each of them knows at
//! its think.
use super::members::alive;
use super::{AiRuntime, Disposition, PLAYER};
use crate::ai::relationships::classify;
use crate::ai::standoff::{
    Facts, Front, Params, Standoff, Tactics, HINT_TACTICAL_COVER_LOW, PLAYER_LINE_AHEAD,
};
use crate::entities::{glob, number, Scene};
use glam::Vec3;
use modkit_core::World;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How often the lines are looked at.
const REFRESH: f64 = 0.1;
/// A line that moved this far (m_SelfMoveMonitor) is a new constraint for its NPCs.
const LINE_MOVED: f32 = 60.;

/// CAI_BattleLine.
#[derive(Clone, Debug)]
struct Line {
    active: bool,
    /// Where it was when its NPCs last heard of it.
    mark: Vec3,
    /// The NPCs its `Actor` names: by targetname, class or squad.
    actors: BTreeSet<usize>,
}
/// The map's goals and lines.
#[derive(Clone, Debug, Default)]
pub(super) struct Standoffs {
    read: bool,
    /// Each CAI_StandoffGoal's aggressiveness.
    goals: BTreeMap<usize, i32>,
    lines: BTreeMap<usize, Line>,
    low_cover: Arc<[Vec3]>,
    next_look: f64,
    /// Which NPCs were in the world when the lines last looked for theirs.
    population: Vec<usize>,
}
impl Standoffs {
    fn read(&mut self, world: &World) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        for (id, e) in world.entities.iter().enumerate() {
            match e.class() {
                "ai_goal_standoff" => {
                    let aggressiveness = number(e, "Aggressiveness", 2.) as i32;
                    self.goals.insert(id, aggressiveness);
                }
                "ai_battle_line" => {
                    let line = Line {
                        active: number(e, "Active", 0.) != 0.,
                        mark: e.origin(),
                        actors: BTreeSet::new(),
                    };
                    self.lines.insert(id, line);
                }
                _ => {}
            }
        }
        if !self.goals.is_empty() {
            let hints = world.entities.iter().filter(|e| {
                matches!(e.class(), "info_node_hint" | "info_hint")
                    && number(e, "hinttype", 0.) as i32 == HINT_TACTICAL_COVER_LOW
                    && number(e, "StartHintDisabled", 0.) == 0.
            });
            self.low_cover = hints.map(|e| e.origin()).collect();
        }
    }
}

impl AiRuntime {
    /// Activate, Deactivate, UpdateActors and SetAggressiveness of an ai_goal_standoff; Activate
    /// and Deactivate of an ai_battle_line.
    pub(super) fn standoff_input(
        &mut self,
        world: &World,
        scene: &Scene,
        target: usize,
        (input, parameter): (&str, &str),
    ) {
        self.map_goals.standoffs.read(world);
        if let Some(line) = self.map_goals.standoffs.lines.get_mut(&target) {
            let on = input == "activate";
            if line.active != on {
                line.active = on;
                self.line_changed(world, scene, target);
            }
            return;
        }
        let Some(aggressiveness) = self.map_goals.standoffs.goals.get_mut(&target) else {
            return;
        };
        let aggressive = input == "setaggressiveness";
        if aggressive {
            *aggressiveness = parameter.trim().parse().unwrap_or(0);
        }
        let params = Params::of(&world.entities[target], *aggressiveness);
        if aggressive {
            for id in self.goal_members(world, scene, target) {
                self.set_standoff(id, target, params, None, scene.time);
            }
            return;
        }
        let change = self.goal_change(world, scene, target, input);
        for id in change.on {
            self.set_standoff(id, target, params, Some(true), scene.time);
        }
        for id in change.off {
            self.set_standoff(id, target, params, Some(false), scene.time);
        }
    }

    /// EnableGoal and DisableGoal (`active`), and SetBehaviorParams.
    fn set_standoff(
        &mut self,
        id: usize,
        goal: usize,
        params: Params,
        active: Option<bool>,
        now: f64,
    ) {
        let Some(actor) = self.actors.get_mut(&id) else {
            return;
        };
        let Some(hosted) = actor.class.standoff_mut() else {
            return;
        };
        let seed = 0x9e37_79b9_7f4a_7c15 ^ ((id as u64) << 9);
        let standoff = match hosted {
            Some(standoff) => standoff,
            None if active == Some(true) => hosted.insert(Standoff::new(goal, params, now, seed)),
            None => return,
        };
        match active {
            Some(false) => standoff.stop(),
            _ => standoff.active |= active.is_some(),
        }
        (standoff.goal, standoff.params) = (goal, params);
        standoff.constraints_changed(now);
        if standoff.running {
            actor.npc.schedule = None;
        }
    }

    /// OnChangeTacticalConstraints of one NPC: a new hint group, or a battle line of its.
    pub(super) fn standoff_constraints_changed(&mut self, id: usize, now: f64) {
        let actor = self.actors.get_mut(&id);
        if let Some(Some(standoff)) = actor.and_then(|a| a.class.standoff_mut()) {
            standoff.constraints_changed(now);
        }
    }

    /// CAI_BattleLine::NotifyChangeTacticalConstraints.
    fn line_changed(&mut self, world: &World, scene: &Scene, line: usize) {
        self.find_line_actors(world, scene, line);
        let Some(l) = self.map_goals.standoffs.lines.get_mut(&line) else {
            return;
        };
        l.mark = scene.states[line].origin;
        for id in l.actors.clone() {
            self.standoff_constraints_changed(id, scene.time);
        }
    }

    /// CAI_BattleLine::Affects for every NPC.
    fn find_line_actors(&mut self, world: &World, scene: &Scene, line: usize) {
        let name = world.entities[line].get("actor").unwrap_or("");
        let name = name.trim().to_lowercase();
        let affected = (self.actors.iter()).filter(|&(&id, actor)| {
            let named = |e: &modkit_core::Entity| {
                glob(&name, e.class())
                    || e.get("targetname")
                        .is_some_and(|n| glob(&name, &n.to_lowercase()))
            };
            let squad = actor.squad.as_deref();
            alive(scene, id)
                && (world.entities.get(id).is_some_and(named)
                    || squad.is_some_and(|s| s.eq_ignore_ascii_case(&name)))
        });
        let affected = affected.map(|(&id, _)| id).collect();
        if let Some(line) = self.map_goals.standoffs.lines.get_mut(&line) {
            line.actors = affected;
        }
    }

    /// Before the thinks of a tick: every NPC in a standoff that thinks now learns where its lines
    /// are.
    pub(super) fn think_standoffs(&mut self, world: &World, scene: &Scene, player: Vec3) {
        self.map_goals.standoffs.read(world);
        if self.map_goals.standoffs.goals.is_empty() {
            return;
        }
        if scene.time >= self.map_goals.standoffs.next_look {
            self.map_goals.standoffs.next_look = scene.time + REFRESH;
            self.look_for_line_actors(world, scene);
        }
        let due = |a: &crate::ai::runtime::AiActor| {
            scene.time + 1e-9 >= a.next_think && a.class.standoff().is_some_and(|s| s.active)
        };
        let due: Vec<usize> = (self.actors.iter())
            .filter(|(_, actor)| due(actor))
            .map(|(&id, _)| id)
            .collect();
        for id in due {
            self.prepare_standoff(world, scene, id, player);
            self.give_up_standoff(scene, id);
        }
    }

    fn look_for_line_actors(&mut self, world: &World, scene: &Scene) {
        let killed = |id: usize| scene.states.get(id).is_none_or(|s| s.killed);
        for line in self
            .map_goals
            .standoffs
            .lines
            .keys()
            .copied()
            .collect::<Vec<_>>()
        {
            let l = &self.map_goals.standoffs.lines[&line];
            let moved = (scene.states[line].origin - l.mark).truncate().length();
            if l.active && (moved > LINE_MOVED || killed(line)) {
                self.line_changed(world, scene, line);
                if killed(line) {
                    self.map_goals.standoffs.lines.remove(&line);
                }
            }
        }
        let present = (self.actors.keys().copied()).filter(|&id| alive(scene, id));
        if present
            .clone()
            .eq(self.map_goals.standoffs.population.iter().copied())
        {
            return;
        }
        self.map_goals.standoffs.population = present.collect();
        for line in self
            .map_goals
            .standoffs
            .lines
            .keys()
            .copied()
            .collect::<Vec<_>>()
        {
            self.find_line_actors(world, scene, line);
        }
    }

    /// IRelationType(player) == D_LI: the player leads this NPC.
    pub(super) fn follows_player(&self, world: &World, scene: &Scene, id: usize) -> bool {
        let precriminal = scene.globals.is_on("gordon_precriminal");
        let told = (self.actors[&id].player_disposition)
            .or_else(|| self.relationship_overrides.get(&(id, PLAYER)).copied());
        let class = |id| self.npc_class(world, id, precriminal);
        told.unwrap_or_else(|| {
            let player = classify("player", precriminal);
            self.relationships.get(class(id), player).0
        }) == Disposition::LI
    }

    /// The facts of one think: its weapon, whom it follows, the lines it stays behind.
    fn prepare_standoff(&mut self, world: &World, scene: &Scene, id: usize, player: Vec3) {
        let now = scene.time;
        let leader = self.follows_player(world, scene, id).then_some(player);
        let actor = self.actors.get_mut(&id).expect("actor");
        let weapon = actor.weapon.as_ref().map(|w| w.class.clone());
        let origin = scene.states[id].origin;
        let enemy = actor.npc.enemy.map(|e| match e {
            PLAYER => player,
            e => scene.states[e].origin,
        });
        let Some(Some(standoff)) = actor.class.standoff_mut() else {
            return;
        };
        let known = (standoff.facts.low_cover).filter(|_| standoff.facts.weapon == weapon);
        let low_cover = known.or_else(|| crouches(world, scene, id, weapon.as_deref()));
        let mut fronts = Vec::new();
        if let (Some(leader), Some(enemy)) = (leader, enemy) {
            if standoff.params.player_is_battle_line {
                // GetDirectionOfStandoff: flattened after it is normalized.
                let mut ahead = (enemy - origin).normalize_or_zero();
                ahead.z = 0.;
                let point = leader + ahead * PLAYER_LINE_AHEAD;
                fronts.push(Front { point, ahead });
            }
        }
        let lines = &self.map_goals.standoffs.lines;
        let mine = lines
            .iter()
            .filter(|(_, l)| l.active && l.actors.contains(&id));
        let mut line_at = None;
        for (&line, _) in mine {
            let state = &scene.states[line];
            line_at = line_at.or(Some(state.origin));
            fronts.push(Front {
                point: state.origin,
                ahead: (state.rotation * Vec3::X).with_z(0.),
            });
        }
        let regulator = actor.move_regulator.as_mut();
        let resting = regulator.is_some_and(|r| {
            r.hold(standoff.running.then_some(standoff.params.bursts()));
            standoff.running && r.is_in_rest_interval(now)
        });
        standoff.facts = Facts {
            weapon,
            low_cover,
            leader,
            line: line_at,
            resting,
            tactics: Tactics {
                fronts,
                low_cover: self.map_goals.standoffs.low_cover.clone(),
                ..Default::default()
            },
        };
        standoff.follow_leader(now);
        let forgets = standoff.forgets_enemy(now);
        standoff.note_enemy(&actor.npc, now);
        if forgets {
            actor.npc.enemy = None;
        }
    }

    /// COND_ABANDON_TIME_EXPIRED: the standoff ends once nobody of the squad that stands off for
    /// the same goal still knows where the enemy is.
    fn give_up_standoff(&mut self, scene: &Scene, id: usize) {
        let actor = &self.actors[&id];
        let Some(own) = actor.class.standoff().filter(|s| s.enemy_lost) else {
            return;
        };
        let goal = own.goal;
        let squad = actor.squad.as_ref().and_then(|name| self.squads.get(name));
        let mates = squad.map_or_else(|| vec![id], |s| s.members.clone());
        let stands = |mate: &usize| {
            let standoff = self.actors.get(mate).and_then(|a| a.class.standoff());
            standoff.filter(|s| s.active && s.goal == goal)
        };
        let hopeful = |mate: &&usize| {
            **mate != id && alive(scene, **mate) && stands(mate).is_some_and(|s| !s.enemy_lost)
        };
        if mates.iter().any(|mate| hopeful(&mate)) {
            return;
        }
        for mate in mates {
            let actor = self.actors.get_mut(&mate);
            if let Some(Some(standoff)) = actor.and_then(|a| a.class.standoff_mut()) {
                if standoff.goal == goal {
                    standoff.stop();
                }
            }
        }
    }
}

/// m_bHasLowCoverActivity: whether the model has ACT_COVER_LOW with this weapon; None while the
/// model is not there yet.
fn crouches(world: &World, scene: &Scene, id: usize, weapon: Option<&str>) -> Option<bool> {
    let instance = world.model_instances.iter().find(|i| i.entity == Some(id));
    world.rigs.get(&instance?.asset_key())?;
    let has = |activity: &str| scene.actor_has_activity(world, id, activity);
    let armed = crate::npc_weapons::translate(weapon.unwrap_or(""), "ACT_COVER_LOW");
    Some(armed.is_some_and(has) || has("ACT_COVER_LOW"))
}

#[cfg(test)]
mod tests;
