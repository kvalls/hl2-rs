//! Sound requests and the wing bodygroup that follows the wing loop.
use super::{Antlion, CopRequest, NpcState, WINGS_GROUP};

/// Sound cues used by the antlion.
pub const SOUNDS: &[&str] = &[
    "NPC_Antlion.RunOverByVehicle",
    "NPC_Antlion.MeleeAttack",
    "NPC_Antlion.Footstep",
    "NPC_Antlion.BurrowIn",
    "NPC_Antlion.BurrowOut",
    "NPC_Antlion.FootstepSoft",
    "NPC_Antlion.FootstepHeavy",
    "NPC_Antlion.MeleeAttackSingle",
    "NPC_Antlion.MeleeAttackDouble",
    "NPC_Antlion.Distracted",
    "NPC_Antlion.Idle",
    "NPC_Antlion.Pain",
    "NPC_Antlion.Land",
    "NPC_Antlion.WingsOpen",
    "NPC_Antlion.LoopingAgitated",
];

impl Antlion {
    pub(super) fn say(&mut self, sound: &'static str) {
        self.requests.push(CopRequest::Sound(sound));
    }
    /// SetWings.
    pub fn set_wings(&mut self, open: bool) {
        if self.wings == open {
            return;
        }
        self.wings = open;
        self.requests.push(CopRequest::SetBodygroup {
            group: WINGS_GROUP,
            value: i32::from(open),
        });
        self.loop_sound("NPC_Antlion.WingsOpen", open);
    }
    pub(super) fn loop_sound(&mut self, cue: &'static str, on: bool) {
        use crate::sounds::PatchOp;
        let op = if on {
            PatchOp::Play {
                volume: 1.,
                pitch: 100.,
            }
        } else {
            PatchOp::Destroy
        };
        self.requests.push(CopRequest::Patch { cue, op });
    }
    /// Event_Killed: its wings and its running sound stop.
    pub fn silence(&mut self) {
        self.set_wings(false);
        if std::mem::take(&mut self.agitated) {
            self.loop_sound("NPC_Antlion.LoopingAgitated", false);
        }
    }

    /// ShouldPlayIdleSound and IdleSound: one think in 21, four seconds apart.
    pub fn idle_sound(&mut self, state: NpcState, now: f64) {
        let idles = matches!(state, NpcState::Idle | NpcState::Alert);
        if !idles || self.hidden || self.start_burrowed || self.idle_delay > now {
            return;
        }
        if self.between(0., 21.) < 1. {
            self.say("NPC_Antlion.Idle");
            self.idle_delay = now + 4.;
        }
    }
}
