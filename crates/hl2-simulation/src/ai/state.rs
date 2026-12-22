//! NPC_STATE (ai_npcstate.h) and CAI_BaseNPC::SelectIdealState with the idle, alert
//! and script selectors (ai_basenpc.cpp). The yaw side effects (SetIdealYawToTarget
//! toward the enemy/sound) are returned for the motor. The state is reconsidered only when
//! a schedule ended or was interrupted (MaintainSchedule). SDK behavior.
use super::conditions::{
    Conditions, COND_HEAR_BULLET_IMPACT, COND_HEAR_COMBAT, COND_HEAR_DANGER, COND_HEAR_PLAYER,
    COND_HEAR_THUMPER, COND_HEAR_WORLD, COND_HEAVY_DAMAGE, COND_LIGHT_DAMAGE, COND_NEW_ENEMY,
    COND_SCHEDULE_DONE, COND_SEE_ENEMY, COND_SMELL,
};
use super::schedule::{AiNpc, Context};
use glam::Vec3;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum NpcState {
    #[default]
    None,
    Idle,
    Alert,
    Combat,
    Script,
    PlayDead,
    Prone,
    Dead,
}
/// TIME_CARE_ABOUT_DAMAGE.
pub const TIME_CARE_ABOUT_DAMAGE: f64 = 3.;
impl AiNpc {
    /// SetEnemy: whom it is after, and since when.
    pub fn set_enemy(&mut self, enemy: Option<usize>, now: f64) {
        self.enemy = enemy;
        self.enemy_since = now;
    }
    /// SetState: the state and the ideal state; going idle drops the enemy.
    pub fn set_state(&mut self, state: NpcState) {
        if state == NpcState::Idle {
            self.enemy = None;
        }
        self.state = state;
        self.ideal_state = state;
    }
    /// The state a new schedule is selected in (MaintainSchedule, GetNewSchedule): the ideal
    /// one, but nobody is in combat without an enemy.
    pub(super) fn enter_ideal_state(&mut self) {
        self.set_state(self.ideal_state);
        if self.state == NpcState::Combat && self.enemy.is_none() {
            self.set_state(NpcState::Alert);
        }
    }
    /// ShouldSelectIdealState: after an interruption or a failure, or when a schedule that ran
    /// to its end leaves the state and the enemy at odds. Otherwise a finished schedule keeps
    /// the state, or moves to the one its TASK_SUGGEST_STATE asked for.
    fn reconsiders_state(&self) -> bool {
        !self.conditions.has(COND_SCHEDULE_DONE)
            || match self.state {
                NpcState::Combat => self.enemy.is_none(),
                NpcState::Idle | NpcState::Alert => self.enemy.is_some(),
                _ => false,
            }
    }
    /// MaintainSchedule's ideal state for an NPC whose schedule ended or was interrupted.
    /// While a schedule runs nothing reconsiders the state: what does not interrupt it does
    /// not change the state either.
    pub(super) fn select_ideal_state(&mut self, ctx: &Context) {
        if !self.reconsiders_state() {
            return;
        }
        if matches!(self.state, NpcState::Idle | NpcState::Alert)
            && self.conditions.has(COND_NEW_ENEMY)
        {
            self.squad_alert = self.enemy;
        }
        let inputs = StateInputs {
            conditions: self.conditions,
            has_enemy: self.enemy.is_some(),
            since_unknown_enemy: ctx.now - self.enemies.last_time_seen(None),
            threat: None,
            best_sound: ctx.best_sound.map(|s| (s, ctx.best_sound_alarms)),
            // CAI_BaseNPC::ShouldGoToIdleState is false: an alert NPC goes idle only through
            // TASK_SUGGEST_STATE (SCHED_ALERT_STAND).
            go_idle: false,
            ideal: match self.ideal_state {
                NpcState::None | NpcState::Script => NpcState::Idle,
                other => other,
            },
        };
        self.ideal_state = select_ideal_state(self.state, &inputs).0;
    }
    /// SelectCombatSchedule's first choice: a new enemy first seen under 2 s ago.
    pub fn wakes_angry(&self, now: f64) -> bool {
        self.conditions.has(COND_NEW_ENEMY)
            && self
                .enemy
                .and_then(|e| self.enemies.find(Some(e)))
                .is_some_and(|m| now - m.time_first_seen < 2.)
    }
}

/// What SelectIdealState looks at.
pub struct StateInputs {
    pub conditions: Conditions,
    pub has_enemy: bool,
    /// Seconds since an unknown enemy (danger memory) was last seen.
    pub since_unknown_enemy: f64,
    /// Where to face for damage/an enemy (enemy LKP or the danger memory).
    pub threat: Option<Vec3>,
    /// The best sound's react origin and whether it is combat/danger/bullet impact.
    pub best_sound: Option<(Vec3, bool)>,
    /// ShouldGoToIdleState (false in the base class).
    pub go_idle: bool,
    pub ideal: NpcState,
}

