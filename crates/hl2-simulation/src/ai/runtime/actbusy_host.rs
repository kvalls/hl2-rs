//! The runtime's side of CAI_ActBusyBehavior for every class that hosts it: finding hints
//! for a behavior about to search, what a busy NPC hears and notices, hint locks, goal outputs
//! and removing an NPC that left.
use std::collections::BTreeMap;

use glam::Vec3;
use modkit_core::World;

use super::super::actbusy::{
    find_exit_hint, find_hint, named_hint, ActBusy, BusyAnim, HintCandidate,
};
use super::super::conditions::{COND_HEAR_DANGER, COND_NO_HEAR_DANGER};
use super::super::senses::{self, SightWorld, Sound, SoundEnt};
use super::{AiActor, AiClass, NpcState, PlayerState};
use crate::entities::Scene;
use crate::npc_probe::{self, Hull, Query};
use crate::physics::Physics;

impl super::AiRuntime {
    /// Map-authored clips needed by NPCs that can use the current ActBusy hints.
    pub fn actbusy_sequences(&self, world: &World) -> std::collections::BTreeSet<String> {
        super::super::actbusy::hint_sequences(world, &self.busy_anims)
    }
}

impl AiClass {
    /// The hosted CAI_ActBusyBehavior: metrocops, player companions and soldiers (the SDK's
    /// zombies and stalkers host it too).
    pub fn actbusy_mut(&mut self) -> Option<&mut ActBusy> {
        match self {
            Self::Metropolice(cop) => Some(&mut cop.actbusy),
            Self::Humanoid(h) => Some(&mut h.actbusy),
            _ => None,
        }
    }
    /// The behavior while it is the NPC's current one.
    pub(super) fn current_actbusy(&self) -> Option<&ActBusy> {
        let busy = match self {
            Self::Metropolice(cop) => &cop.actbusy,
            Self::Humanoid(h) => &h.actbusy,
            _ => return None,
        };
        busy.running.then_some(busy)
    }
}

/// CAI_BehaviorHost::GatherConditions: the NPC listens (its current behavior may ignore a
/// sound), then forgets what its busy animation does not let it notice. Returns the best sound.
pub(super) fn hear(
    actor: &mut AiActor,
    (ear, id, now): (Vec3, usize, f64),
    interests: u32,
    sounds: &SoundEnt,
    sight: &dyn SightWorld,
) -> Option<Sound> {
    let busy = actor.class.current_actbusy();
    let hears = |s: &Sound| busy.is_none_or(|b| b.hears(|| sight.visible(ear, s.origin, &[id])));
    let (mut heard, best) = senses::listen(ear, id, interests, sounds, hears);
    if now <= actor.npc.ignores_danger_until {
        heard.clear(COND_HEAR_DANGER);
        heard.set(COND_NO_HEAR_DANGER);
    }
    actor.npc.conditions = actor.npc.conditions.union(heard);
    if let Some(busy) = busy {
        busy.ignore(&mut actor.npc.conditions);
    }
    best
}
/// Whether a busy NPC that something interrupts is inside its furniture and has an exit
/// animation to leave it with (CNPC_PlayerCompanion::SelectSchedule's hull trace).
pub(super) fn check_furniture(
    actor: &mut AiActor,
    (id, origin): (usize, Vec3),
    hull: Option<Hull>,
    physics: &Physics,
) {
    let conditions = actor.npc.conditions;
    let stuck = actor.class.current_actbusy().is_some_and(|busy| {
        let anim = busy.hint.as_ref().map(|h| &h.anim).filter(|_| busy.busy);
        anim.is_some_and(|a| a.exit_label().is_some())
            && conditions.intersects(busy.custom_interrupts(&actor.npc))
            && hull.is_some_and(|hull| {
                let query = Query {
                    excluded_entities: &[id],
                    debris: true,
                    ..Default::default()
                };
                !npc_probe::fits(physics, origin, hull, query)
            })
    });
    if let Some(busy) = actor.class.actbusy_mut() {
        busy.stuck = stuck;
    }
}

/// What FindActBusyHintNode and SelectScheduleForLeaving search.
pub(super) struct HintSearch<'a> {
    pub hints: &'a [HintCandidate],
    pub anims: &'a [BusyAnim],
    pub locks: &'a BTreeMap<usize, usize>,
    /// The searcher's hull and what it stands among.
    pub room: (Option<Hull>, &'a Physics),
}
impl<'a> HintSearch<'a> {
    pub fn new(
        hints: &'a [HintCandidate],
        anims: &'a [BusyAnim],
        locks: &'a BTreeMap<usize, usize>,
        room: (Option<Hull>, &'a Physics),
    ) -> Self {
        Self {
            hints,
            anims,
            locks,
            room,
        }
    }

    /// Whether nothing solid is where the searcher would stand: the map, props, other NPCs and
    /// the player alike (MASK_SOLID for no collision group).
    fn clear(&self, id: usize, player: &PlayerState, at: Vec3) -> bool {
        let Some(hull) = self.room.0 else {
            return true;
        };
        let query = Query {
            contents_mask: npc_probe::SOLID_MASK,
            excluded_entities: &[id],
            debris: true,
            ..Default::default()
        };
        let apart = (at + (hull.mins + hull.maxs) / 2. - player.center()).abs();
        let half = Vec3::new(16., 16., (player.center() - player.feet).z);
        let reach = (hull.maxs - hull.mins) / 2. + half;
        let on_player = !player.noclip && apart.cmplt(reach).all();
        !on_player && npc_probe::fits(self.room.1, at, hull, query)
    }

    /// CAI_ActBusyBehavior::FindActBusyHintNode: offers a hint to a behavior about to search this
    /// think.
    pub fn offer(
        &self,
        actor: &mut AiActor,
        (world, scene, id): (&World, &Scene, usize),
        (origin, now, player): (Vec3, f64, &PlayerState),
        roll: f32,
    ) {
        let state = actor.npc.state;
        let Some(busy) = actor.class.actbusy_mut() else {
            return;
        };
        busy.candidate = None;
        let goal = busy.goal.and_then(|goal| world.entities.get(goal));
        busy.in_queue = goal.is_some_and(|e| e.class() == "ai_goal_actbusy_queue");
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
        let room = |hint: &HintCandidate| hint.has_room(|at| self.clear(id, player, at));
        let picked = if busy.leaving {
            find_exit_hint(self.hints, state, room, roll)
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
                |hint| free(&hint.entity) && room(hint),
                busy.use_nearest,
                roll,
            )
        };
        // A spot meant for others (a post for cops among benches) has no animation for this one,
        // who looks again next time (CAI_ActBusyBehavior::HasAnimForActBusy).
        busy.candidate =
            picked.filter(|hint| hint.exit || scene.actor_plays(world, id, hint.anim.busy_label()));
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

impl super::AiRuntime {
    /// One who died or was removed is busy no longer, and what he held is free for others.
    pub(super) fn leave_spots(&mut self, id: usize, scene: &mut Scene) {
        self.rally_locks.retain(|_, holder| *holder != id);
        let actor = self.actors.get_mut(&id);
        let busy = actor.and_then(|actor| actor.class.actbusy_mut());
        if let Some(busy) = busy.filter(|busy| busy.running) {
            busy.running = false;
            busy.leave_spot();
            settle(busy, id, &mut self.hint_locks, scene);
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
