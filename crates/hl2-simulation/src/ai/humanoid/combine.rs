//! What a Combine soldier does (SDK npc_combine.cpp SelectSchedule, SelectCombatSchedule,
//! TranslateSchedule). A squad has two places to shoot from at one enemy, one to throw a grenade
//! and one to keep watch; whoever has none takes cover.
use super::super::conditions::{
    COND_CAN_MELEE_ATTACK1, COND_CAN_RANGE_ATTACK1, COND_ENEMY_DEAD, COND_ENEMY_OCCLUDED,
    COND_HEAR_DANGER, COND_HEAR_MOVE_AWAY, COND_HEAR_PHYSICS_DANGER, COND_HEAVY_DAMAGE,
    COND_LIGHT_DAMAGE, COND_LOW_PRIMARY_AMMO, COND_NEW_ENEMY, COND_NO_PRIMARY_AMMO, COND_SEE_ENEMY,
    COND_TOO_FAR_TO_ATTACK, COND_WEAPON_HAS_LOS,
};
use super::super::metropolice::{CopRequest, PLAYER};
use super::super::schedule::{
    base_select_schedule, AiNpc, Context, Motor, TaskArg, TaskStatus, MEMORY_INCOVER,
};
use super::super::squad::{ATTACK_SLOTS, LAST_SHARED_SQUADSLOT, SLOT_ATTACK1};
use super::super::state::NpcState;
use super::{Humanoid, COND_COMBINE_ATTACK_SLOT_AVAILABLE, COND_COMBINE_ON_FIRE};
use glam::Vec3;
use std::ops::RangeInclusive;

pub(super) const WAIT_IN_COVER: &str = "SCHED_COMBINE_WAIT_IN_COVER";
pub(super) const SIGNAL: &str = "SCHED_COMBINE_SIGNAL_SUPPRESS";
/// MIN_SIGNAL_DIST.
const SIGNALS_FROM: f32 = 256.;
/// SQUAD_SLOT_GRENADE1 and SQUAD_SLOT_OVERWATCH.
const SLOT_GRENADE: RangeInclusive<i32> = LAST_SHARED_SQUADSLOT..=LAST_SHARED_SQUADSLOT;
const SLOT_OVERWATCH: RangeInclusive<i32> = LAST_SHARED_SQUADSLOT + 3..=LAST_SHARED_SQUADSLOT + 3;
/// Farther than this from a hidden enemy nobody waits in cover.
const WAITS_WITHIN: f32 = 3000.;
/// An enemy known for less is a first contact.
const FIRST_CONTACT: f64 = 3.;

/// TASK_PLAY_SEQUENCE_FACE_ENEMY: he turns to the enemy while he gives the sign.
pub(super) fn signal_task(
    run: bool,
    npc: &mut AiNpc,
    (task, arg): (&str, &TaskArg),
    ctx: &Context,
    motor: &mut dyn Motor,
) -> Option<TaskStatus> {
    let TaskArg::Activity(activity) = arg else {
        return None;
    };
    if task != "TASK_PLAY_SEQUENCE_FACE_ENEMY" {
        return None;
    }
    if !run {
        npc.activity = activity.clone();
        motor.set_activity(activity);
        return Some(TaskStatus::Running);
    }
    if let Some((_, enemy)) = ctx.enemy {
        motor.face(super::super::schedule::Goal::Position(enemy));
    }
    Some(if motor.activity_finished() {
        TaskStatus::Complete
    } else {
        TaskStatus::Running
    })
}

/// SelectFailSchedule: without cover from an enemy two others shoot at, he runs at it.
pub(super) fn rushes(npc: &AiNpc, failed: &str) -> bool {
    failed == "SCHED_COMBINE_TAKE_COVER1"
        && npc.slots.squadded()
        && npc.slots.occupied(ATTACK_SLOTS)
        && npc.conditions.has(COND_SEE_ENEMY)
}