/// Returns the ideal state and an optional ideal-yaw target.
pub fn select_ideal_state(state: NpcState, i: &StateInputs) -> (NpcState, Option<Vec3>) {
    let c = &i.conditions;
    let damaged = c.has(COND_LIGHT_DAMAGE)
        || c.has(COND_HEAVY_DAMAGE)
        || !i.has_enemy && i.since_unknown_enemy < TIME_CARE_ABOUT_DAMAGE;
    match state {
        NpcState::Idle => {
            if c.has(COND_NEW_ENEMY) || c.has(COND_SEE_ENEMY) {
                return (NpcState::Combat, None);
            }
            if damaged {
                return (NpcState::Alert, i.threat);
            }
            let hearing = [
                COND_HEAR_DANGER,
                COND_HEAR_COMBAT,
                COND_HEAR_WORLD,
                COND_HEAR_PLAYER,
                COND_HEAR_THUMPER,
                COND_HEAR_BULLET_IMPACT,
            ];
            if hearing.iter().any(|h| c.has(*h)) {
                if let Some((origin, alarming)) = i.best_sound {
                    if alarming {
                        return (NpcState::Alert, Some(origin));
                    }
                    return (i.ideal, Some(origin));
                }
            }
            if c.has(COND_SMELL) {
                return (NpcState::Alert, None);
            }
            (i.ideal, None)
        }
        NpcState::Alert => {
            if c.has(COND_NEW_ENEMY) || c.has(COND_SEE_ENEMY) || i.has_enemy {
                return (NpcState::Combat, None);
            }
            if damaged {
                return (NpcState::Alert, i.threat);
            }
            if c.has(COND_HEAR_DANGER) || c.has(COND_HEAR_COMBAT) {
                return (NpcState::Alert, i.best_sound.map(|s| s.0));
            }
            if i.go_idle {
                return (NpcState::Idle, None);
            }
            (i.ideal, None)
        }
        NpcState::Combat if !i.has_enemy => (NpcState::Alert, None),
        NpcState::Dead => (NpcState::Dead, None),
        // SelectScriptIdealState only leaves when the script ends (ExitScriptedSequence).
        _ => (i.ideal, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::conditions::Cond;

    fn inputs(conditions: &[Cond]) -> StateInputs {
        StateInputs {
            conditions: Conditions::of(conditions),
            has_enemy: false,
            since_unknown_enemy: 999.,
            threat: None,
            best_sound: None,
            go_idle: false,
            ideal: NpcState::Idle,
        }
    }
    #[test]
    fn a_finished_schedule_keeps_the_state_unless_the_enemy_disagrees() {
        let ctx = Context {
            now: 100.,
            ..Default::default()
        };
        let ideal = |state: NpcState, enemy: Option<usize>, conditions: &[Cond]| {
            let mut npc = AiNpc::new(1);
            npc.set_state(state);
            npc.enemy = enemy;
            npc.conditions = Conditions::of(conditions);
            npc.select_ideal_state(&ctx);
            (npc.ideal_state, npc.squad_alert)
        };
        let (idle, alert, combat) = (NpcState::Idle, NpcState::Alert, NpcState::Combat);
        // Interrupted: damage makes it alert, a new enemy angry (and its squad hears of it).
        assert_eq!(ideal(idle, None, &[COND_LIGHT_DAMAGE]), (alert, None));
        assert_eq!(ideal(alert, Some(7), &[COND_NEW_ENEMY]), (combat, Some(7)));
        // Finished: the same damage waits for the next interruption.
        let done = [COND_SCHEDULE_DONE, COND_LIGHT_DAMAGE];
        assert_eq!(ideal(idle, None, &done), (idle, None));
        // Finished with an enemy it does not fight, or without the one it fought.
        assert_eq!(ideal(alert, Some(7), &done), (combat, None));
        assert_eq!(ideal(combat, None, &done), (alert, None));
        assert_eq!(ideal(combat, Some(7), &done), (combat, None));
    }

    #[test]
    fn ideal_state_follows_the_sdk_selectors() {
        assert_eq!(
            select_ideal_state(NpcState::Idle, &inputs(&[COND_SEE_ENEMY])).0,
            NpcState::Combat
        );
        let mut i = inputs(&[COND_LIGHT_DAMAGE]);
        i.threat = Some(Vec3::X);
        assert_eq!(
            select_ideal_state(NpcState::Idle, &i),
            (NpcState::Alert, Some(Vec3::X))
        );
        let mut i = inputs(&[COND_HEAR_PLAYER]);
        i.best_sound = Some((Vec3::Y, false));
        assert_eq!(
            select_ideal_state(NpcState::Idle, &i),
            (NpcState::Idle, Some(Vec3::Y))
        );
        i.best_sound = Some((Vec3::Y, true));
        assert_eq!(select_ideal_state(NpcState::Idle, &i).0, NpcState::Alert);
        let mut i = inputs(&[]);
        i.has_enemy = false;
        assert_eq!(select_ideal_state(NpcState::Combat, &i).0, NpcState::Alert);
        i.has_enemy = true;
        assert_eq!(select_ideal_state(NpcState::Alert, &i).0, NpcState::Combat);
        let mut i = inputs(&[]);
        i.go_idle = true;
        i.ideal = NpcState::Alert;
        assert_eq!(select_ideal_state(NpcState::Alert, &i).0, NpcState::Idle);
    }
}
