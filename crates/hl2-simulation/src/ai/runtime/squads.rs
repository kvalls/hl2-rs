//! Squads: membership, leaving and the squad events members share.

use super::super::conditions::{COND_HEAR_PLAYER, COND_SEE_PLAYER};
use super::super::relationships::Disposition;
use super::super::state::NpcState;
use super::{
    humanoid, push, AiActor, AiClass, AiRuntime, PhysicsSight, PlayerState, SightWorld, SquadEvent,
    COND_SEE_ENEMY, COP_CHATTER_ASK_QUESTION, COP_CHATTER_WAIT_FOR_RESPONSE, PLAYER,
};
use crate::ai::line_of_fire::{Spared, HUMAN_WIDTH};
use crate::physics::Physics;
use crate::{ai_hull::class_hull, entities::Scene, npc_probe::ActorHull};
use glam::Vec3;
use modkit_core::World;

mod autosummon;
mod commander_use;

/// PLAYER_SQUADNAME (ai_basenpc.h).
const PLAYER_SQUAD_NAME: &str = "player_squad";
/// MAX_PLAYER_SQUAD (npc_citizen17.cpp).
const MAX_PLAYER_SQUAD: usize = 4;
/// SF_CITIZEN_NOT_COMMANDABLE (npc_citizen17.h).
pub(super) const SF_CITIZEN_NOT_COMMANDABLE: u32 = 1 << 20;
/// SF_CITIZEN_FOLLOW (npc_citizen17.h).
pub(super) const SF_CITIZEN_FOLLOW: u32 = 1 << 16;
/// SF_CITIZEN_MEDIC (npc_citizen17.h).
pub(super) const SF_CITIZEN_MEDIC: u32 = 1 << 17;

impl AiActor {
    /// Membership can change between spawn and a level transition.
    pub(crate) fn transition_squad(&self) -> Option<&str> {
        self.squad.as_deref().or(self.squad_name.as_deref())
    }

    fn citizen(&self) -> Option<&humanoid::follow::Follow> {
        let h = self.class.humanoid()?;
        if h.kind != (humanoid::Kind::Companion { citizen: true }) {
            return None;
        }
        h.follow.as_ref()
    }

    fn order(&mut self, goal: Option<Vec3>) {
        let AiClass::Humanoid(h) = &mut self.class else {
            return;
        };
        let Some(follow) = &mut h.follow else { return };
        follow.command_goal = goal;
        follow.failed_attempts = 0;
        follow.fail_started_at = None;
        // Reselect at the next decision. Never interrupt combat, scripted
        // schedules or an actor that is currently performing another behavior.
        if self.npc.schedule.as_deref().is_some_and(|s| {
            s.starts_with("SCHED_FOLLOWER_")
                || matches!(s, "SCHED_IDLE_STAND" | "SCHED_ALERT_STAND")
        }) {
            self.npc.schedule = None;
        }
    }
}

impl AiRuntime {
    /// Whom `id` must not hit when it shoots: nobody while it has no weapon.
    pub(super) fn spared(
        &self,
        id: usize,
        (world, scene): (&World, &Scene),
        bodies: &[ActorHull],
        player: &PlayerState,
        precriminal: bool,
    ) -> Spared {
        let actor = &self.actors[&id];
        if actor.weapon.is_none() {
            return Spared::default();
        }
        let hates = |body: &ActorHull| {
            let other = body.entity.unwrap_or(PLAYER);
            self.npc_disposition(world, id, other, precriminal) == Disposition::HT
        };
        // An npc_enemyfinder takes no damage, so nobody minds it.
        let class = |mate: usize| world.entities[mate].class();
        let minds = |&mate: &usize| !scene.states[mate].killed && class(mate) != "npc_enemyfinder";
        let width = |mate| {
            class_hull(class(mate)).map_or(HUMAN_WIDTH, |hull| {
                hull.bounds().maxs.x - hull.bounds().mins.x
            })
        };
        let squad = actor.squad.as_ref().and_then(|name| self.squads.get(name));
        let mates = squad.iter().flat_map(|squad| squad.others(id));
        let minds_player = push::companion(&actor.class) && !player.noclip && !player.dead;
        Spared {
            bodies: bodies.iter().map(|body| (*body, hates(body))).collect(),
            mates: (mates.filter(minds))
                .map(|mate| (scene.states[mate].origin, width(mate)))
                .collect(),
            player: minds_player.then(|| player.center()),
        }
    }

