//! What a goal's tick tells the host, and how far its walk has come for the scene that waits.
use super::{Goal, GoalBlockReason, GoalKey, GoalState};
use glam::Vec3;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize)]
pub struct MoveUpdate {
    pub key: GoalKey,
    pub feet: Vec3,
    pub yaw_degrees: f32,
    pub sequence: Option<String>,
    pub animation_time: f32,
    pub state: GoalState,
    pub contact_normal: Vec3,
    /// Door this NPC is blocked by and should open (AI navigator door handling).
    pub door: Option<usize>,
    /// Seconds the rest of a walk takes.
    pub time_left: Option<f32>,
}
impl MoveUpdate {
    pub fn progress(&self) -> Progress {
        Progress {
            arrived: self.state.is_arrived(),
            time_left: self.time_left,
        }
    }
}

/// How far a walk for a scene or a scripted_sequence has come.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub arrived: bool,
    /// Seconds the rest of it takes, as far as that is known.
    pub time_left: Option<f32>,
}
impl Progress {
    /// Whether a scene that waits for the walk goes on (Source SDK baseflex.cpp
    /// CheckSceneEventCompletion): the actor is there, or what is left of the walk fits into the
    /// `preload` seconds from the scene's pause to the MoveTo event's end.
    pub fn done_within(self, preload: f64) -> bool {
        self.arrived
            || self
                .time_left
                .is_some_and(|t| t > 0. && f64::from(t) <= preload)
    }
}
impl From<bool> for Progress {
    fn from(arrived: bool) -> Self {
        Self {
            arrived,
            time_left: None,
        }
    }
}

pub(super) fn of(
    key: GoalKey,
    goal: &Goal,
    doors: &BTreeSet<usize>,
    name: Option<String>,
) -> MoveUpdate {
    // Navigators open a route door ahead of contact: request it while walking the door
    // segment or within 96 units of its start.
    let ahead = |index: usize| goal.route.doors.get(index).copied().flatten();
    let lookahead = ahead(goal.next).or_else(|| {
        goal.route
            .feet
            .get(goal.next)
            .filter(|start| start.distance(goal.feet) <= 96.)
            .and_then(|_| ahead(goal.next + 1))
    });
    let door = match &goal.state {
        GoalState::Blocked(GoalBlockReason::Collision {
            blocker: Some(blocker),
            ..
        }) if doors.contains(blocker) => Some(*blocker),
        GoalState::Moving => lookahead,
        _ => None,
    };
    // Held in a transition it shows no walk: the scene plays what leads there.
    let walk = || goal.request.style.sequence().to_owned();
    let sequence = name.or_else(|| (!goal.paused).then(walk));
    MoveUpdate {
        door,
        key,
        feet: goal.feet,
        yaw_degrees: goal.yaw,
        sequence: sequence.filter(|_| goal.state.is_moving()),
        animation_time: goal.animation_time,
        state: goal.state.clone(),
        contact_normal: goal.contact_normal,
        time_left: goal.motor.time_left.filter(|_| goal.state.is_moving()),
    }
}
