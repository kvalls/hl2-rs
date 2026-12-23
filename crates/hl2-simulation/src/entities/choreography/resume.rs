//! Whether a scene's section still waits for its actors (the events flagged "resume").
use super::{ChoreoScene, Playback, Scene};
use crate::npc::GoalKey;
use source_assets::scenes::EventType;

impl Scene {
    /// Whether an event holds the section that paused the scene at `at`: a walk whose rest does
    /// not fit into the event's own rest, or an event nothing reports the end of.
    pub(super) fn section_blocked(
        &self,
        id: usize,
        scene: &ChoreoScene,
        play: &Playback,
        at: f64,
    ) -> bool {
        scene.events.iter().enumerate().any(|(event, e)| {
            if !e.active() || !e.resume_condition() || f64::from(e.start) > at {
                return false;
            }
            let Some(actor) = e.actor.and_then(|a| play.actors[a]) else {
                return false;
            };
            let key = GoalKey {
                scene: id,
                event,
                actor,
            };
            // An event without an end leaves no time: its walk has to arrive.
            let preload = e.end.map_or(-1., |end| f64::from(end) - at);
            let walk = self.movement_ready.get(&key);
            e.kind != EventType::MoveTo || !walk.is_some_and(|w| w.done_within(preload))
        })
    }
}