    /// CAI_BaseNPC::InitSquad for NPCs in the world (map NPCs on the first tick, maker
    /// and runtime copies when they appear; hidden templates never join), and
    /// Event_Killed's RemoveFromSquad(death) -> NotifyDeadFriend for the killed.
    pub(super) fn update_squads(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        controller: &crate::npc::Controller,
        player: PlayerState,
    ) {
        let ids: Vec<usize> = self
            .actors
            .iter()
            .filter_map(|(&id, actor)| {
                let state = &scene.states[id];
                let changed = if state.killed {
                    actor.squad.is_some()
                } else {
                    state.visible && actor.squad.is_none() && actor.squad_name.is_some()
                };
                changed.then_some(id)
            })
            .collect();
        for id in ids {
            let state = &scene.states[id];
            let actor = &self.actors[&id];
            if state.killed {
                if let Some(name) = actor.squad.clone() {
                    self.remove_from_squad(id, &name, true, world, scene);
                }
                continue;
            }
            self.init_squad(world, scene, id);
        }
        self.update_player_squad(world, scene, physics, player);
        self.commander_update(world, scene, physics, controller, player);
    }

    pub(crate) fn init_squad(&mut self, world: &World, scene: &mut Scene, id: usize) {
        let Some(actor) = self.actors.get(&id) else {
            return;
        };
        let state = &scene.states[id];
        if actor.squad.is_none() && state.visible {
            if let Some(name) = actor.squad_name.clone() {
                if name == PLAYER_SQUAD_NAME {
                    self.join_player_squad(world, scene, id);
                } else {
                    self.add_to_squad(id, &name, scene.time);
                }
            }
        }
    }

    /// CAI_Squad::AddToSquad: join in order; a later member learns the first member's
    /// enemies (UpdateEnemyMemory informed by it, not first-hand).
    fn add_to_squad(&mut self, id: usize, name: &str, now: f64) {
        if let Some(old) = self.actors[&id].squad.as_deref() {
            if old == name {
                return;
            }
            if let Some(squad) = self.squads.get_mut(old) {
                squad.remove(id);
            }
        }
        let squad = self
            .squads
            .entry(name.to_owned())
            .or_insert_with(|| crate::ai::squad::Squad::new(name));
        squad.add(id);
        let first = squad.members[0];
        *self
            .diagnostics
            .squad_events
            .entry("join".into())
            .or_default() += 1;
        let known = if first == id {
            Vec::new()
        } else {
            self.actors[&first].npc.enemies.known()
        };
        let actor = self.actors.get_mut(&id).expect("actor");
        actor.squad = Some(name.to_owned());
        for (enemy, position) in known {
            actor
                .npc
                .enemies
                .update(Some(enemy), position, 0., false, now);
        }
    }

