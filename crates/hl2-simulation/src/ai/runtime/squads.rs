//! Squads: membership, leaving and the squad events members share.

use super::super::conditions::{COND_HEAR_PLAYER, COND_SEE_PLAYER};
use super::super::relationships::Disposition;
use super::super::state::NpcState;
use super::{
    humanoid, AiClass, AiRuntime, PlayerState, SquadEvent, COND_SEE_ENEMY,
    COP_CHATTER_ASK_QUESTION, COP_CHATTER_WAIT_FOR_RESPONSE, PLAYER,
};
use crate::entities::Scene;
use crate::physics::Physics;
use glam::Vec3;
use modkit_core::World;

/// PLAYER_SQUADNAME (ai_basenpc.h).
const PLAYER_SQUAD_NAME: &str = "player_squad";
/// MAX_PLAYER_SQUAD (npc_citizen17.cpp).
const MAX_PLAYER_SQUAD: usize = 4;
/// SF_CITIZEN_NOT_COMMANDABLE (npc_citizen17.h).
const SF_CITIZEN_NOT_COMMANDABLE: u32 = 1 << 20;
/// SF_CITIZEN_FOLLOW (npc_citizen17.h).
const SF_CITIZEN_FOLLOW: u32 = 1 << 16;

impl AiRuntime {
    /// CAI_BaseNPC::InitSquad for NPCs in the world (map NPCs on the first tick, maker
    /// and runtime copies when they appear; hidden templates never join), and
    /// Event_Killed's RemoveFromSquad(death) -> NotifyDeadFriend for the killed.
    pub(super) fn update_squads(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        let ids: Vec<usize> = self.actors.keys().copied().collect();
        for id in ids {
            let state = &scene.states[id];
            let actor = &self.actors[&id];
            if state.killed {
                if let Some(name) = actor.squad.clone() {
                    self.remove_from_squad(id, &name, true, world, scene);
                }
                continue;
            }
            if actor.squad.is_none() && state.visible {
                if let Some(name) = actor.squad_name.clone() {
                    self.add_to_squad(id, &name, scene.time);
                }
            }
        }
        self.update_player_squad(world, scene, physics, player);
    }

    /// CAI_Squad::AddToSquad: join in order; a later member learns the first member's
    /// enemies (UpdateEnemyMemory informed by it, not first-hand).
    fn add_to_squad(&mut self, id: usize, name: &str, now: f64) {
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
            actor.squad = None;
            actor.squad_name = None;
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
                            actor.npc.enemy = Some(*enemy);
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
        self.init_player_followers(now);
        // gm_PlayerSquadEvaluateTimer (2 s), stateless on the fixed tick:
        // scene time crosses a 2 s boundary once per evaluation window.
        if now % 2.0 > 0.015 {
            return;
        }
        if player.dead || player.noclip {
            return;
        }
        let precriminal = scene.globals.is_on("gordon_precriminal");
        self.track_last_close(scene, &player, now);
        self.remove_stragglers(world, scene, physics, &player, now);
        self.autosquad(world, scene, physics, &player, precriminal, now);
    }

    /// FixupPlayerSquad's follow half: authored player-squad members start
    /// following (joined_at stamped once).
    fn init_player_followers(&mut self, now: f64) {
        let ids: Vec<usize> = self.actors.keys().copied().collect();
        for id in ids {
            let Some(actor) = self.actors.get_mut(&id) else {
                continue;
            };
            if actor.squad.as_deref() != Some(PLAYER_SQUAD_NAME) {
                continue;
            }
            if let AiClass::Humanoid(h) = &mut actor.class {
                if let Some(follow) = &mut h.follow {
                    if follow.joined_at == 0. {
                        follow.joined_at = now;
                    }
                    follow.was_in_squad = true;
                }
            }
        }
    }

    /// Citizen ids (CNPC_Citizen only: npc_citizen and subclasses here).
    fn citizen_ids(&self) -> Vec<usize> {
        self.actors
            .iter()
            .filter(|(_, a)| {
                matches!(&a.class, AiClass::Humanoid(h) if h.kind == humanoid::Kind::Companion { citizen: true })
            })
            .map(|(id, _)| *id)
            .collect()
    }

    fn track_last_close(&mut self, scene: &Scene, player: &PlayerState, now: f64) {
        for id in self.citizen_ids() {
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

    /// FVisible(player), approximated: a clear bullet trace to the player eye.
    fn player_visible(&self, physics: &Physics, from: Vec3, player: &PlayerState) -> bool {
        let eye = player.eye();
        let to = eye - from;
        let Some(dir) = to.try_normalize() else {
            return false;
        };
        match physics.bullet_ray(from, dir, to.length(), &[]) {
            None => true,
            Some(hit) => hit.entity == PLAYER || hit.position.distance(from) >= to.length() - 32.,
        }
    }

    fn citizen_eye(&self, world: &World, scene: &Scene, id: usize) -> Vec3 {
        scene.states[id].origin + Vec3::Z * crate::ai_hull::eye_height(world.entities[id].class())
    }

    /// RemoveFromPlayerSquad: leave the named squad and stop following
    /// (unless the citizen follows by spawnflag alone).
    fn leave_player_squad(&mut self, world: &World, scene: &mut Scene, id: usize) {
        self.remove_from_squad(id, PLAYER_SQUAD_NAME, false, world, scene);
        let flags: u32 = world
            .entities
            .get(id)
            .and_then(|e| e.get("spawnflags"))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        if let Some(AiClass::Humanoid(h)) = self.actors.get_mut(&id).map(|a| &mut a.class) {
            if let Some(follow) = &mut h.follow {
                follow.joined_at = 0.;
                follow.sf_follow = flags & SF_CITIZEN_FOLLOW != 0;
            }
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
            if self.player_visible(physics, self.citizen_eye(world, scene, id), player) {
                continue;
            }
            self.leave_player_squad(world, scene, id);
        }
    }

    /// CNPC_Citizen::CanJoinPlayerSquad (single-player only here).
    fn citizen_can_join(&self, world: &World, scene: &Scene, id: usize, precriminal: bool) -> bool {
        let Some(actor) = self.actors.get(&id) else {
            return false;
        };
        if scene.states[id].killed || scene.states[id].scripted_by.is_some() {
            return false;
        }
        if matches!(
            actor.npc.state,
            NpcState::Script | NpcState::Prone | NpcState::Dead
        ) {
            return false;
        }
        let flags: u32 = world.entities[id]
            .get("spawnflags")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        if flags & SF_CITIZEN_NOT_COMMANDABLE != 0 {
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
        // PlayerSquadCandidateSortFunc (medic preference not modeled: citizens
        // carry no medic flag here). Armed, then members, then newer members,
        // then closer.
        candidates.sort_by(|a, b| {
            let armed = |c: &SquadCandidate| self.actors[&c.id].weapon.is_some();
            match (armed(a), armed(b)) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => match (a.in_squad, b.in_squad) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    (true, true) => b.squad_index.cmp(&a.squad_index),
                    _ => a.dist_sq.total_cmp(&b.dist_sq),
                },
            }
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
            self.add_to_squad(candidate.id, PLAYER_SQUAD_NAME, now);
            if let Some(AiClass::Humanoid(h)) =
                self.actors.get_mut(&candidate.id).map(|a| &mut a.class)
            {
                if let Some(follow) = &mut h.follow {
                    follow.joined_at = now;
                    follow.was_in_squad = true;
                }
            }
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
                || (self.player_visible(physics, self.citizen_eye(world, scene, id), player)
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
                || !self.player_visible(physics, self.citizen_eye(world, scene, id), player)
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
}
