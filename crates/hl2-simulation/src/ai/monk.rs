//! The monk's isolated decisions and schedule definitions, based on the existing AI draft.
//! No actor or schedule registration here. See Source SDK game/server/hl2/npc_monk.cpp.
use super::conditions::COND_CAN_RANGE_ATTACK1;
use super::relationships::Class;
use super::schedule::{AiNpc, Context};
use super::state::NpcState;
use glam::Vec3;
use serde::Serialize;

/// Local schedules for the monk. Parsing them does not register them with the runtime.
pub const SCHEDULES: &[(&str, &str)] = &[
    (
        "SCHED_MONK_RANGE_ATTACK1",
        "Tasks TASK_STOP_MOVING 0 TASK_FACE_ENEMY 0 TASK_ANNOUNCE_ATTACK 1 TASK_RANGE_ATTACK1 0 \
         Interrupts COND_HEAVY_DAMAGE COND_ENEMY_OCCLUDED COND_HEAR_DANGER \
         COND_WEAPON_BLOCKED_BY_FRIEND COND_WEAPON_SIGHT_OCCLUDED",
    ),
    (
        "SCHED_MONK_BACK_AWAY_FROM_ENEMY",
        "Tasks TASK_STOP_MOVING 0 TASK_STORE_ENEMY_POSITION_IN_SAVEPOSITION 0 \
         TASK_FIND_BACKAWAY_FROM_SAVEPOSITION 0 TASK_WALK_PATH_TIMED 4.0 \
         TASK_WAIT_FOR_MOVEMENT 0 Interrupts COND_NEW_ENEMY COND_ENEMY_DEAD",
    ),
    (
        "SCHED_MONK_BACK_AWAY_AND_RELOAD",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_MONK_NORMAL_RELOAD TASK_STOP_MOVING 0 \
         TASK_STORE_ENEMY_POSITION_IN_SAVEPOSITION 0 TASK_FIND_BACKAWAY_FROM_SAVEPOSITION 0 \
         TASK_WALK_PATH_TIMED 2.0 TASK_WAIT_FOR_MOVEMENT 0 TASK_STOP_MOVING 0 TASK_RELOAD 0 \
         Interrupts COND_ENEMY_DEAD",
    ),
    (
        "SCHED_MONK_NORMAL_RELOAD",
        "Tasks TASK_STOP_MOVING 0 TASK_RELOAD 0 Interrupts COND_HEAR_DANGER",
    ),
];

/// A height advantage of this many units lets him stand his ground.
const STANDS_ABOVE: f32 = 24.;
const TOO_NEAR: f32 = 180.;
/// Zombie reach uses the horizontal distance.
const IN_REACH: f32 = 128.;
/// How long he keeps the gun up after a shot.
const GUN_UP: f64 = 4.;

/// Facts about the monk and the zombies currently pursuing him.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Monk {
    /// PerfectAccuracyOn makes every shot at a zombie aim for the head.
    pub perfect: bool,
    /// Annabelle has no round left.
    pub empty: bool,
    /// The zombies he sees that are after him, and those of them that can reach him.
    pub zombies: u32,
    pub in_reach: u32,
}

impl Monk {
    /// Count visible live zombies whose current enemy is the monk.
    pub fn count(&mut self, me: Vec3, after_me: impl Iterator<Item = Vec3>) {
        (self.zombies, self.in_reach) = (0, 0);
        for feet in after_me {
            self.zombies += 1;
            let distance_squared = (feet - me).truncate().length_squared();
            self.in_reach += u32::from(distance_squared <= IN_REACH * IN_REACH);
        }
    }

    /// Ask for help when surrounded or badly hurt in a fight.
    pub fn cries_for_help(&self, has_enemy: bool, health: f32) -> bool {
        self.in_reach >= 3 || has_enemy && health < 25.
    }

    /// Under the default headshot frequency, each shot at a zombie has a one-in-two chance.
    pub fn aims_at_head(&self, enemy: Class, roll: f32) -> bool {
        enemy == Class::Zombie && (self.perfect || roll < 0.5)
    }

    /// Called for a zombie kill. With an empty gun and more zombies coming he keeps quiet.
    pub fn talks_of_a_kill(&self, roll: f32) -> bool {
        !(self.empty && self.zombies >= 2) && (self.zombies == 1 || roll < 1. / 3.)
    }
}

/// Retreat when the enemy is close unless he stands well above it.
fn backs_away(ctx: &Context) -> bool {
    ctx.enemy.is_some_and(|(_, enemy)| {
        ctx.origin.z - enemy.z < STANDS_ABOVE && ctx.origin.distance(enemy) <= TOO_NEAR
    })
}

/// The gun stays up for four seconds after a shot or while an enemy is in range.
pub fn gun_up(state: NpcState, since_attack: f64, enemy_in_range: bool) -> bool {
    matches!(state, NpcState::Combat | NpcState::Alert) && (since_attack < GUN_UP || enemy_in_range)
}

pub fn translate<'a>(name: &'a str, ctx: &Context) -> &'a str {
    match name {
        // His first way of backing away failed.
        "SCHED_MOVE_AWAY_FAIL" => "SCHED_MONK_BACK_AWAY_FROM_ENEMY",
        // Make room before the next shot.
        "SCHED_RANGE_ATTACK1" if backs_away(ctx) => "SCHED_MOVE_AWAY",
        "SCHED_RANGE_ATTACK1" => "SCHED_MONK_RANGE_ATTACK1",
        "SCHED_HIDE_AND_RELOAD" | "SCHED_RELOAD" if backs_away(ctx) => {
            "SCHED_MONK_BACK_AWAY_AND_RELOAD"
        }
        "SCHED_HIDE_AND_RELOAD" => "SCHED_RELOAD",
        other => other,
    }
}

/// A failed retreat can leave him with a clear shot.
pub fn cornered(npc: &AiNpc, failed: &str) -> Option<&'static str> {
    (failed == "SCHED_MONK_BACK_AWAY_FROM_ENEMY" && npc.conditions.has(COND_CAN_RANGE_ATTACK1))
        .then_some("SCHED_MONK_RANGE_ATTACK1")
}

#[cfg(test)]
mod tests;