    /// CAI_Squad::RemoveFromSquad; on death the remaining members get NotifyDeadFriend.
    fn remove_from_squad(
        &mut self,
        id: usize,
        name: &str,
        death: bool,
        world: &World,
        scene: &mut Scene,
    ) {
        let Some(squad) = self.squads.get_mut(name) else {
            return;
        };
        squad.remove(id);
        let members = squad.members.clone();
        let remaining = squad.num_members();
        if let Some(actor) = self.actors.get_mut(&id) {
            actor.npc.slots.vacate();
            actor.npc.slots.report(Some(squad), (id, None));
            actor.squad = None;
            if death || actor.squad_name.as_deref() == Some(name) {
                actor.squad_name = None;
            }
        }
        if !death {
            return;
        }
        *self
            .diagnostics
            .squad_events
            .entry("death".into())
            .or_default() += 1;
        let friend_class = world.entities.get(id).map_or("", |e| e.class());
        for member in members {
            if scene.states.get(member).is_none_or(|s| s.killed) {
                continue;
            }
            let Some(actor) = self.actors.get_mut(&member) else {
                continue;
            };
            // CNPC_MetroPolice::NotifyDeadFriend resets idle chatter waiting for an answer.
            if actor.class.cop().is_some()
                && friend_class != "npc_manhack"
                && actor.idle_chatter == COP_CHATTER_WAIT_FOR_RESPONSE
            {
                actor.idle_chatter = COP_CHATTER_ASK_QUESTION;
            }
            // NotifyDeadFriend: CNPC_MetroPolice (no line for a dead manhack) and
            // CNPC_Combine; LAST_OF_SQUAD when fewer than two remain.
            let group = match &actor.class {
                AiClass::Metropolice(_) if friend_class != "npc_manhack" => {
                    Some(if remaining < 2 {
                        "METROPOLICE_LAST_OF_SQUAD"
                    } else {
                        "METROPOLICE_MAN_DOWN"
                    })
                }
                AiClass::Humanoid(h) if h.kind == humanoid::Kind::Combine => {
                    Some(if remaining < 2 {
                        "COMBINE_LAST_OF_SQUAD"
                    } else {
                        "COMBINE_MAN_DOWN"
                    })
                }
                _ => None,
            };
            if let Some(group) = group {
                self.say(member, group, world, scene);
            }
        }
    }

    /// Squad calls made by the last think: shared first-hand sightings
    /// (CAI_Squad::UpdateEnemyMemory) and SquadNewEnemy (a member without an enemy, or
    /// whose other enemy is unseen for over 3 s, takes the new one).
    pub(super) fn apply_squad_events(&mut self, scene: &Scene) {
        let now = scene.time;
        for event in std::mem::take(&mut self.squad_events) {
            let (name, from) = match &event {
                SquadEvent::Memory { squad, from, .. } => (squad, Some(*from)),
                SquadEvent::NewEnemy { squad, .. } => (squad, None),
            };
            let Some(squad) = self.squads.get(name) else {
                continue;
            };
            let members: Vec<usize> = squad.members.clone();
            for member in members {
                if Some(member) == from || scene.states.get(member).is_none_or(|s| s.killed) {
                    continue;
                }
                let Some(actor) = self.actors.get_mut(&member) else {
                    continue;
                };
                match &event {
                    SquadEvent::Memory {
                        enemy, position, ..
                    } => {
                        actor
                            .npc
                            .enemies
                            .update(Some(*enemy), *position, 0., false, now);
                        *self
                            .diagnostics
                            .squad_events
                            .entry("memory".into())
                            .or_default() += 1;
                    }
                    SquadEvent::NewEnemy { enemy, .. } => {
                        let current = actor.npc.enemy;
                        if crate::ai::squad::should_take_squad_enemy(
                            current,
                            *enemy,
                            actor.npc.conditions.has(COND_SEE_ENEMY),
                            now - actor.npc.enemies.last_time_seen(current),
                        ) {
                            actor.npc.set_enemy(Some(*enemy), now);
                            actor.squad_new_enemy = true;
                            *self
                                .diagnostics
                                .squad_events
                                .entry("new_enemy".into())
                                .or_default() += 1;
                        }
                    }
                }
            }
        }
    }
}

/// `player_squad_double_tap_time` (SDK default): a second press inside it
/// recalls the squad instead of sending them.
const DOUBLE_TAP_TIME: f64 = 0.25;
/// `player_squad_transient_commands` (SDK default 1): single press sends
/// (toggle mode follows when the cvar is off; not stored as a cvar here).
const TRANSIENT_COMMANDS: bool = true;

/// A queued `impulse 50` order (SDK CommanderCommand_t).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CommanderCommand {
    Send,
    Follow,
    Toggle,
}

/// CHL2_Player commander state (m_QueuedCommand and friends).
#[derive(Clone, Debug, Default)]
pub(super) struct CommanderState {
    queued: Option<CommanderCommand>,
    last_press_at: Option<f64>,
    evaluate_at: f64,
    anchor: Vec3,
    pub(super) recall_after: f64,
    pub(super) update_at: f64,
    /// `npc_citizen_auto_player_squad_allow_use`: Use on a citizen asks it into the squad.
    pub(super) allow_use: bool,
}

