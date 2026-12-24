//! What a move plays and how the body turns meanwhile: the weighted walk/run choice
//! (CAI_Navigator::GetMovementSequence) and CAI_Motor::MoveFacing's inputs.
use super::tracks::{checked_track, DirectionalStride};
use super::{Actor, Controller, GoalKey, Locomotion, MoveStyle};
use crate::ai::turn::Turn;
use modkit_core::animation::{Rig, RootMotion, Sequence};
use source_assets::models::MotionSequence;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// CAI_Motor::MoveFacing's inputs for one step of a move.
pub(crate) struct Gait<'a> {
    /// The played sequence's directional stride and the model's scale.
    pub stride: Option<(&'a DirectionalStride, f32)>,
    /// UpdateYaw's rate, degrees per second.
    pub yaw_rate: f32,
    /// The sequence has no move_yaw blend: the body faces the path, never a target.
    pub faces_path: bool,
}

impl Default for Gait<'_> {
    fn default() -> Self {
        Self {
            stride: None,
            yaw_rate: Turn::Base.max_yaw_speed("", true) * 10.,
            faces_path: false,
        }
    }
}

/// One sequence SelectWeightedSequence may answer with.
#[derive(Clone, Debug)]
struct Choice {
    weight: u32,
    name: String,
    track: RootMotion,
    stride: Option<Arc<DirectionalStride>>,
}

/// An actor's walk/run alternatives and the sequences without a move_yaw blend.
#[derive(Clone, Debug, Default)]
pub(super) struct Gaits {
    /// By style and whether it aims; only activities with more than one usable sequence.
    choices: BTreeMap<(MoveStyle, bool), Vec<Choice>>,
    faces_path: Vec<String>,
}

/// The sequences of `activity`, each name once.
pub(crate) fn sequences_of<'a>(
    rig: &'a Rig,
    activity: &'a str,
) -> impl Iterator<Item = &'a Sequence> {
    let mut seen = BTreeSet::new();
    rig.sequences.iter().filter(move |s| {
        s.activity.eq_ignore_ascii_case(activity) && seen.insert(s.name.to_lowercase())
    })
}

/// The played clip exists and blends nothing by move_yaw.
fn lacks_move_yaw(rig: &Rig, name: &str) -> bool {
    rig.clips.get(name).is_some_and(|clip| {
        !clip.layer.blend.as_ref().is_some_and(|grid| {
            grid.axes.iter().flatten().any(|axis| {
                rig.pose_parameters
                    .get(axis.parameter)
                    .is_some_and(|p| p.name.eq_ignore_ascii_case("move_yaw"))
            })
        })
    })
}

impl Locomotion {
    /// The other sequences of each style's activity, `(style, aiming, activity)`. One that is
    /// missing or has no plain forward track is left out of the draw.
    pub(crate) fn set_choices(
        &mut self,
        activities: &[(MoveStyle, bool, &str)],
        rig: &Rig,
        sequences: &BTreeMap<String, MotionSequence>,
    ) {
        for &(style, aiming, activity) in activities {
            let choices: Vec<_> = sequences_of(rig, activity)
                .filter_map(|s| {
                    let name = s.name.to_lowercase();
                    if lacks_move_yaw(rig, &name) {
                        self.gaits.faces_path.push(name.clone());
                    }
                    Some(Choice {
                        weight: s.weight.unsigned_abs(),
                        track: checked_track(sequences, &name, Some(activity)).ok()?,
                        stride: DirectionalStride::from_clip(rig, &name, sequences.get(&name)?)
                            .map(Arc::new),
                        name,
                    })
                })
                .collect();
            if let Some(first) = choices
                .first()
                .filter(|_| !aiming && self.failures.contains_key(&style))
            {
                self.names.insert(style, first.name.clone());
                self.tracks.insert(style, first.track.clone());
                self.aim.play_plain(style, first.stride.clone());
                self.failures.remove(&style);
            }
            if choices.len() > 1 {
                self.gaits.choices.insert((style, aiming), choices);
            }
        }
    }

    /// Every sequence a move may draw.
    pub(super) fn choice_names(&self) -> impl Iterator<Item = String> + '_ {
        self.gaits
            .choices
            .values()
            .flatten()
            .map(|c| c.name.clone())
    }

    /// SelectWeightedSequence for a new path's `style`.
    fn draw(&mut self, style: MoveStyle, seed: &mut u64) {
        let style = self.resolved(style);
        for aiming in [false, true] {
            let Some(choices) = self.gaits.choices.get(&(style, aiming)) else {
                continue;
            };
            let Some(choice) = modkit_core::animation::weighted_choice(
                choices.iter(),
                |c| c.weight,
                |total| (crate::ai::roll(seed) as f64 * f64::from(total)) as u32,
            ) else {
                continue;
            };
            if aiming {
                self.aim
                    .play_aim(style, &choice.name, choice.stride.clone());
            } else {
                self.names.insert(style, choice.name.clone());
                self.tracks.insert(style, choice.track.clone());
                self.aim.play_plain(style, choice.stride.clone());
            }
        }
    }
}