/// GatherConditions: one who waits in cover takes a slot as soon as it is free.
pub(in crate::ai) fn gather_conditions(npc: &mut AiNpc, burning: bool) {
    let waits = npc.schedule.as_deref() == Some(WAIT_IN_COVER);
    let slot = npc.state == NpcState::Combat && waits && npc.slots.occupy(ATTACK_SLOTS);
    for (condition, met) in [
        (COND_COMBINE_ATTACK_SLOT_AVAILABLE, slot),
        // PrescheduleThink's, while IsOnFire.
        (COND_COMBINE_ON_FIRE, burning),
    ] {
        if met {
            npc.conditions.set(condition);
        } else {
            npc.conditions.clear(condition);
        }
    }
}

impl Humanoid {
    /// CNPC_Combine::SelectSchedule.
    pub(super) fn select_combine(&mut self, npc: &mut AiNpc, ctx: &Context) -> String {
        // CNPC_Combine::SelectSchedule: burning comes first (after rappelling).
        if npc.conditions.has(COND_COMBINE_ON_FIRE) {
            return "SCHED_COMBINE_BURNING_STAND".into();
        }
        if npc.state != NpcState::Script {
            // At a gun he only ever holds its pose, so no danger moves him.
            let at_gun = self.gunner.mounted;
            if npc.conditions.has(COND_HEAR_MOVE_AWAY) && !at_gun {
                return "SCHED_MOVE_AWAY".into();
            }
            if !matches!(npc.state, NpcState::Dead | NpcState::Prone) && !at_gun {
                if npc.conditions.has(COND_HEAR_PHYSICS_DANGER) {
                    return "SCHED_FLINCH_PHYSICS".into();
                }
                // A danger sound: "COMBINE_DANGER" and cover (the approaching-danger
                // face-ideal-yaw case needs danger-approach sound contexts).
                if npc.conditions.has(COND_HEAR_DANGER) && ctx.best_sound.is_some() {
                    self.requests.push(CopRequest::Sentence("COMBINE_DANGER"));
                    return "SCHED_TAKE_COVER_FROM_BEST_SOUND".into();
                }
            }
            if let Some(schedule) = self.behavior_select(npc, ctx) {
                return schedule;
            }
        }
        match npc.state {
            NpcState::Idle | NpcState::Alert => {
                // Hurt by an unseen danger: SCHED_TAKE_COVER_FROM_ORIGIN (the danger
                // memory's facing test is not modeled). Combat sounds investigate only as
                // a squad's nearest member; patrols need m_bShouldPatrol.
                if (npc.conditions.has(COND_LIGHT_DAMAGE) || npc.conditions.has(COND_HEAVY_DAMAGE))
                    && npc.enemy.is_none()
                {
                    return "SCHED_TAKE_COVER_FROM_ORIGIN".into();
                }
            }
            NpcState::Combat => {
                if let Some(schedule) = self.combine_combat(npc, ctx) {
                    return schedule;
                }
            }
            _ => {}
        }
        base_select_schedule(npc, ctx, self.armed)
    }
    /// CNPC_Combine::SelectCombatSchedule (no kick, crouch or physcannon charge).
    fn combine_combat(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<String> {
        let c = npc.conditions;
        if c.has(COND_ENEMY_DEAD) {
            return None;
        }
        if c.has(COND_NEW_ENEMY) && npc.slots.squadded() {
            if let Some(schedule) = self.meet_enemy(npc, ctx) {
                return Some(schedule.into());
            }
        }
        if (c.has(COND_NO_PRIMARY_AMMO) || c.has(COND_LOW_PRIMARY_AMMO))
            && !c.has(COND_CAN_MELEE_ATTACK1)
        {
            return Some("SCHED_HIDE_AND_RELOAD".into());
        }
        // A standing soldier hit runs for cover (the 50% crouch needs crouching).
        if c.has(COND_LIGHT_DAMAGE) && npc.enemy.is_some() {
            return Some("SCHED_TAKE_COVER_FROM_ENEMY".into());
        }
        // SelectScheduleAttack.
        if c.has(COND_CAN_MELEE_ATTACK1) {
            return Some("SCHED_MELEE_ATTACK1".into());
        }
        if c.has(COND_CAN_RANGE_ATTACK1) {
            let schedule = if npc.slots.occupy(ATTACK_SLOTS) {
                "SCHED_RANGE_ATTACK1"
            } else if self.can_grenade_enemy(true) && npc.slots.occupy(SLOT_GRENADE) {
                "SCHED_RANGE_ATTACK2"
            } else {
                "SCHED_TAKE_COVER_FROM_ENEMY"
            };
            return Some(schedule.into());
        }
        // The flush: an enemy out of sight for at most 3 s and within 256 units of where it
        // was last seen gets a grenade (CanGrenadeEnemy(false): its last seen position).
        if !c.has(COND_SEE_ENEMY)
            && self.flush_window
            && self.can_grenade_enemy(false)
            && npc.slots.occupy(SLOT_GRENADE)
        {
            return Some("SCHED_RANGE_ATTACK2".into());
        }
        if c.has(COND_ENEMY_OCCLUDED) {
            // Two of a squad break the enemy's cover, and whoever is far off comes nearer; the
            // others wait in theirs until a slot is free.
            let far = |at: Vec3| at.distance(ctx.origin) > WAITS_WITHIN;
            if npc.slots.occupy(ATTACK_SLOTS) || ctx.enemy.is_some_and(|(_, at)| far(at)) {
                return Some("SCHED_ESTABLISH_LINE_OF_FIRE".into());
            }
            npc.memory.insert(MEMORY_INCOVER.into());
            return Some(WAIT_IN_COVER.into());
        }
        if c.has(COND_SEE_ENEMY) && !c.has(COND_CAN_RANGE_ATTACK1) {
            if c.has(COND_TOO_FAR_TO_ATTACK) && npc.slots.occupy(ATTACK_SLOTS) {
                return Some("SCHED_COMBINE_PRESS_ATTACK".into());
            }
            return Some("SCHED_COMBINE_ASSAULT".into());
        }
        None
    }
    /// SCHED_COMBINE_SUPPRESS: who meets the player for the first time, and not too near, waves his
    /// squad on before he shoots.
    fn opens_fire(&mut self, npc: &AiNpc, ctx: &Context) -> &'static str {
        let away = ctx.enemy.map_or(0., |(_, at)| at.distance(ctx.origin));
        if npc.enemy != Some(PLAYER) || self.signalled || away < SIGNALS_FROM {
            return "SCHED_COMBINE_SUPPRESS";
        }
        self.signalled = true;
        SIGNAL
    }
    /// SelectCombatSchedule's new enemy, in a squad: the first who can shoots at once, the leader
    /// shoots too or keeps watch, the others throw, press on or take cover.
    fn meet_enemy(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<&'static str> {
        let c = npc.conditions;
        let shoots = c.has(COND_CAN_RANGE_ATTACK1);
        if shoots && npc.slots.occupy(SLOT_ATTACK1..=SLOT_ATTACK1) {
            return Some(self.opens_fire(npc, ctx));
        }
        if npc.slots.leads() {
            if shoots && npc.slots.occupy(ATTACK_SLOTS) {
                return Some("SCHED_RANGE_ATTACK1");
            }
            let watches = c.has(COND_WEAPON_HAS_LOS)
                && npc.slots.occupied(ATTACK_SLOTS)
                && npc.slots.occupy(SLOT_OVERWATCH);
            return watches.then_some("SCHED_COMBINE_ENTER_OVERWATCH");
        }
        if c.has(COND_SEE_ENEMY) && self.can_grenade_enemy(true) && npc.slots.occupy(SLOT_GRENADE) {
            return Some("SCHED_RANGE_ATTACK2");
        }
        let met = npc.enemies.find(npc.enemy).map(|e| e.time_first_seen);
        let first_contact = met.is_some_and(|at| ctx.now - at < FIRST_CONTACT);
        if !first_contact && npc.slots.occupy(ATTACK_SLOTS) {
            return Some(if self.random_int(0, 100) < 60 {
                "SCHED_ESTABLISH_LINE_OF_FIRE"
            } else {
                "SCHED_COMBINE_PRESS_ATTACK"
            });
        }
        Some("SCHED_TAKE_COVER_FROM_ENEMY")
    }