/// One autosquad candidate (SDK SquadCandidate_t).
struct SquadCandidate {
    id: usize,
    in_squad: bool,
    dist_sq: f32,
    squad_index: i32,
}

impl AiRuntime {
    /// Player-squad membership and following (CNPC_Citizen autosquadding):
    /// authored members gain follow state at once; every 2 s the evaluation
    /// tracks last-close times, removes stragglers, and autosquads new
    /// members. Join speech (TLK_JOINPLAYER) is not modeled.
    pub(super) fn update_player_squad(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        let now = scene.time;
        if player.dead || player.noclip || now < self.commander.evaluate_at {
            return;
        }
        self.commander.evaluate_at = now + 2.;
        let precriminal = scene.globals.is_on("gordon_precriminal");
        self.track_last_close(scene, &player, now);
        self.remove_stragglers(world, scene, physics, &player, now);
        self.autosquad(world, scene, physics, &player, precriminal, now);
    }

    /// Both authored members and new recruits inherit the representative's order.
    fn join_player_squad(&mut self, world: &World, scene: &mut Scene, id: usize) {
        if let Some(squad) = self.squads.get(PLAYER_SQUAD_NAME) {
            if squad.members.len() >= MAX_PLAYER_SQUAD {
                self.leave_player_squad(world, scene, squad.members[0]);
            }
        }
        let goal = self
            .squad_representative(scene)
            .and_then(|rep| self.command_goal_of(rep));
        self.add_to_squad(id, PLAYER_SQUAD_NAME, scene.time);
        let actor = self.actors.get_mut(&id).expect("player squad member");
        if let AiClass::Humanoid(h) = &mut actor.class {
            if let Some(follow) = &mut h.follow {
                follow.joined_at = scene.time;
                follow.was_in_squad = true;
                if !follow.not_commandable {
                    actor.order(goal);
                }
            }
        }
    }

    /// Citizen ids (CNPC_Citizen only: npc_citizen and subclasses here).
    fn citizen_ids(&self) -> Vec<usize> {
        self.actors
            .iter()
            .filter(|(_, a)| a.citizen().is_some())
            .map(|(id, _)| *id)
            .collect()
    }

    fn track_last_close(&mut self, scene: &Scene, player: &PlayerState, now: f64) {
        for id in self.citizen_ids() {
            if !scene.states[id].visible || scene.states[id].killed {
                continue;
            }
            let close = scene.states[id]
                .origin
                .truncate()
                .distance_squared(player.feet.truncate())
                < 240. * 240.;
            if close {
                if let Some(AiClass::Humanoid(h)) = self.actors.get_mut(&id).map(|a| &mut a.class) {
                    if let Some(follow) = &mut h.follow {
                        follow.last_close_at = now;
                    }
                }
            }
        }
    }

    /// FVisible(player) uses the same line-of-sight filter as AI senses.
    /// In particular, world geometry is a blocker even though the physics
    /// world and the AI player use the same sentinel index.
    fn player_visible(
        &self,
        world: &World,
        scene: &Scene,
        physics: &Physics,
        id: usize,
        player: &PlayerState,
    ) -> bool {
        let eye = scene.states[id].origin
            + Vec3::Z * crate::ai_hull::eye_height(world.entities[id].class());
        PhysicsSight { physics, world }.visible(eye, player.eye(), &[id])
    }

    /// RemoveFromPlayerSquad: leave the named squad and stop following
    /// (unless the citizen follows by spawnflag alone).
    fn leave_player_squad(&mut self, world: &World, scene: &mut Scene, id: usize) {
        self.remove_from_squad(id, PLAYER_SQUAD_NAME, false, world, scene);
        // Keep joined_at for the 60-second rejoin gate.
        let actor = self.actors.get_mut(&id).expect("leaving member");
        actor.order(None);
        if let Some(original) = actor.squad_name.clone() {
            self.add_to_squad(id, &original, scene.time);
        }
    }

