//! What ends a busy: the "interrupts" of its animation in scripts/actbusy.txt decide which
//! conditions stop it (BuildScheduleTestBits), which ones the busy NPC ignores (GatherConditions)
//! and which sounds it does not hear (ShouldIgnoreSound). The host asks only while the behavior is
//! the current one. Not reconstructed: the player waking a slumped zombie within 60 units, and the
//! safe zones and enemy distances of the siege defense and combat busies (Episode Two).
use super::ActBusy;
use crate::ai::conditions::{
    Cond, Conditions, COND_HEAR_BULLET_IMPACT, COND_HEAR_COMBAT, COND_HEAR_DANGER,
    COND_HEAR_PLAYER, COND_HEAR_WORLD, COND_HEAVY_DAMAGE, COND_LIGHT_DAMAGE, COND_NEW_ENEMY,
    COND_PLAYER_ADDED_TO_SQUAD, COND_PROVOKED, COND_RECEIVED_ORDERS, COND_SEE_ENEMY,
    COND_SEE_PLAYER,
};
use crate::ai::schedule::AiNpc;
use serde::Serialize;

/// TASK_ACTBUSY_PLAY_ENTRY's place in SCHED_ACTBUSY_START_BUSYING.
const PLAY_ENTRY: usize = 6;

/// busyinterrupt_t.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum BusyInterrupt {
    #[default]
    Danger,
    /// Seeing the player too.
    Player,
    /// Waiting for enemies.
    Ambush,
    /// Only being shot at.
    Combat,
    ZombieSlump,
    SiegeDefense,
    None,
}
impl BusyInterrupt {
    /// ParseActBusyFromKV: an exact, case-sensitive name; no key is danger and any other text is
    /// none (the installed file writes "BA_INT_None" in 26 of its 73 blocks).
    pub(super) fn parse(value: Option<&str>) -> Self {
        match value {
            None | Some("BA_INT_DANGER") => Self::Danger,
            Some("BA_INT_PLAYER") => Self::Player,
            Some("BA_INT_AMBUSH") => Self::Ambush,
            Some("BA_INT_COMBAT") => Self::Combat,
            Some("BA_INT_ZOMBIESLUMP") => Self::ZombieSlump,
            Some("BA_INT_SIEGE_DEFENSE") => Self::SiegeDefense,
            Some(_) => Self::None,
        }
    }
    /// The conditions that end the busy.
    fn ended_by(self) -> &'static [Cond] {
        match self {
            Self::Danger | Self::Ambush => &[
                COND_LIGHT_DAMAGE,
                COND_HEAVY_DAMAGE,
                COND_HEAR_DANGER,
                COND_HEAR_COMBAT,
                COND_HEAR_BULLET_IMPACT,
                COND_NEW_ENEMY,
                COND_SEE_ENEMY,
                COND_PLAYER_ADDED_TO_SQUAD,
                COND_RECEIVED_ORDERS,
            ],
            Self::Player => &[
                COND_LIGHT_DAMAGE,
                COND_HEAVY_DAMAGE,
                COND_HEAR_DANGER,
                COND_HEAR_COMBAT,
                COND_HEAR_BULLET_IMPACT,
                COND_NEW_ENEMY,
                COND_PLAYER_ADDED_TO_SQUAD,
                COND_RECEIVED_ORDERS,
                COND_SEE_PLAYER,
            ],
            Self::Combat => &[COND_LIGHT_DAMAGE, COND_HEAVY_DAMAGE, COND_HEAR_DANGER],
            Self::ZombieSlump => &[COND_LIGHT_DAMAGE, COND_HEAVY_DAMAGE],
            Self::SiegeDefense => &[COND_HEAR_DANGER],
            Self::None => &[],
        }
    }
    /// The conditions a busy NPC does not notice.
    fn ignores(self) -> &'static [Cond] {
        match self {
            Self::Danger | Self::Ambush => &[],
            Self::ZombieSlump | Self::Combat => &[COND_HEAR_PLAYER, COND_SEE_ENEMY, COND_NEW_ENEMY],
            Self::Player => &[
                COND_HEAR_DANGER,
                COND_HEAR_COMBAT,
                COND_HEAR_WORLD,
                COND_HEAR_BULLET_IMPACT,
            ],
            Self::SiegeDefense => &[
                COND_HEAR_PLAYER,
                COND_SEE_ENEMY,
                COND_NEW_ENEMY,
                COND_HEAR_COMBAT,
                COND_HEAR_WORLD,
                COND_HEAR_BULLET_IMPACT,
            ],
            Self::None => &[
                COND_HEAR_DANGER,
                COND_HEAR_COMBAT,
                COND_HEAR_WORLD,
                COND_HEAR_BULLET_IMPACT,
                COND_HEAR_PLAYER,
            ],
        }
    }
}

