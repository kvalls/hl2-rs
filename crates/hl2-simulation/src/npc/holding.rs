//! What keeps a walker with a goal in place: the pause of a fast headcrab's run, and the
//! transition between two poses.

use super::{Actor, Controller, Goal};

/// What the think that ends a transition may be late by.
const LATE: f64 = 0.2;

impl Controller {
    /// The AI's playback rate for the actor's moves (CFastHeadcrab::PrescheduleThink's run
    /// mode) and an optional sequence to hold in place: a paused goal stays active, does
    /// not move and reports that sequence; resuming restarts the move's cycle
    /// (SetActivity(ACT_RUN)).
    pub fn set_playback(&mut self, entity: usize, rate: f32, pause: Option<String>) {
        if let Some(actor) = self.actors.get_mut(&entity) {
            actor.playback_rate = if rate.is_finite() { rate.max(0.) } else { 1. };
            actor.pause_sequence = pause;
        }
    }

    /// CAI_Navigator::Move while a transition plays: the actor stands for `left` seconds, or until
    /// it is told that nothing holds it any more (`None`), and shows no walk.
    pub fn hold(&mut self, entity: usize, left: Option<f64>) {
        if let Some(actor) = self.actors.get_mut(&entity) {
            actor.held_until = left.map_or(0., |left| self.clock + left + LATE);
        }
    }
}

/// Whether a moving goal is held: no movement, the pause's own clock in animation_time. What
/// follows restarts the move's cycle.
pub(super) fn holds(goal: &mut Goal, actor: &Actor, clock: f64, dt: f32) -> bool {
    let held = actor.pause_sequence.is_some() || actor.held_until > clock;
    let pause = held && goal.state.is_moving();
    if pause != goal.paused {
        goal.paused = pause;
        goal.animation_time = 0.;
    }
    if pause {
        goal.animation_time += dt;
    }
    pause
}

#[cfg(test)]
mod tests {
    use super::super::tests::{key, make_controller, pose, request, world};
    use super::Controller;
    use crate::physics::Physics;
    use glam::Vec3;

    #[test]
    fn a_transition_keeps_a_walker_in_place_until_it_has_played() {
        let physics = Physics::new(&world(vec![]));
        let step = |controller: &mut Controller, feet: &mut Vec3| {
            let updates = controller.tick(&physics, &[pose(*feet)], &[], 0.1, false);
            let update = updates.into_iter().last().unwrap();
            *feet = update.feet;
            update.sequence
        };
        let mut controller = make_controller(None);
        let mut feet = Vec3::ZERO;
        controller.hold(7, Some(0.3));
        controller.request(key(1), request(Vec3::X * 400.), pose(feet), &physics, &[]);
        for _ in 0..3 {
            assert_eq!(step(&mut controller, &mut feet), None);
            assert_eq!(feet, Vec3::ZERO);
        }
        // What follows the transition has begun: he walks, and shows it.
        controller.hold(7, None);
        let walk = step(&mut controller, &mut feet);
        assert!(walk.is_some());
        assert!(feet.x > 0.);
        // Nobody tells him that it is over: he does not stand there for ever.
        let stood = feet;
        controller.hold(7, Some(0.1));
        assert_eq!(step(&mut controller, &mut feet), None);
        assert_eq!(feet, stood);
        for _ in 0..3 {
            step(&mut controller, &mut feet);
        }
        assert!(feet.x > stood.x);
        assert_eq!(step(&mut controller, &mut feet), walk);
    }
}