    /// Straggler removal: members lost for over 20 s while far (600 units 2D
    /// or 196 in Z) and unseen leave the squad (the SDK evaluation).
    fn remove_stragglers(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: &PlayerState,
        now: f64,
    ) {
        for id in self.citizen_ids() {
            let actor = &self.actors[&id];
            if actor.squad.as_deref() != Some(PLAYER_SQUAD_NAME) {
                continue;
            }
            let AiClass::Humanoid(h) = &actor.class else {
                continue;
            };
            let Some(follow) = &h.follow else { continue };
            if follow.never_leave || follow.failed_attempts == 0 {
                continue;
            }
            let Some(failed_at) = follow.fail_started_at else {
                continue;
            };
            if now - failed_at <= 20. {
                continue;
            }
            let origin = scene.states[id].origin;
            let dz = (origin.z - player.feet.z).abs();
            let dist_sq = origin.truncate().distance_squared(player.feet.truncate());
            if dz <= 196. && dist_sq <= 600. * 600. {
                continue;
            }
            if self.player_visible(world, scene, physics, id, player) {
                continue;
            }
            self.leave_player_squad(world, scene, id);
        }
    }

    /// CNPC_Citizen::CanJoinPlayerSquad (single-player only here).
    fn citizen_can_join(&self, world: &World, scene: &Scene, id: usize, precriminal: bool) -> bool {
        if !self.commandable(scene, id) {
            return false;
        }
        self.npc_disposition(world, id, PLAYER, precriminal) == Disposition::LI
    }

    fn autosquad(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: &PlayerState,
        precriminal: bool,
        now: f64,
    ) {
        let mut candidates = self.squad_candidates(world, scene, physics, player, precriminal, now);
        if !candidates.iter().any(|c| !c.in_squad) {
            return;
        }
        self.add_tier2_candidates(world, scene, physics, player, precriminal, &mut candidates);
        // PlayerSquadCandidateSortFunc: medics first, then armed, current
        // members, newer members and finally the nearest candidates.
        candidates.sort_by(|a, b| {
            let rank = |c: &SquadCandidate| {
                let actor = &self.actors[&c.id];
                (
                    actor.citizen().is_some_and(|f| f.medic),
                    actor.weapon.is_some(),
                    c.in_squad,
                    c.squad_index,
                )
            };
            rank(b)
                .cmp(&rank(a))
                .then_with(|| a.dist_sq.total_cmp(&b.dist_sq))
        });
        if candidates.len() > MAX_PLAYER_SQUAD {
            let evicted: Vec<usize> = candidates[MAX_PLAYER_SQUAD..]
                .iter()
                .filter(|c| c.in_squad)
                .map(|c| c.id)
                .collect();
            for id in evicted {
                self.leave_player_squad(world, scene, id);
            }
        }
        for candidate in candidates.iter().take(MAX_PLAYER_SQUAD) {
            if candidate.in_squad || scene.states[candidate.id].killed {
                continue;
            }
            self.join_player_squad(world, scene, candidate.id);
        }
    }

    /// First-tier autosquad candidates: current members plus citizens who may
    /// join (join gates, recency/distance, seeing/hearing the player).
    fn squad_candidates(
        &self,
        world: &World,
        scene: &Scene,
        physics: &Physics,
        player: &PlayerState,
        precriminal: bool,
        now: f64,
    ) -> Vec<SquadCandidate> {
        let members: Vec<usize> = self
            .squads
            .get(PLAYER_SQUAD_NAME)
            .map(|s| s.members.clone())
            .unwrap_or_default();
        let mut candidates: Vec<SquadCandidate> = Vec::new();
        for id in self.citizen_ids() {
            if scene.states[id].killed {
                continue;
            }
            if let Some(index) = members.iter().position(|m| *m == id) {
                candidates.push(SquadCandidate {
                    id,
                    in_squad: true,
                    dist_sq: 0.,
                    squad_index: index as i32,
                });
                continue;
            }
            let origin = scene.states[id].origin;
            let dist_sq = origin.truncate().distance_squared(player.feet.truncate());
            let (joined_at, last_close) = match &self.actors[&id].class {
                AiClass::Humanoid(h) => h
                    .follow
                    .as_ref()
                    .map_or((0., 0.), |f| (f.joined_at, f.last_close_at)),
                _ => (0., 0.),
            };
            if dist_sq > 432. * 432.
                && (joined_at == 0. || now - joined_at > 60.)
                && (last_close == 0. || now - last_close > 15.)
            {
                continue;
            }
            if !self.citizen_can_join(world, scene, id, precriminal) {
                continue;
            }
            let actor = &self.actors[&id];
            let sees = actor.npc.conditions.has(COND_SEE_PLAYER);
            let should_add = sees
                || (self.player_visible(world, scene, physics, id, player)
                    && (actor.npc.conditions.has(COND_HEAR_PLAYER)
                        || (dist_sq < 144. * 144. && (origin.z - player.feet.z).abs() < 60.)));
            if !should_add {
                continue;
            }
            // The SDK also requires a path to the player (5*12 of the player);
            // the clear LOS above is the recorded approximation.
            candidates.push(SquadCandidate {
                id,
                in_squad: false,
                dist_sq,
                squad_index: -1,
            });
        }
        candidates
    }

