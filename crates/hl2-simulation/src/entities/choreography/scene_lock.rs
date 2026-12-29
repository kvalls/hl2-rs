//! How long a scene keeps an NPC from its own AI (CBaseFlex::EnterSceneSequence and the NPC's
//! scene lock): only its sequences, moves and turns of the whole body do. Look targets, gestures,
//! speech and expressions play over whatever the NPC is doing.
use super::super::{Choreography, Playback, Scene};
use super::facing::Twist;
use source_assets::scenes::{ChoreoScene, Event, EventType};
use std::collections::{BTreeMap, BTreeSet};

/// An event keeps its NPC this long at most, past its end too.
const EVENT_LOCK: f32 = 2.;
/// What remains of the lock past the scene's end, while a sequence plays and after a cancel.
const LAST_LOCK: f32 = 0.2;

/// What the running scenes do to their actors, and what those without one do meanwhile.
#[derive(Default)]
pub(in crate::entities) struct SceneActors {
    /// The characters that only stand, and when they pick another idle.
    pub standing: crate::entities::idles::Standing,
    /// The NPCs near the player, who gives way to some of them.
    pub near: Vec<crate::entities::giving_way::Near>,
    /// The map's env_microphones, which hear what the actors say.
    pub microphones: Vec<crate::entities::microphones::Mic>,
    /// m_flSceneTime per NPC, and the scene that set it.
    until: BTreeMap<usize, (f64, usize)>,
    /// NPCs whose AI does not give in to a scene now (EnterSceneSequence answered false).
    refused: BTreeSet<usize>,
    /// Until when PERMIT_RESPONSES events let each actor say something of his own.
    pub answers_until: BTreeMap<usize, f64>,
    /// What an InterjectResponse input asks the actors of a scene to say.
    pub interjection: Option<super::spoken::Interjection>,
    /// What AI_AIM events have each NPC's gun point at, and when one last said so.
    pub aims: BTreeMap<usize, (f64, crate::attention::Target)>,
    /// The upper bodies FACE events turn.
    pub twists: BTreeMap<usize, Twist>,
}

/// How long an event that covers the scene time `at` locks its NPC; None for one that does not.
fn lock(scene: &ChoreoScene, event: &Event, at: f32) -> Option<f32> {
    if !event.takes_npc_ai() {
        return None;
    }
    let entered = |at: f32| EVENT_LOCK.min(scene.stop_time() - at + LAST_LOCK);
    Some(match event.kind {
        // A sequence enters the scene once, at its start, then holds from think to think.
        EventType::Sequence => (entered(event.start) - (at - event.start)).max(LAST_LOCK),
        _ => entered(at),
    })
}

impl Scene {
    /// IsInLockedScene: a scene's sequence, move or turn has the NPC.
    pub fn scene_locked(&self, id: usize) -> bool {
        let lock = self.scene_actors.until.get(&id);
        lock.is_some_and(|(until, _)| *until > self.time)
    }
    /// EnterSceneSequence's answer for an NPC with an AI of its own: refused, it goes on with what
    /// it does, and the scene only moves its head and torso.
    pub fn refuse_scene(&mut self, id: usize, refused: bool) {
        if refused {
            self.scene_actors.until.remove(&id);
            self.scene_actors.refused.insert(id);
        } else {
            self.scene_actors.refused.remove(&id);
        }
    }
    pub(super) fn scene_refused(&self, id: usize) -> bool {
        self.scene_actors.refused.contains(&id)
    }
    /// The scene's running events lock their NPCs (also while the scene is paused).
    pub(super) fn lock_scene_actors(&mut self, id: usize, scene: &Choreography, play: &Playback) {
        for &index in scene.order.iter().take(play.next) {
            let event = &scene.data.events[index];
            if !event.covers(play.elapsed)
                || event.kind == EventType::Face && !play.face_targets.contains_key(&index)
            {
                continue;
            }
            let Some(actor) = event.actor.and_then(|a| play.actors[a]) else {
                continue;
            };
            if let Some(lock) = lock(&scene.data, event, play.elapsed as f32) {
                let until = self.time + f64::from(lock);
                let held = self.scene_actors.until.entry(actor).or_insert((until, id));
                if held.0 <= until {
                    *held = (until, id);
                }
            }
        }
    }
    /// ClearSceneLock: a canceled scene lets go of its NPCs.
    pub(super) fn cancel_scene_locks(&mut self, scene: usize) {
        let last = self.time + f64::from(LAST_LOCK);
        for (until, owner) in self.scene_actors.until.values_mut() {
            if *owner == scene {
                *until = until.min(last);
            }
        }
    }
}
