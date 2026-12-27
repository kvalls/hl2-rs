//! The player gives way to NPCs that a script or a scene moves. Such an NPC walks as if the player
//! were not there (Source SDK server/ai_basenpc.cpp ShouldPlayerAvoid, ai_utils.cpp
//! CTraceFilterNav); while its box meets the player's it does not block them (SetPlayerAvoidState,
//! COLLISION_GROUP_NPC_ACTOR) and their own move steers them out of its way
//! (client/hl2/c_basehlplayer.cpp PerformClientSideObstacleAvoidance).
//!
//! Native (owned game, a recorded walk through d1_trainstation_01): on his way across the security
//! room Barney pushes the player from (-3464, -317) to (-3453, -384); the first of the train's
//! passengers to get off walks through a player in the doorway.
//!
//! Not modeled: the client does not draw an NPC that stands still while the player is inside it.
use super::{number, Scene};
use crate::npc::{ActorPose, Controller};
use crate::npc_probe::{Hull, NpcCollisionWorld, Query};
use crate::physics::Physics;
use glam::{Vec2, Vec3};
use modkit_core::movement::{Input, Player, TICK};
use modkit_core::World;

/// SF_NPC_ALTCOLLISION: the player gives way to this NPC in or out of a script.
const SF_ALTCOLLISION: u32 = 4096;
/// The NPCs looked at: any that could reach the player in a few ticks.
const NEAR: f32 = 128.;
/// AVOID_SPEED.
const AVOID_SPEED: f32 = 2000.;
/// cl_forwardspeed, cl_backspeed and cl_sidespeed: what a held key asks for.
const KEY_SPEED: f32 = 450.;
/// MASK_SOLID_BRUSHONLY.
const SOLID_BRUSHONLY: u32 = 0x1 | 0x4000 | 0x2 | 0x8;
/// sv_stepsize.
const STEP: f32 = 18.;

/// An NPC near the player.
#[derive(Clone, Copy, Debug)]
pub(in crate::entities) struct Near {
    entity: usize,
    feet: Vec3,
    /// How it moved in the last tick, per second.
    velocity: Vec3,
    forward: Vec3,
    /// IsMoving: it walks somewhere. A sequence that carries it along is not a walk.
    walking: bool,
    hull: Hull,
    /// m_bPerformAvoidance.
    passing: bool,
}

/// The player's box.
fn body(player: &Player) -> Hull {
    Hull {
        mins: Vec3::new(-16., -16., 0.),
        maxs: Vec3::new(16., 16., if player.crouched { 36. } else { 72. }),
    }
}

impl Near {
    fn meets(&self, player: &Player) -> bool {
        let body = body(player);
        let apart = (self.feet + self.hull.mins).cmpgt(player.feet + body.maxs)
            | (self.feet + self.hull.maxs).cmplt(player.feet + body.mins);
        !apart.any()
    }
    /// Which way the player goes to let it pass: to the side of its path they stand on, else the
    /// other side, else along with it, else through it.
    fn way_out(&self, world: &impl NpcCollisionWorld, player: &Player, radius: f32) -> Vec3 {
        let along = self.velocity.normalize_or_zero();
        let from_it = (player.feet - self.feet).normalize_or_zero();
        let clear = |way: Vec3| self.lets_past(world, player, way, radius * 2.);
        if along == Vec3::ZERO {
            if clear(-self.forward) {
                return -self.forward;
            }
        } else {
            let right = along.cross(Vec3::Z).normalize_or_zero();
            let side = if right.dot(from_it) > 0. {
                right
            } else {
                -right
            };
            if let Some(way) = [side, -side].into_iter().find(|way| clear(*way)) {
                return way;
            }
        }
        [along, -from_it]
            .into_iter()
            .find(|way| clear(*way))
            .unwrap_or(-along)
    }
    /// TestMove: `distance` that way there is floor, and whatever stops the player before it
    /// stops them out of the NPC's path.
    fn lets_past(
        &self,
        world: &impl NpcCollisionWorld,
        player: &Player,
        way: Vec3,
        distance: f32,
    ) -> bool {
        let query = Query {
            contents_mask: SOLID_BRUSHONLY,
            debris: true,
            ..Default::default()
        };
        let body = body(player);
        // Where the player gets to from `start`, and whether that is still in the NPC's path.
        let go = |start: Vec3| {
            let hit = world.npc_trace_hull(start, start + way * distance, body, query);
            let end = start + way * distance * hit.trace.fraction;
            let stopped =
                hit.trace.fraction < 1. && in_path(self.feet, self.velocity, end, distance);
            (end, stopped)
        };
        let (mut end, mut stopped) = go(player.feet);
        if stopped {
            let up = world.npc_trace_hull(player.feet, player.feet + Vec3::Z * STEP, body, query);
            (end, stopped) = go(player.feet + Vec3::Z * STEP * up.trace.fraction);
        }
        let point = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let drop = Vec3::Z * body.maxs.z * 2.;
        !stopped
            && world
                .npc_trace_hull(end, end - drop, point, query)
                .trace
                .fraction
                < 1.
    }
}

