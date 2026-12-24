//! SCHED_IDLE_STAND of the characters that stand on a map without the AI runtime: each time its
//! TASK_WAIT is over, TASK_SET_ACTIVITY picks one of the model's idle sequences again.
use super::Scene;
use modkit_core::World;
use std::collections::VecDeque;

/// Their classes: the story characters and the plain actors (genericactor.cpp).
const STANDING: [&str; 9] = [
    "cycler_actor",
    "generic_actor",
    "npc_breen",
    "npc_eli",
    "npc_gman",
    "npc_kleiner",
    "npc_monk",
    "npc_mossman",
    "npc_vortigaunt",
];
/// TASK_WAIT 5 in whole thinks of 0.105 s. Native (owned game, a recorded walk through
/// d1_trainstation_01): idles change at multiples of 5.04 s.
const WAIT: f64 = 5.04;

/// When which character picks its next idle.
#[derive(Clone, Default)]
pub(super) struct Standing {
    /// How many of the world's entities were looked at (some are added while the game runs).
    seen: usize,
    /// Soonest first: every pick is a full wait after the last.
    picks: VecDeque<(f64, usize)>,
}

impl Scene {
    /// The characters whose wait is over pick their idle; what a script, a scene's sequence or a
    /// walk plays on one stays.
    pub(super) fn pick_standing_idles(&mut self, world: &World) {
        let known = self.scene_actors.standing.seen;
        for (id, entity) in world.entities.iter().enumerate().skip(known) {
            if STANDING.contains(&entity.class()) {
                self.scene_actors
                    .standing
                    .picks
                    .push_back((self.time + WAIT, id));
            }
        }
        self.scene_actors.standing.seen = world.entities.len();
        while let Some(&(at, id)) = self.scene_actors.standing.picks.front() {
            if at > self.time {
                break;
            }
            self.scene_actors.standing.picks.rotate_left(1);
            if let Some(last) = self.scene_actors.standing.picks.back_mut() {
                last.0 = at + WAIT;
            }
            if !self.states[id].killed && !self.script_holds(id) && self.idles(world, id) {
                self.ai_reselect_activity(world, id, "ACT_IDLE");
            }
        }
    }

    /// Whether the actor plays one of its model's ACT_IDLE sequences.
    fn idles(&self, world: &World, id: usize) -> bool {
        let playing = &self.states[id].animation;
        (world.model_instances.iter())
            .find(|i| i.entity == Some(id))
            .and_then(|i| world.rigs.get(&i.asset_key()))
            .is_some_and(|rig| {
                rig.sequences.iter().any(|s| {
                    s.activity.eq_ignore_ascii_case("ACT_IDLE")
                        && s.name.eq_ignore_ascii_case(playing)
                })
            })
    }
}
