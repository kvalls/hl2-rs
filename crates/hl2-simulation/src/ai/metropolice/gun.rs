//! A cop with a gun in combat (SDK npc_metropolice.cpp SelectCombatSchedule and the schedules it
//! names): shoots, comes nearer while the gun rests, charges with a pistol, goes where he can see
//! his enemy. Two of a squad shoot at one enemy at a time, and none for longer than some
//! seconds; who has a manhack throws it at a new enemy, or when he gets no slot. Not here: cover after a fifth of his health in three seconds, bursts and airboats.

use super::manhacks::{Manhacks, DEPLOY};
use super::{Context, Motor, Schedule, Schedules, TaskArg, TaskStatus};
use crate::ai::conditions::{
    COND_CAN_RANGE_ATTACK1, COND_ENEMY_OCCLUDED, COND_LOW_PRIMARY_AMMO, COND_NEW_ENEMY,
    COND_NO_PRIMARY_AMMO, COND_TOO_CLOSE_TO_ATTACK,
};
use crate::ai::schedule::{AiNpc, MoveStatus};
use crate::ai::squad::{ATTACK_SLOTS, LAST_SHARED_SQUADSLOT};
use serde::Serialize;

const ADVANCE: &str = "SCHED_METROPOLICE_ADVANCE";
const CHARGE: &str = "SCHED_METROPOLICE_CHARGE";
pub(super) const LINE_OF_FIRE: &str = "SCHED_METROPOLICE_ESTABLISH_LINE_OF_FIRE";
/// A charge starts from farther away than this.
const CHARGE_FROM: f32 = 300.;
/// m_NextChargeTimer.Set(3, 7).
const CHARGE_EVERY: (f64, f64) = (3., 7.);
/// SQUAD_SLOT_POLICE_CHARGE_ENEMY: one of a squad charges.
const SLOT_CHARGE: i32 = LAST_SHARED_SQUADSLOT;
/// m_TimeYieldShootSlot.Set(2, 6): how long he shoots from one slot.
const YIELD_AFTER: (f64, f64) = (2., 6.);

/// The charge's COND_METROPOLICE_PLAYER_TOO_CLOSE is among the cop's custom interrupts.
const SCHEDULES: &[(&str, &str)] = &[
    (
        ADVANCE,
        "Tasks TASK_STOP_MOVING 0 TASK_SET_ACTIVITY ACTIVITY:ACT_IDLE_ANGRY TASK_FACE_ENEMY 0 \
         TASK_WAIT_FACE_ENEMY 1 TASK_WAIT_FACE_ENEMY_RANDOM 3 TASK_GET_PATH_TO_ENEMY_LOS 0 \
         TASK_RUN_PATH 0 TASK_WAIT_FOR_MOVEMENT 0 TASK_SET_ACTIVITY ACTIVITY:ACT_IDLE_ANGRY \
         TASK_FACE_ENEMY 0 Interrupts COND_CAN_RANGE_ATTACK1 COND_ENEMY_DEAD",
    ),
    (
        CHARGE,
        "Tasks TASK_STOP_MOVING 0 TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_METROPOLICE_ADVANCE \
         TASK_STORE_LASTPOSITION 0 TASK_GET_CHASE_PATH_TO_ENEMY 300 TASK_RUN_PATH_FOR_UNITS 150 \
         TASK_STOP_MOVING 1 TASK_FACE_ENEMY 0 Interrupts COND_NEW_ENEMY COND_ENEMY_DEAD \
         COND_LOST_ENEMY COND_CAN_MELEE_ATTACK1 COND_CAN_MELEE_ATTACK2 COND_HEAR_DANGER",
    ),
    (
        LINE_OF_FIRE,
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_FAIL_ESTABLISH_LINE_OF_FIRE \
         TASK_FACE_ENEMY 0 TASK_SET_TOLERANCE_DISTANCE 48 TASK_GET_PATH_TO_ENEMY_LKP_LOS 0 \
         TASK_SPEAK_SENTENCE 6 TASK_RUN_PATH 0 TASK_METROPOLICE_RESET_LEDGE_CHECK_TIME 0 \
         TASK_WAIT_FOR_MOVEMENT 0 TASK_SET_SCHEDULE SCHEDULE:SCHED_COMBAT_FACE \
         Interrupts COND_NEW_ENEMY COND_ENEMY_DEAD COND_CAN_RANGE_ATTACK1 COND_CAN_RANGE_ATTACK2 \
         COND_CAN_MELEE_ATTACK1 COND_CAN_MELEE_ATTACK2 COND_HEAR_DANGER COND_HEAVY_DAMAGE",
    ),
];

