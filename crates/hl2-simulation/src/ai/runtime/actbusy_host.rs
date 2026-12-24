//! The runtime's side of CAI_ActBusyBehavior for every class that hosts it: finding hints
//! for a behavior about to search, hint locks, goal outputs and removing an NPC that left.
use std::collections::BTreeMap;

use glam::Vec3;
use modkit_core::World;

use super::super::actbusy::{
    find_exit_hint, find_hint, named_hint, ActBusy, BusyAnim, HintCandidate,
};
use super::super::humanoid::{Humanoid, Kind};
use super::{AiClass, NpcState};
use crate::entities::Scene;

impl super::AiRuntime {
    /// Map-authored clips needed by NPCs that can use the current ActBusy hints.
    pub fn actbusy_sequences(&self, world: &World) -> std::collections::BTreeSet<String> {
        super::super::actbusy::hint_sequences(world, &self.busy_anims)
    }
}

impl AiClass {
    /// The hosted CAI_ActBusyBehavior: metrocops and player companions so far.
    pub fn actbusy_mut(&mut self) -> Option<&mut ActBusy> {
        match self {
            Self::Metropolice(cop) => Some(&mut cop.actbusy),
            Self::Humanoid(h) if hosts_actbusy(h) => Some(&mut h.actbusy),
            _ => None,
        }
    }
}
fn hosts_actbusy(h: &Humanoid) -> bool {
    matches!(h.kind, Kind::Companion { .. })
}

/// What FindActBusyHintNode and SelectScheduleForLeaving search.
pub(super) struct HintSearch<'a> {
    pub hints: &'a [HintCandidate],
    pub anims: &'a [BusyAnim],
    pub locks: &'a BTreeMap<usize, usize>,
}
impl HintSearch<'_> {
    /// Offers a hint to a behavior about to search this think.
    pub fn offer(
        &self,
        busy: &mut ActBusy,
        (world, scene, id): (&World, &Scene, usize),
        (origin, now): (Vec3, f64),
        state: NpcState,
        roll: f32,
    ) {
        busy.candidate = None;
        if !busy.wants_hint(now) {
            return;
        }
        let group = super::goal_inputs::hint_groups::group(world, scene, id);
        let state = match state {
            NpcState::Combat => 3,
            NpcState::Alert => 2,
            _ => 1,
        };
        // A hint taken off the running map is gone.
        let gone = |hint: usize| scene.states.get(hint).is_some_and(|s| s.killed);
        let free =
            |hint: &usize| !gone(*hint) && self.locks.get(hint).is_none_or(|&holder| holder == id);
        busy.candidate = if busy.leaving {
            find_exit_hint(self.hints, state, roll)
        } else if let Some(hint) = busy.forced_hint.filter(free) {
            named_hint(self.hints, self.anims, hint)
        } else {
            find_hint(
                self.hints,
                self.anims,
                group,
                origin,
                busy.search_range,
                state,
                |hint| !free(&hint),
                busy.use_nearest,
                roll,
            )
        };
    }
}

/// CAI_Hint::Unlock for the hints a behavior has let go of.
pub(super) fn unlock_released(busy: &mut ActBusy, id: usize, locks: &mut BTreeMap<usize, usize>) {
    for hint in busy.released.drain(..) {
        if locks.get(&hint) == Some(&id) {
            locks.remove(&hint);
        }
    }
}

/// After a think: CAI_Hint::Lock/Unlock (exit points are never locked), goal outputs, and
/// the SUB_Remove of an NPC that reached its exit (makers see it through DeathNotice).
pub(super) fn settle(
    busy: &mut ActBusy,
    id: usize,
    locks: &mut BTreeMap<usize, usize>,
    scene: &mut Scene,
) {
    unlock_released(busy, id, locks);
    if let Some(hint) = busy.hint.as_ref().filter(|h| !h.exit) {
        locks.insert(hint.entity, id);
    }
    let outputs = std::mem::take(&mut busy.outputs);
    if let Some(goal) = busy.goal {
        for output in outputs {
            scene.fire(goal, output, id);
        }
    }
    // CAI_Hint::NPCStartedUsing/NPCStoppedUsing: the hint's outputs, the NPC as activator.
    for (hint, output) in std::mem::take(&mut busy.hint_outputs) {
        scene.fire(hint, output, id);
    }
    if std::mem::take(&mut busy.remove) {
        scene.send(id, "Kill", "");
    }
}