impl ActBusy {
    /// The interrupts of the busy it is in.
    fn rule(&self) -> Option<BusyInterrupt> {
        let hint = self.hint.as_ref().filter(|_| self.busy)?;
        Some(hint.anim.interrupts)
    }
    /// BuildScheduleTestBits: a provoked NPC stops on its way, but not in its entry animation. A
    /// busy one stops on what its animation says, except in a queue, leaving or standing up.
    pub fn custom_interrupts(&self, npc: &AiNpc) -> Conditions {
        let mut c = Conditions::default();
        let schedule = npc.schedule.as_deref().unwrap_or("");
        if schedule == "SCHED_ACTBUSY_START_BUSYING" {
            if npc.task == PLAY_ENTRY {
                return c;
            }
            c.set(COND_PROVOKED);
        }
        let exempt = ["SCHED_ACTBUSY_LEAVE", "SCHED_ACTBUSY_STOP_BUSYING"];
        if self.in_queue || exempt.contains(&schedule) {
            return c;
        }
        c.union(Conditions::of(
            self.rule().map_or(&[], BusyInterrupt::ended_by),
        ))
    }
    /// GatherConditions: drops what the busy NPC does not notice.
    pub fn ignore(&self, conditions: &mut Conditions) {
        for &c in self.rule().map_or(&[][..], BusyInterrupt::ignores) {
            conditions.clear(c);
        }
    }
    /// ShouldIgnoreSound reversed: an ambusher and an NPC that only being shot at stops hear what
    /// they could see; a slumped zombie hears nothing.
    pub fn hears(&self, visible: impl FnOnce() -> bool) -> bool {
        match self.rule() {
            Some(BusyInterrupt::Ambush | BusyInterrupt::Combat) => visible(),
            Some(BusyInterrupt::ZombieSlump) => false,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{parse_busy_anims, BusyAnim, BusyHint, SCHEDULES};
    use super::*;
    use crate::ai::schedule::Schedule;

    fn busy(interrupts: BusyInterrupt) -> ActBusy {
        ActBusy {
            enabled: true,
            busy: true,
            hint: Some(BusyHint {
                anim: BusyAnim {
                    interrupts,
                    ..Default::default()
                },
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    fn running(schedule: &str, task: usize) -> AiNpc {
        let mut npc = AiNpc::new(1);
        npc.force_schedule(schedule);
        npc.task = task;
        npc
    }

    #[test]
    fn interrupts_are_exact_names_and_danger_without_one() {
        let text = r#""ActBusy_Anims" {
            "a" { "busy_anim" "ACT_A" }
            "b" { "busy_anim" "ACT_B" "interrupts" "BA_INT_AMBUSH" }
            "c" { "busy_anim" "ACT_C" "interrupts" "BA_INT_None" }
        }"#;
        let found: Vec<BusyInterrupt> = parse_busy_anims(text)
            .iter()
            .map(|a| a.interrupts)
            .collect();
        assert_eq!(
            found,
            [
                BusyInterrupt::Danger,
                BusyInterrupt::Ambush,
                BusyInterrupt::None
            ]
        );
    }

    #[test]
    fn only_a_busy_npc_stops_on_what_its_animation_says() {
        let at_work = running("SCHED_ACTBUSY_BUSY", 0);
        let ends = |a: &ActBusy, npc: &AiNpc| a.custom_interrupts(npc);
        let danger = busy(BusyInterrupt::Danger);
        assert!(ends(&danger, &at_work).has(COND_SEE_ENEMY));
        assert!(ends(&busy(BusyInterrupt::Player), &at_work).has(COND_SEE_PLAYER));
        assert!(!ends(&busy(BusyInterrupt::Player), &at_work).has(COND_SEE_ENEMY));
        assert!(ends(&busy(BusyInterrupt::Combat), &at_work).has(COND_LIGHT_DAMAGE));
        assert_eq!(
            ends(&busy(BusyInterrupt::None), &at_work),
            Conditions::default()
        );
        // Standing up, leaving, and a place in a queue are not given up.
        for schedule in ["SCHED_ACTBUSY_STOP_BUSYING", "SCHED_ACTBUSY_LEAVE"] {
            assert_eq!(
                ends(&danger, &running(schedule, 0)),
                Conditions::default(),
                "{schedule}"
            );
        }
        let queued = ActBusy {
            in_queue: true,
            ..danger
        };
        assert_eq!(ends(&queued, &at_work), Conditions::default());
    }

    #[test]
    fn a_provoked_npc_stops_walking_but_finishes_its_entry_animation() {
        let (name, text) = SCHEDULES[0];
        let tasks = Schedule::parse(name, text).unwrap().tasks;
        assert_eq!(tasks[PLAY_ENTRY].0, "TASK_ACTBUSY_PLAY_ENTRY");
        let walking = ActBusy::default();
        assert!(walking
            .custom_interrupts(&running(name, 3))
            .has(COND_PROVOKED));
        assert!(!walking
            .custom_interrupts(&running(name, PLAY_ENTRY))
            .has(COND_PROVOKED));
    }

    #[test]
    fn a_busy_npc_ignores_what_does_not_concern_it() {
        let heard = Conditions::of(&[COND_HEAR_DANGER, COND_HEAR_PLAYER, COND_NEW_ENEMY]);
        let notices = |interrupts| {
            let mut c = heard;
            busy(interrupts).ignore(&mut c);
            c
        };
        assert_eq!(notices(BusyInterrupt::Danger), heard);
        assert_eq!(
            notices(BusyInterrupt::None),
            Conditions::of(&[COND_NEW_ENEMY])
        );
        assert_eq!(
            notices(BusyInterrupt::Combat),
            Conditions::of(&[COND_HEAR_DANGER])
        );
        assert_eq!(
            notices(BusyInterrupt::Player),
            Conditions::of(&[COND_HEAR_PLAYER, COND_NEW_ENEMY])
        );
        // An ambusher hears only what it could see; before and after the busy it hears all.
        assert!(!busy(BusyInterrupt::Ambush).hears(|| false));
        assert!(busy(BusyInterrupt::Ambush).hears(|| true));
        assert!(busy(BusyInterrupt::Danger).hears(|| false));
        assert!(!busy(BusyInterrupt::ZombieSlump).hears(|| true));
        assert!(ActBusy::default().hears(|| false));
    }
}