pub(super) fn add_schedules(schedules: &mut Schedules) {
    for (name, text) in SCHEDULES {
        let schedule = Schedule::parse(name, text).expect("gun cop schedule");
        schedules.0.insert((*name).into(), schedule);
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Gun {
    /// m_NextChargeTimer.
    next_charge: f64,
    /// m_LastShootSlot and m_TimeYieldShootSlot.
    shot_from: Option<i32>,
    yields_at: f64,
}

fn between((low, high): (f64, f64), ctx: &Context) -> f64 {
    ctx.now + low + (high - low) * f64::from(ctx.random)
}

impl Gun {
    /// SelectCombatSchedule from COND_CAN_RANGE_ATTACK1 on.
    pub(super) fn select(
        &mut self,
        npc: &mut AiNpc,
        ctx: &Context,
        manhacks: &Manhacks,
    ) -> &'static str {
        // SelectScheduleNewEnemy.
        if npc.conditions.has(COND_NEW_ENEMY) && manhacks.deploys(npc) {
            return DEPLOY;
        }
        let has = |condition| npc.conditions.has(condition);
        let regulator = npc.shot_regulator.as_ref();
        let rests = regulator.is_some_and(|r| r.is_in_rest_interval(ctx.now));
        if has(COND_CAN_RANGE_ATTACK1) {
            return if rests {
                ADVANCE
            } else {
                self.attack(npc, ctx, manhacks)
            };
        }
        if has(COND_TOO_CLOSE_TO_ATTACK) {
            return "SCHED_BACK_AWAY_FROM_ENEMY";
        }
        if has(COND_LOW_PRIMARY_AMMO) || has(COND_NO_PRIMARY_AMMO) {
            return "SCHED_HIDE_AND_RELOAD";
        }
        if has(COND_ENEMY_OCCLUDED) {
            return LINE_OF_FIRE;
        }
        // SelectScheduleNoDirectEnemy.
        if manhacks.deploys(npc) {
            return DEPLOY;
        }
        "SCHED_METROPOLICE_CHASE_ENEMY"
    }

    /// SelectRangeAttackSchedule: whoever gets no slot to shoot from advances.
    fn attack(&mut self, npc: &mut AiNpc, ctx: &Context, manhacks: &Manhacks) -> &'static str {
        if ATTACK_SLOTS
            .into_iter()
            .any(|slot| self.enter(slot, npc, ctx))
        {
            return "SCHED_RANGE_ATTACK1";
        }
        self.shot_from = None;
        if manhacks.deploys(npc) {
            return DEPLOY;
        }
        ADVANCE
    }

    /// TryToEnterPistolSlot: after his time in one slot he leaves it to another.
    fn enter(&mut self, slot: i32, npc: &mut AiNpc, ctx: &Context) -> bool {
        let new = self.shot_from != Some(slot);
        if !(new || ctx.now < self.yields_at) || !npc.slots.occupy(slot..=slot) {
            return false;
        }
        if new {
            self.yields_at = between(YIELD_AFTER, ctx);
            self.shot_from = Some(slot);
        }
        true
    }

    /// TranslateSchedule's SCHED_METROPOLICE_ADVANCE: a pistol cop charges now and then.
    pub(super) fn translate(
        &mut self,
        name: &str,
        npc: &mut AiNpc,
        ctx: &Context,
    ) -> Option<&'static str> {
        let pistol = npc.shot_regulator.is_some();
        if name != ADVANCE || !pistol || ctx.now < self.next_charge {
            return None;
        }
        let far = (ctx.enemy).is_some_and(|(_, at)| at.distance(ctx.origin) > CHARGE_FROM);
        (far && npc.slots.occupy(SLOT_CHARGE..=SLOT_CHARGE)).then(|| {
            self.next_charge = between(CHARGE_EVERY, ctx);
            CHARGE
        })
    }
}

/// TASK_RUN_PATH_FOR_UNITS: runs until he is `arg` units from where he set out.
pub(super) fn start_task(npc: &mut AiNpc, task: &str, motor: &mut dyn Motor) -> Option<TaskStatus> {
    (task == "TASK_RUN_PATH_FOR_UNITS").then(|| {
        npc.activity = "ACT_RUN".into();
        motor.set_movement_activity("ACT_RUN");
        TaskStatus::Running
    })
}