    /// Second-tier candidates: citizens near a first-tier candidate who can
    /// see the player (SDK second-order pass).
    fn add_tier2_candidates(
        &self,
        world: &World,
        scene: &Scene,
        physics: &Physics,
        player: &PlayerState,
        precriminal: bool,
        candidates: &mut Vec<SquadCandidate>,
    ) {
        let tier1: Vec<usize> = candidates
            .iter()
            .filter(|c| c.squad_index == -1)
            .map(|c| c.id)
            .collect();
        for id in self.citizen_ids() {
            if candidates.iter().any(|c| c.id == id) || scene.states[id].killed {
                continue;
            }
            let origin = scene.states[id].origin;
            if origin.truncate().distance_squared(player.feet.truncate()) > 432. * 432.
                || !self.citizen_can_join(world, scene, id, precriminal)
                || !self.player_visible(world, scene, physics, id, player)
            {
                continue;
            }
            let near_tier1 = tier1.iter().any(|t| {
                origin
                    .truncate()
                    .distance_squared(scene.states[*t].origin.truncate())
                    <= 576. * 576.
            });
            if !near_tier1 {
                continue;
            }
            let dist_sq = origin.truncate().distance_squared(player.feet.truncate());
            candidates.push(SquadCandidate {
                id,
                in_squad: false,
                dist_sq,
                squad_index: -1,
            });
        }
    }

    /// Use a single eligibility rule for joining, HUD counts, representative
    /// selection and order dispatch. Hidden templates have no live citizen.
    fn commandable(&self, scene: &Scene, id: usize) -> bool {
        let state = &scene.states[id];
        let actor = &self.actors[&id];
        state.visible
            && !state.killed
            && state.scripted_by.is_none()
            && !matches!(
                actor.npc.state,
                NpcState::Script | NpcState::Prone | NpcState::Dead
            )
            && actor.citizen().is_some_and(|f| !f.not_commandable)
    }

    /// Commandable member and medic counts, and the representative's follow mode.
    pub fn player_squad_status(&self, scene: &Scene) -> (usize, usize, bool) {
        let mut count = 0;
        let mut medics = 0;
        let mut following = true;
        for id in self.commandable_members(scene) {
            if count == 0 {
                following = self.command_goal_of(id).is_none();
            }
            count += 1;
            medics += usize::from(self.actors[&id].citizen().is_some_and(|f| f.medic));
        }
        (count, medics, following)
    }

    /// CHL2_Player::CommanderMode: queue a squad order. A press inside the
    /// double-tap window queues FOLLOW; otherwise SEND (transient) or TOGGLE.
    pub fn queue_commander_press(&mut self, now: f64) {
        let previous = self.commander.last_press_at.replace(now);
        self.commander.queued = Some(
            if previous.is_some_and(|last| now - last < DOUBLE_TAP_TIME) {
                CommanderCommand::Follow
            } else if TRANSIENT_COMMANDS {
                CommanderCommand::Send
            } else {
                CommanderCommand::Toggle
            },
        );
    }

