//! What carries the player along while he moves on his own (Source SDK `game/server/triggers.cpp`
//! CTriggerPush, `game/server/player_command.cpp` CheckMovingGround): the base velocity counts for
//! each move and is not his own speed. After @OrbitalMan's PR #5, which forgets it when it ends.

use super::{CollisionWorld, Player};
use glam::Vec3;

impl Player {
    /// The push of this tick, zero without one. What a push that has ended gave stays with him.
    pub fn set_base_velocity(&mut self, push: Vec3, dt: f32) {
        if push == Vec3::ZERO {
            self.velocity += self.base_velocity * (1. + dt * 0.5);
        } else if push.z > 0. && self.grounded {
            self.grounded = false;
            self.feet.z += 1.;
        }
        self.base_velocity = push;
    }

    /// StartGravity: half a step of it, and the upward part of a push all at once.
    pub(super) fn start_gravity(&mut self, dt: f32) {
        self.velocity.z += std::mem::take(&mut self.base_velocity.z) * dt - self.half_gravity(dt);
    }

    /// `go` with the base velocity on top of his own.
    pub(super) fn carried_along<W: CollisionWorld>(
        &mut self,
        (world, dt): (&W, f32),
        go: fn(&mut Self, &W, f32),
    ) {
        self.velocity += self.base_velocity;
        go(self, world, dt);
        self.velocity -= self.base_velocity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::{Input, TICK};
    use crate::{Brush, World};

    fn floor() -> World {
        let (min, max) = (Vec3::new(-4096., -4096., -64.), Vec3::new(4096., 4096., 0.));
        World {
            brushes: vec![Brush::cuboid(min, max, 1)],
            ..Default::default()
        }
    }

    #[test]
    fn a_push_carries_him_and_stays_as_his_own_speed_when_it_ends() {
        let world = floor();
        // In the air, where nothing rubs it off.
        let mut player = Player::new(Vec3::new(0., 0., 2000.));
        let push = Vec3::X * 120.;
        for _ in 0..10 {
            player.set_base_velocity(push, TICK);
            player.step(Input::default(), &world, TICK);
        }
        assert!((player.feet.x - 120. * 10. * TICK).abs() < 1e-3);
        assert!(player.velocity.x.abs() < 1e-4, "it is not his own yet");
        player.set_base_velocity(Vec3::ZERO, TICK);
        assert!((player.velocity.x - 120. * (1. + TICK / 2.)).abs() < 1e-3);
        assert_eq!(player.base_velocity, Vec3::ZERO);
    }

    #[test]
    fn an_upward_push_works_against_gravity() {
        let world = floor();
        let mut player = Player::new(Vec3::new(0., 0., 2000.));
        for _ in 0..20 {
            player.set_base_velocity(Vec3::Z * 600., TICK);
            player.step(Input::default(), &world, TICK);
        }
        assert!(player.velocity.z.abs() < 1e-3, "it holds him up");
        let mut standing = Player::new(Vec3::Z * 64.);
        standing.step(Input::default(), &world, TICK);
        assert!(standing.grounded);
        for _ in 0..20 {
            standing.set_base_velocity(Vec3::Y * 100., TICK);
            standing.step(Input::default(), &world, TICK);
        }
        assert!((standing.feet.y - 30.).abs() < 0.5, "{}", standing.feet);
        assert!(standing.velocity.length() < 1., "friction leaves it alone");
    }
}