pub(super) fn run_task(
    npc: &AiNpc,
    (task, arg): (&str, &TaskArg),
    ctx: &Context,
    motor: &mut dyn Motor,
) -> Option<TaskStatus> {
    (task == "TASK_RUN_PATH_FOR_UNITS").then(|| {
        let from = npc.last_position.unwrap_or(ctx.origin);
        let gone = (ctx.origin - from).truncate().length();
        let stands = matches!(motor.movement(), MoveStatus::Idle | MoveStatus::Arrived);
        if gone > arg.number() || stands {
            TaskStatus::Complete
        } else {
            TaskStatus::Running
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::conditions::{Cond, COND_SEE_ENEMY};
    use crate::ai::metropolice::CopRequest;
    use crate::ai::squad::Squad;
    use crate::npc_weapons::{builtin, RegulatorRule, ShotRegulator};
    use glam::Vec3;

    fn cop(conditions: &[Cond]) -> AiNpc {
        let spec = builtin("weapon_smg1").and_then(|d| d.fire).unwrap();
        let regulator = ShotRegulator::for_weapon(&spec, RegulatorRule::Weapon, 0., 7);
        let mut npc = AiNpc::new(1);
        npc.shot_regulator = Some(regulator);
        for condition in conditions {
            npc.conditions.set(*condition);
        }
        npc
    }
    fn at(now: f64, enemy: f32) -> Context {
        Context {
            now,
            enemy: Some((1, Vec3::X * enemy)),
            random: 0.5,
            ..Default::default()
        }
    }

    #[test]
    fn he_shoots_whom_he_can_and_looks_for_whom_he_cannot_see() {
        let chosen = |conditions: &[Cond]| {
            Gun::default().select(&mut cop(conditions), &at(10., 500.), &Manhacks::default())
        };
        assert_eq!(
            chosen(&[COND_CAN_RANGE_ATTACK1, COND_SEE_ENEMY]),
            "SCHED_RANGE_ATTACK1"
        );
        assert_eq!(chosen(&[COND_ENEMY_OCCLUDED]), LINE_OF_FIRE);
        assert_eq!(chosen(&[]), "SCHED_METROPOLICE_CHASE_ENEMY");
        assert_eq!(
            chosen(&[COND_NO_PRIMARY_AMMO, COND_ENEMY_OCCLUDED]),
            "SCHED_HIDE_AND_RELOAD"
        );
    }

    /// Three cops on one enemy: two shoot, the third advances until one of them yields.
    #[test]
    fn two_of_a_squad_shoot_and_take_turns() {
        let mut squad = Squad::new("cops");
        let mut cops: Vec<(Gun, AiNpc)> = (0..3)
            .map(|_| (Gun::default(), cop(&[COND_CAN_RANGE_ATTACK1])))
            .collect();
        let mut shooters = [0; 3];
        for step in 0..100 {
            let ctx = at(10. + f64::from(step), 200.);
            let mut chosen = Vec::new();
            for (member, (gun, npc)) in cops.iter_mut().enumerate() {
                npc.slots.look(Some(&squad), (member, Some(1)));
                npc.slots.vacate();
                chosen.push(gun.attack(npc, &ctx, &Manhacks::default()));
                npc.slots.report(Some(&mut squad), (member, Some(1)));
            }
            let advances = chosen.iter().filter(|s| **s == ADVANCE).count();
            assert!(advances >= 1, "{chosen:?}");
            for (count, schedule) in shooters.iter_mut().zip(&chosen) {
                *count += i32::from(*schedule == "SCHED_RANGE_ATTACK1");
            }
        }
        assert!(shooters.iter().all(|count| *count > 20), "{shooters:?}");
        // Alone he never waits for a slot.
        let (mut gun, mut npc) = (Gun::default(), cop(&[]));
        assert!((0..50).all(|s| gun.attack(
            &mut npc,
            &at(f64::from(s), 200.),
            &Manhacks::default()
        ) != ADVANCE));
    }

    /// d1_canals_03's cage cops: they keep their manhack until EnableManhackToss.
    #[test]
    fn he_throws_his_manhack_at_a_new_enemy_once_he_may() {
        let properties = vec![("manhacks".into(), "1".into())];
        let entity = modkit_core::Entity { properties };
        let mut manhacks = Manhacks::of(&entity, 8_521_732);
        let chosen = |manhacks: &Manhacks| {
            let mut npc = cop(&[COND_NEW_ENEMY, COND_CAN_RANGE_ATTACK1]);
            Gun::default().select(&mut npc, &at(10., 500.), manhacks)
        };
        assert_eq!(chosen(&manhacks), "SCHED_RANGE_ATTACK1");
        manhacks.enable();
        assert_eq!(chosen(&manhacks), DEPLOY);
        let mut asked = Vec::new();
        manhacks.anim_event("AE_METROPOLICE_START_DEPLOY", &mut asked);
        manhacks.anim_event("AE_METROPOLICE_DEPLOY_MANHACK", &mut asked);
        assert!(matches!(
            asked[..],
            [
                CopRequest::TakeManhack,
                CopRequest::SetBodygroup { group: 1, value: 0 },
                CopRequest::ThrowManhack
            ]
        ));
        assert_eq!(chosen(&manhacks), "SCHED_RANGE_ATTACK1");
    }

    #[test]
    fn an_advance_becomes_a_charge_every_few_seconds_from_afar() {
        let (mut gun, mut npc) = (Gun::default(), cop(&[]));
        assert_eq!(gun.translate(ADVANCE, &mut npc, &at(1., 200.)), None);
        assert_eq!(
            gun.translate(ADVANCE, &mut npc, &at(1., 400.)),
            Some(CHARGE)
        );
        assert_eq!(gun.translate(ADVANCE, &mut npc, &at(5.9, 400.)), None);
        assert_eq!(
            gun.translate(ADVANCE, &mut npc, &at(6.1, 400.)),
            Some(CHARGE)
        );
        assert_eq!(
            gun.translate("SCHED_RELOAD", &mut npc, &at(60., 400.)),
            None
        );
    }

    #[test]
    fn every_schedule_reads() {
        let mut schedules = Schedules::default();
        add_schedules(&mut schedules);
        assert!((SCHEDULES.iter()).all(|(name, _)| schedules.0.contains_key(*name)));
    }
}