    /// CHL2_Player::CommanderUpdate: execute a queued order once the
    /// double-tap window passes (FOLLOW immediately), else the transient
    /// autosummon check on its 2.5 s cadence.
    fn commander_update(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        controller: &crate::npc::Controller,
        player: PlayerState,
    ) {
        let now = scene.time;
        if let Some(command) = self.commander.queued {
            if command == CommanderCommand::Follow
                || self
                    .commander
                    .last_press_at
                    .is_some_and(|last| now - last >= DOUBLE_TAP_TIME)
            {
                self.commander.queued = None;
                self.commander_execute(scene, physics, &player, command);
                return;
            }
            return;
        }
        if !TRANSIENT_COMMANDS || now < self.commander.update_at || player.dead || player.noclip {
            return;
        }
        self.commander.update_at = now + 2.5;
        let Some(rep) = self.squad_representative(scene) else {
            return;
        };
        if self.should_autosummon(
            rep,
            scene,
            controller,
            &PhysicsSight { world, physics },
            player,
        ) {
            self.commander_execute(scene, physics, &player, CommanderCommand::Follow);
        }
    }

    fn command_goal_of(&self, id: usize) -> Option<Vec3> {
        self.actors[&id].citizen()?.command_goal
    }

    fn commandable_members<'a>(&'a self, scene: &'a Scene) -> impl Iterator<Item = usize> + 'a {
        self.squads
            .get(PLAYER_SQUAD_NAME)
            .into_iter()
            .flat_map(|s| s.members.iter().copied())
            .filter(|&id| self.commandable(scene, id))
    }

    fn squad_representative(&self, scene: &Scene) -> Option<usize> {
        self.commandable_members(scene).next()
    }

    fn deny_command(&self, scene: &mut Scene, player: &PlayerState) {
        let mut deny: crate::sounds::SoundRequest = "HL2Player.UseDeny".into();
        deny.origin = Some(player.eye());
        scene.sounds.push(deny);
    }

    /// CHL2_Player::CommanderExecute: SEND the squad to the aimed goal,
    /// FOLLOW recalls them; TOGGLE resolves against the representative.
    fn commander_execute(
        &mut self,
        scene: &mut Scene,
        physics: &Physics,
        player: &PlayerState,
        mut command: CommanderCommand,
    ) {
        let Some(rep) = self.squad_representative(scene) else {
            self.deny_command(scene, player);
            return;
        };
        if command == CommanderCommand::Toggle {
            command = if self.command_goal_of(rep).is_some() {
                CommanderCommand::Follow
            } else {
                CommanderCommand::Send
            };
        }
        let goal = if command == CommanderCommand::Follow {
            None
        } else {
            let Some(goal) = self.commander_goal(scene, physics, player) else {
                self.deny_command(scene, player);
                return;
            };
            self.commander.anchor = player.feet;
            self.commander.recall_after = scene.time + autosummon::GRACE;
            self.commander.update_at = scene.time;
            Some(goal)
        };
        let members: Vec<_> = self.commandable_members(scene).collect();
        for id in members {
            self.actors
                .get_mut(&id)
                .expect("commandable member")
                .order(goal);
        }
    }

    /// CHL2_Player::CommanderFindGoal, simplified: the aimed NPC's origin, or
    /// the ground point under the aimed surface point. No hit (sky) denies.
    /// The SDK's per-member valid-goal adjustment is not modeled (shared goal).
    fn commander_goal(
        &self,
        scene: &Scene,
        physics: &Physics,
        player: &PlayerState,
    ) -> Option<Vec3> {
        let eye = player.eye();
        let dir = player.facing.normalize_or_zero();
        if dir == Vec3::ZERO {
            return None;
        }
        // No exclusions: the PLAYER sentinel collides with the world brushes'
        // user_data wrapping in bullet_ray's predicate; a sentinel hit below
        // is read as world geometry.
        let hit = physics.bullet_ray(eye, dir, 8192., &[])?;
        if hit.entity != PLAYER && self.actors.contains_key(&hit.entity) {
            return Some(scene.states[hit.entity].origin);
        }
        let start = hit.position + hit.normal * 24.;
        match physics.ground_ray(start, Vec3::NEG_Z, 8192.) {
            Some(down) => Some(down.position),
            None => Some(hit.position),
        }
    }
}
