//! Whom an NPC turns its body to while it walks: CAI_Motor's facing queue (SDK ai_motor.cpp
//! AddFacingTarget and GetFacingDirection, ai_interest_target.cpp). Scenes' FACE events and move
//! and shoot fill it; the legs keep to the path through move_yaw.
use crate::attention::Target;
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Interest {
    target: Target,
    point: Vec3,
    importance: f32,
    added: f64,
    until: f64,
}

#[derive(Clone, Debug, Default)]
pub struct FacingQueue(Vec<Interest>);

impl FacingQueue {
    /// AddFacingTarget without a ramp. A target already there moves to the end of the queue; two
    /// events that ask for it in the same think leave the stronger.
    pub fn add(
        &mut self,
        (now, seconds): (f64, f64),
        target: Target,
        point: Vec3,
        mut importance: f32,
    ) {
        self.0.retain(|old| old.until >= now);
        if let Some(at) = self.0.iter().position(|old| old.target == target) {
            let old = self.0.remove(at);
            if old.added == now {
                importance = importance.max(old.importance);
            }
        }
        self.0.push(Interest {
            target,
            point,
            importance,
            added: now,
            until: now + seconds,
        });
    }

    /// MoveFacing's yaw in degrees for a body at `feet` whose path (or turn script) wants
    /// `path_yaw`: each target in turn takes its share of the direction.
    pub fn yaw(&self, now: f64, feet: Vec3, path_yaw: f32) -> f32 {
        let (mut toward, mut rest) = (Vec2::ZERO, 1.);
        for interest in self.0.iter().filter(|i| i.until >= now) {
            let to = (interest.point - feet).truncate().normalize_or_zero();
            let share = interest.importance.clamp(0., 1.);
            toward = (toward * (1. - share) + to * share).normalize_or_zero();
            rest *= 1. - share;
        }
        let path = Vec2::from_angle(path_yaw.to_radians());
        let direction = path * rest + toward * (1. - rest);
        if toward == Vec2::ZERO || direction.length_squared() < 1e-8 {
            return path_yaw;
        }
        direction.to_angle().to_degrees()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_take_their_share_of_the_paths_direction_until_they_expire() {
        let mut queue = FacingQueue::default();
        assert_eq!(queue.yaw(0., Vec3::ZERO, 30.), 30.);
        let left = Vec3::Y * 64.;
        queue.add((0., 0.2), Target::Player, left, 0.5);
        assert!((queue.yaw(0.1, Vec3::ZERO, 0.) - 45.).abs() < 1e-3);
        // The same target again replaces itself; within one think the stronger event counts.
        queue.add((0.1, 0.2), Target::Player, left, 1.);
        queue.add((0.1, 0.2), Target::Player, left, 0.25);
        assert!((queue.yaw(0.1, Vec3::ZERO, 0.) - 90.).abs() < 1e-3);
        // A later target at full importance hides the earlier one.
        queue.add((0.2, 0.2), Target::Entity(4), Vec3::X * -64., 1.);
        assert!((queue.yaw(0.2, Vec3::ZERO, 90.).abs() - 180.).abs() < 1e-3);
        assert_eq!(queue.yaw(0.5, Vec3::ZERO, 90.), 90.);
    }
}
