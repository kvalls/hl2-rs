//! What follows a scripted_sequence's action: its post idle and its "Next Script"
//! (`m_iszNextScript`; SDK scripted.cpp CAI_ScriptedSequence::Activate, SequenceDone and
//! PostIdleDone).
use super::{number, sequence_finish, Scene};
use modkit_core::World;

/// SF_SCRIPT_REPEATABLE: the script may run again (and so may name itself as its next).
const SF_SCRIPT_REPEATABLE: u32 = 4;
/// SF_SCRIPT_LOOP_IN_POST_IDLE: the actor stays in the post idle.
const SF_SCRIPT_LOOP_IN_POST_IDLE: u32 = 256;

/// SF_SCRIPT_NOINTERRUPT.
pub(super) const SF_SCRIPT_NOINTERRUPT: u32 = 32;

impl Scene {
    /// CAI_BaseNPC::SelectScriptIdealState: an actor that is hurt leaves its script (CancelScript),
    /// unless the script does not allow it.
    pub(crate) fn hurt_in_script(&mut self, world: &World, actor: usize) {
        let state = &self.states[actor];
        let walk = |s: &super::State| s.script_move.is_some_and(|key| key.actor == actor);
        let script = (state.scripted_by.or(state.script_post_idle))
            .or_else(|| self.states.iter().position(walk));
        let Some(script) = script.filter(|_| !state.killed) else {
            return;
        };
        let flags = number(self.ent(world, script), "spawnflags", 0.) as u32;
        if flags & SF_SCRIPT_NOINTERRUPT == 0 {
            self.end_sequence(world, script, true);
        }
    }

    /// The script's post idle (`m_iszPostIdle`).
    pub(super) fn post_idle<'w>(&self, world: &'w World, id: usize) -> Option<&'w str> {
        (world.entities[id].get("m_iszPostIdle")).filter(|name| !name.is_empty())
    }

    /// PostIdleDone once the post idle has played (or at once without one): a looping post idle
    /// starts again, any other lets the actor go (CineCleanup).
    pub(super) fn finish_post_idle(&mut self, world: &World, id: usize) {
        let Some((due, actor)) = self.states[id].post_idle_done else {
            return;
        };
        if due > self.time {
            return;
        }
        let over = self.script_over(world, id);
        self.states[id].post_idle_done = None;
        let flags = number(self.ent(world, id), "spawnflags", 0.) as u32;
        if self.states[actor].script_post_idle == Some(id) {
            match self.post_idle(world, id) {
                Some(idle) if flags & SF_SCRIPT_LOOP_IN_POST_IDLE != 0 => {
                    let clip = self.playing_clip(world, actor);
                    // SetActivityAndSequence keeps the cycle of a sequence that loops.
                    if clip.is_some_and(|c| !c.looping) {
                        self.animate(world, actor, idle, false);
                    }
                    let finish = clip.map_or(0.1, sequence_finish);
                    self.states[id].post_idle_done = Some((self.time + finish, actor));
                }
                _ => self.states[actor].script_post_idle = None,
            }
        }
        self.fire(id, "OnPostIdleEndSequence", actor);
        if over {
            self.remove_entity(id);
        }
    }

    /// `m_bInitiatedSelfDelete`: a script that is not repeatable is removed once its post idle has
    /// played and does not loop, and from then on no input reaches it.
    pub(super) fn script_over(&self, world: &World, id: usize) -> bool {
        let flags = number(self.ent(world, id), "spawnflags", 0.) as u32;
        let Some((due, actor)) = self.states[id].post_idle_done else {
            return false;
        };
        let loops = flags & SF_SCRIPT_LOOP_IN_POST_IDLE != 0
            && self.states[actor].script_post_idle == Some(id);
        flags & SF_SCRIPT_REPEATABLE == 0 && !loops && due <= self.time
    }

    /// The script named by `m_iszNextScript`: the first entity of that name (Activate's lookup),
    /// when it is a live scripted_sequence.
    fn next_script(&self, world: &World, id: usize) -> Option<usize> {
        let name = self.ent(world, id).get("m_iszNextScript")?.trim();
        if name.is_empty() {
            return None;
        }
        let next = world.entities.iter().position(|e| {
            e.get("targetname")
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })?;
        (world.entities[next].class() == "scripted_sequence" && !self.states[next].killed)
            .then_some(next)
    }

    /// SequenceDone with a next script: no post idle; the next script starts at once on the
    /// actor (a script names itself only when repeatable), and OnPostIdleEndSequence follows
    /// (PostIdleDone). d1_trainstation_01's pacer walks ss_pace_1 and ss_pace_2 in turn, each
    /// the other's next script. The SDK hands the next script this very NPC (SetTarget); ours
    /// begins it as its BeginSequence input does, finding the actor by its m_iszEntity.
    pub(super) fn start_next_script(&mut self, world: &World, id: usize, actor: usize) -> bool {
        let Some(next) = self.next_script(world, id) else {
            return false;
        };
        let flags = number(self.ent(world, id), "spawnflags", 0.) as u32;
        if next == id && flags & SF_SCRIPT_REPEATABLE == 0 {
            return false;
        }
        self.states[actor].script_post_idle = None;
        self.states[id].post_idle_done = Some((self.time, actor));
        self.begin_sequence(world, next);
        true
    }
}