    /// CNPC_Combine::TranslateSchedule.
    pub(super) fn translate_combine(&mut self, name: &str, npc: &mut AiNpc) -> String {
        let c = npc.conditions;
        match name {
            // The 50% grenade cover needs COND_CAN_RANGE_ATTACK2 (no grenades yet).
            "SCHED_TAKE_COVER_FROM_ENEMY" => "SCHED_COMBINE_TAKE_COVER1".into(),
            "SCHED_TAKE_COVER_FROM_BEST_SOUND" => "SCHED_COMBINE_TAKE_COVER_FROM_BEST_SOUND".into(),
            "SCHED_COMBINE_TAKECOVER_FAILED" => {
                if c.has(COND_CAN_RANGE_ATTACK1) && npc.slots.occupy(ATTACK_SLOTS) {
                    self.translate_combine("SCHED_RANGE_ATTACK1", npc)
                } else {
                    self.translate_combine("SCHED_FAIL", npc)
                }
            }
            "SCHED_FAIL_ESTABLISH_LINE_OF_FIRE" => {
                if c.has(COND_SEE_ENEMY) {
                    self.translate_combine("SCHED_TAKE_COVER_FROM_ENEMY", npc)
                } else if !self.assault.as_ref().is_some_and(|a| a.active()) {
                    self.translate_combine("SCHED_COMBINE_PATROL", npc)
                } else {
                    name.into()
                }
            }
            "SCHED_COMBINE_ASSAULT" => "SCHED_COMBINE_ASSAULT".into(),
            // An elite that could put a combine ball at the enemy's last known position.
            "SCHED_ESTABLISH_LINE_OF_FIRE" => {
                if self.can_alt_fire_enemy() {
                    "SCHED_COMBINE_AR2_ALTFIRE".into()
                } else {
                    "SCHED_COMBINE_ESTABLISH_LINE_OF_FIRE".into()
                }
            }
            // "If I COULD throw a grenade and I need to reload, 20% chance I'll throw a
            // grenade before I hide to reload" (CanGrenadeEnemy() at the last known position).
            "SCHED_HIDE_AND_RELOAD" => {
                if self.can_grenade_enemy(true) && self.random_int(0, 100) < 20 {
                    "SCHED_COMBINE_GRENADE_AND_RELOAD".into()
                } else {
                    "SCHED_COMBINE_HIDE_AND_RELOAD".into()
                }
            }
            // The NPC weapons have no bits_CAP_WEAPON_RANGE_ATTACK2: the innate toss.
            "SCHED_RANGE_ATTACK2" => "SCHED_COMBINE_RANGE_ATTACK2".into(),
            "SCHED_RANGE_ATTACK1" => {
                if c.has(COND_NO_PRIMARY_AMMO) || c.has(COND_LOW_PRIMARY_AMMO) {
                    npc.slots.vacate();
                    self.translate_combine("SCHED_HIDE_AND_RELOAD", npc)
                } else if self.can_alt_fire_enemy() {
                    "SCHED_COMBINE_AR2_ALTFIRE".into()
                } else {
                    "SCHED_COMBINE_RANGE_ATTACK1".into()
                }
            }
            "SCHED_FAIL" => {
                if npc.enemy.is_some() {
                    "SCHED_COMBINE_COMBAT_FAIL".into()
                } else {
                    "SCHED_FAIL".into()
                }
            }
            "SCHED_COMBINE_PATROL" => {
                if npc.enemy.is_some() {
                    "SCHED_COMBINE_PATROL_ENEMY".into()
                } else {
                    "SCHED_COMBINE_PATROL".into()
                }
            }
            other => other.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Kind;
    use super::*;
    use crate::ai::conditions::{Cond, Conditions};
    use crate::ai::squad::Squad;

    const ENEMY: usize = 9;

    /// What each of three soldiers chooses, one after the other, with these conditions.
    fn choices(
        soldiers: &mut [(Humanoid, AiNpc)],
        squad: &mut Squad,
        (now, enemy): (f64, f32),
        conditions: &[Cond],
    ) -> Vec<String> {
        let ctx = Context {
            now,
            enemy: Some((ENEMY, Vec3::X * enemy)),
            ..Default::default()
        };
        let turn = |(member, (mind, npc)): (usize, &mut (Humanoid, AiNpc))| {
            npc.conditions = Conditions::of(conditions);
            npc.slots.look(Some(squad), (member, npc.enemy));
            npc.slots.vacate();
            let chosen = mind.combine_combat(npc, &ctx).unwrap_or_default();
            npc.slots.report(Some(squad), (member, npc.enemy));
            chosen
        };
        soldiers.iter_mut().enumerate().map(turn).collect()
    }

    #[test]
    fn who_meets_the_player_first_waves_once() {
        let mut soldier = Humanoid::new(Kind::Combine, true, 7);
        let mut npc = AiNpc::new(1);
        let mut opens = |enemy: usize, away: f32| {
            npc.enemy = Some(enemy);
            let ctx = Context {
                enemy: Some((enemy, Vec3::X * away)),
                ..Default::default()
            };
            soldier.opens_fire(&npc, &ctx)
        };
        assert_eq!(opens(ENEMY, 500.), "SCHED_COMBINE_SUPPRESS");
        assert_eq!(opens(PLAYER, 200.), "SCHED_COMBINE_SUPPRESS");
        assert_eq!(opens(PLAYER, 500.), SIGNAL);
        assert_eq!(opens(PLAYER, 500.), "SCHED_COMBINE_SUPPRESS");
    }

    #[test]
    fn a_squad_shares_two_places_to_shoot_from() {
        let mut squad = Squad::new("soldiers");
        let mut soldiers: Vec<(Humanoid, AiNpc)> = (0..3)
            .map(|member| {
                squad.add(member);
                let mut npc = AiNpc::new(member);
                (npc.state, npc.enemy) = (NpcState::Combat, Some(ENEMY));
                npc.enemies
                    .update(Some(ENEMY), Vec3::X * 500., 0., true, 0.);
                (Humanoid::new(Kind::Combine, true, 7), npc)
            })
            .collect();
        let mut chosen =
            |at, conditions: &[Cond]| choices(&mut soldiers, &mut squad, at, conditions);
        let (seen, shoot) = (COND_SEE_ENEMY, COND_CAN_RANGE_ATTACK1);
        let (attack, cover) = ("SCHED_RANGE_ATTACK1", "SCHED_TAKE_COVER_FROM_ENEMY");
        // A first contact: one opens fire at once, the others take cover.
        assert_eq!(
            chosen((1., 500.), &[COND_NEW_ENEMY, seen, shoot]),
            ["SCHED_COMBINE_SUPPRESS", cover, cover]
        );
        assert_eq!(chosen((9., 500.), &[seen, shoot]), [attack, attack, cover]);
        // Out of sight: two go and look, the third waits, unless he is far away.
        let look = "SCHED_ESTABLISH_LINE_OF_FIRE";
        assert_eq!(
            chosen((9., 500.), &[COND_ENEMY_OCCLUDED]),
            [look, look, WAIT_IN_COVER]
        );
        assert_eq!(chosen((9., 3500.), &[COND_ENEMY_OCCLUDED]), [look; 3]);
        // Too far to hit.
        let press = "SCHED_COMBINE_PRESS_ATTACK";
        assert_eq!(
            chosen((9., 2500.), &[seen, COND_TOO_FAR_TO_ATTACK]),
            [press, press, "SCHED_COMBINE_ASSAULT"]
        );
        // The third waits in cover; a slot given back is his.
        let (mut first, mut third) = (soldiers.remove(0).1, soldiers.remove(1).1);
        third.schedule = Some(WAIT_IN_COVER.into());
        let mut waits = |squad: &mut Squad| {
            third.slots.look(Some(squad), (2, Some(ENEMY)));
            gather_conditions(&mut third, false);
            third.conditions.has(COND_COMBINE_ATTACK_SLOT_AVAILABLE)
        };
        assert!(!waits(&mut squad));
        first.slots.vacate();
        first.slots.report(Some(&mut squad), (0, Some(ENEMY)));
        assert!(waits(&mut squad));
    }
}