/// A new path picks its walk or run anew.
pub(super) fn draw(actors: &mut BTreeMap<usize, Actor>, key: GoalKey, style: MoveStyle) {
    if let Some(actor) = actors.get_mut(&key.actor) {
        let mut seed = actor.gait_seed;
        actor.locomotion.draw(style, &mut seed);
        actor.gait_seed = seed;
    }
}

/// The first seed of an actor's draws, never zero.
pub(super) fn seed(entity: usize) -> u64 {
    (entity as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

impl Controller {
    /// What the class turns at, standing and moving.
    pub fn set_turn(&mut self, entity: usize, turn: Turn) {
        if let Some(actor) = self.actors.get_mut(&entity) {
            actor.turn = turn;
        }
    }

    /// The blended motor's acceleration.
    pub fn set_accel(&mut self, entity: usize, accel: Option<super::blended::Accel>) {
        if let Some(actor) = self.actors.get_mut(&entity) {
            actor.accel = accel;
        }
    }

    /// Move with another weapon's or state's walk and run.
    pub fn set_locomotion(&mut self, entity: usize, weapon: &str) -> bool {
        let Some(actor) = self.actors.get_mut(&entity) else {
            return false;
        };
        match actor.variants.get(weapon) {
            Some(locomotion) => {
                actor.locomotion = locomotion.clone();
                true
            }
            None => false,
        }
    }

    /// How the body moves with `sequence` under the goal `key`.
    pub(crate) fn gait(&self, key: GoalKey, sequence: &str) -> Gait<'_> {
        let (Some(actor), Some(goal)) = (self.actors.get(&key.actor), self.goals.get(&key)) else {
            return Gait::default();
        };
        let (locomotion, style) = (&actor.locomotion, goal.request.style);
        let activity = match (locomotion.resolved(style), actor.aiming) {
            (MoveStyle::Walk, false) => "ACT_WALK",
            (MoveStyle::Walk, true) => "ACT_WALK_AIM",
            (MoveStyle::Run, false) => "ACT_RUN",
            (MoveStyle::Run, true) => "ACT_RUN_AIM",
            (MoveStyle::Custom, _) => "ACT_SCRIPT_CUSTOM_MOVE",
        };
        Gait {
            stride: locomotion
                .played_stride(style, actor.aiming)
                .filter(|_| {
                    locomotion
                        .played_name(style, actor.aiming)
                        .eq_ignore_ascii_case(sequence)
                })
                .map(|stride| (stride, actor.scale)),
            yaw_rate: actor.turn.max_yaw_speed(activity, true) * 10.,
            faces_path: (locomotion.gaits.faces_path.iter())
                .any(|name| name.eq_ignore_ascii_case(sequence)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{key, make_controller, pose, request, world};
    use super::*;
    use glam::Vec3;

    /// Each path draws its walk by weight and keeps it to its end.
    #[test]
    fn a_new_path_draws_its_walk_by_weight() {
        let mut controller = make_controller(None);
        let track = controller.actors[&7].locomotion.tracks[&MoveStyle::Walk].clone();
        let choice = |name: &str, weight| Choice {
            weight,
            name: name.to_owned(),
            track: track.clone(),
            stride: None,
        };
        let gaits = &mut controller.actors.get_mut(&7).unwrap().locomotion.gaits;
        gaits.choices.insert(
            (MoveStyle::Walk, false),
            vec![choice("walk", 1), choice("walk2", 3)],
        );
        let world = crate::physics::Physics::new(&world(vec![]));
        let mut second = 0;
        for event in 0..400 {
            let goal = GoalKey { event, ..key(7) };
            controller.request(goal, request(Vec3::X * 100.), pose(Vec3::ZERO), &world, &[]);
            let played = |c: &Controller| {
                let all = c.snapshots();
                all.into_iter().find(|s| s.key == goal)?.sequence
            };
            let first = played(&controller);
            assert!(first.is_some());
            controller.tick(&world, &[pose(Vec3::ZERO)], &[], 0.015, false);
            assert_eq!(played(&controller), first);
            second += usize::from(first.as_deref() == Some("walk2"));
            controller.cancel(goal);
            controller.forget(goal);
        }
        assert!((260..340).contains(&second), "{second} of 400");
        // A missing custom move falls back to the same weighted walk.
        let actor = controller.actors.get_mut(&7).unwrap();
        let before = actor.gait_seed;
        actor
            .locomotion
            .draw(MoveStyle::Custom, &mut actor.gait_seed);
        assert_ne!(actor.gait_seed, before);
    }
}