/// Whether something at `from` that moves at `velocity` comes within `radius` of `at`; anything
/// that does not move is in the way.
fn in_path(from: Vec3, velocity: Vec3, at: Vec3, radius: f32) -> bool {
    let along = velocity.normalize_or_zero();
    let to = at - from;
    let ahead = to.dot(along);
    let beside = to.length_squared() - ahead * ahead;
    let half = radius * radius - beside;
    along == Vec3::ZERO || half >= 0. && ahead + half.sqrt() >= 0.
}

impl Scene {
    /// ShouldPlayerAvoid: a script or a scene has the NPC, or it always passes.
    fn player_avoids(&self, world: &World, id: usize) -> bool {
        self.ai_scripted(id)
            || number(&world.entities[id], "spawnflags", 0.) as u32 & SF_ALTCOLLISION != 0
    }
    /// Before the NPCs move: those the player gives way to do not see them.
    pub(crate) fn overlook_player(&self, world: &World, controller: &mut Controller) {
        for near in &self.scene_actors.near {
            controller.overlook_player(near.entity, self.player_avoids(world, near.entity));
        }
    }
    /// SetPlayerAvoidState, once the NPCs moved from `poses`; without a player on foot nobody is
    /// in the way.
    pub(crate) fn meet_player(
        &mut self,
        world: &World,
        (controller, physics): (&mut Controller, &mut Physics),
        poses: &[ActorPose],
        player: Option<&Player>,
    ) {
        let mut near = std::mem::take(&mut self.scene_actors.near);
        let close = |feet: Vec3| {
            player.is_some_and(|p| (feet - p.feet).abs().cmplt(Vec3::splat(NEAR)).all())
        };
        near.retain(|n| {
            let stays = close(self.states[n.entity].origin) && !self.states[n.entity].killed;
            if !stays {
                controller.overlook_player(n.entity, false);
            }
            stays
        });
        for pose in poses {
            let state = &self.states[pose.entity];
            let (Some(player), Some(hull)) = (
                player.filter(|_| close(state.origin)),
                controller.actor_hull(pose.entity),
            ) else {
                continue;
            };
            let known = near.iter().position(|n| n.entity == pose.entity);
            let before = known.map_or(pose.feet, |i| near[i].feet);
            let mut now = Near {
                entity: pose.entity,
                feet: state.origin,
                velocity: (state.origin - before) / TICK,
                forward: state.rotation * Vec3::X,
                walking: controller.is_walking(pose.entity),
                hull,
                passing: known.is_some_and(|i| near[i].passing),
            };
            let moves = now.walking || now.velocity != Vec3::ZERO;
            let body = body(player);
            let (low, high) = (player.feet + body.mins, player.feet + body.maxs);
            let bones = physics.followers_meet(pose.entity, low, high);
            now.passing = (now.meets(player) || bones)
                && (now.passing || moves && self.player_avoids(world, pose.entity));
            match known {
                Some(i) => near[i] = now,
                None => near.push(now),
            }
        }
        let mut passed: Vec<usize> = near
            .iter()
            .filter(|n| n.passing)
            .map(|n| n.entity)
            .collect();
        passed.extend((physics.follower_ids()).filter(|id| self.states[*id].player_goes_through));
        physics.player_passes(passed.into_iter());
        self.scene_actors.near = near;
    }
    /// PerformClientSideObstacleAvoidance: the player's input with what it takes to get out of
    /// the way of the NPCs that pass.
    pub fn give_way(&self, input: Input, player: &Player, world: &impl NpcCollisionWorld) -> Input {
        let mut passing = self
            .scene_actors
            .near
            .iter()
            .filter(|n| n.passing)
            .peekable();
        if passing.peek().is_none() {
            return input;
        }
        let speed = player.velocity.truncate().length();
        // Faster than 150 it looks further ahead.
        let mut radius = 0.7 * Vec2::splat(32.).length() * (speed.min(2048.) / 150.).max(1.);
        let tries = input.forward != 0. || input.side != 0.;
        if tries {
            radius *= 1.3;
        }
        let ahead = Vec3::new(input.yaw.cos(), input.yaw.sin(), 0.);
        let right = Vec3::new(input.yaw.sin(), -input.yaw.cos(), 0.);
        let goes = player.velocity.normalize_or_zero();
        let mut push = Vec2::ZERO;
        for npc in passing {
            let to_it = npc.feet - player.feet;
            let size = (npc.hull.maxs - npc.hull.mins).truncate();
            let outside = to_it.truncate().length() > 0.5 * size.length();
            if to_it.length() > radius || !npc.walking && outside {
                continue;
            }
            let way = npc.way_out(world, player, radius);
            let same = npc.velocity.normalize_or_zero().dot(goes) > 0.;
            let sideways = match (same && to_it.normalize_or_zero().dot(goes) > 0., tries) {
                (true, _) => 0.1,
                (false, true) => 6.,
                (false, false) => 2.,
            };
            push += Vec2::new(ahead.dot(way), sideways * right.dot(way)) * AVOID_SPEED;
        }
        let wish = Vec2::new(input.forward, input.side) * KEY_SPEED + push;
        // The larger of the two is as much as a key gives.
        let scale =
            (KEY_SPEED / wish.abs().max_element().max(KEY_SPEED)) / player.max_speed(&input);
        Input {
            forward: wish.x * scale,
            side: wish.y * scale,
            ..input
        }
    }
}

#[cfg(test)]
mod tests;
