//! The manhacks a cop carries on his belt and throws (SDK npc_metropolice.cpp CanDeployManhack,
//! SCHED_METROPOLICE_DEPLOY_MANHACK). `runtime::manhacks::carried` moves the one in his hand.

use super::{AiNpc, CopRequest, Schedule, Schedules, TaskArg};
use crate::ai::squad::LAST_SHARED_SQUADSLOT;
use modkit_core::Entity;
use serde::Serialize;

pub(super) const DEPLOY: &str = "SCHED_METROPOLICE_DEPLOY_MANHACK";
/// SF_METROPOLICE_NO_MANHACK_DEPLOY, until EnableManhackToss.
const SF_KEEPS: u32 = 0x0080_0000;
/// SQUAD_SLOT_POLICE_DEPLOY_MANHACK: one of a squad throws at a time.
const SLOT_DEPLOY: i32 = LAST_SHARED_SQUADSLOT + 2;
/// METROPOLICE_BODYGROUP_MANHACK: the one on his belt.
const BELT: usize = 1;
/// METROPOLICE_SENTENCE_DEPLOY_MANHACK.
const SENTENCE: f32 = 5.;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Manhacks {
    left: u32,
    keeps: bool,
    pub(in crate::ai) in_hand: Option<usize>,
}

impl Manhacks {
    pub(super) fn of(cop: &Entity, spawnflags: u32) -> Self {
        let left = cop.get("manhacks").and_then(|v| v.trim().parse().ok());
        Self {
            left: left.unwrap_or(0),
            keeps: spawnflags & SF_KEEPS != 0,
            in_hand: None,
        }
    }
    /// What his belt shows.
    pub(super) fn belt(&self) -> CopRequest {
        CopRequest::SetBodygroup {
            group: BELT,
            value: i32::from(self.left > 0),
        }
    }
    pub(super) fn any(&self) -> bool {
        self.left > 0
    }
    /// EnableManhackToss.
    pub(in crate::ai) fn enable(&mut self) {
        self.keeps = false;
    }
    /// CanDeployManhack, and the squad's slot for it.
    pub(super) fn deploys(&self, npc: &mut AiNpc) -> bool {
        let can = !self.keeps && self.in_hand.is_none() && self.left > 0;
        can && npc.slots.occupy(SLOT_DEPLOY..=SLOT_DEPLOY)
    }
    /// AE_METROPOLICE_START_DEPLOY takes one off the belt, AE_METROPOLICE_DEPLOY_MANHACK lets go.
    pub(super) fn anim_event(&mut self, name: &str, requests: &mut Vec<CopRequest>) {
        match name {
            "AE_METROPOLICE_START_DEPLOY" if self.left > 0 => {
                self.left -= 1;
                requests.push(CopRequest::TakeManhack);
                requests.push(self.belt());
            }
            "AE_METROPOLICE_DEPLOY_MANHACK" => requests.push(CopRequest::ThrowManhack),
            _ => {}
        }
    }
}

/// TASK_SPEAK_SENTENCE's line for the throw; the task is done at once either way.
pub(super) fn speaks(task: &str, arg: &TaskArg) -> Option<CopRequest> {
    let line = task == "TASK_SPEAK_SENTENCE" && matches!(arg, TaskArg::Number(n) if *n == SENTENCE);
    line.then_some(CopRequest::Sentence("METROPOLICE_DEPLOY_MANHACK"))
}

pub(super) fn add_schedules(schedules: &mut Schedules) {
    let text = "Tasks TASK_SPEAK_SENTENCE 5 \
                TASK_PLAY_SEQUENCE ACTIVITY:ACT_METROPOLICE_DEPLOY_MANHACK Interrupts";
    let schedule = Schedule::parse(DEPLOY, text).expect("manhack schedule");
    schedules.0.insert(DEPLOY.into(), schedule);
}
