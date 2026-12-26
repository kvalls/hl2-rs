//! What the player stands on: `CGameMovement::CategorizePosition` with its four sub-boxes, and
//! `StayOnGround`, which keeps his feet on stairs that lead down.

use super::{CollisionWorld, Player, HULL_MINS, JUMP_SPEED};
use glam::Vec3;

/// The steepest ground that carries him.
const WALKABLE: f32 = 0.7;
/// m_flStepSize.
const STEP: f32 = 18.;

impl Player {
    /// CategorizePosition: what he is in and whether he stands; returns how much of the two
    /// units under the feet is free.
    pub(super) fn categorize(&mut self, world: &impl CollisionWorld) -> f32 {
        self.check_water(world);
        let gap = self.touch_ground(world);
        // CategorizePosition resets friction first. Its rapid-ascent return
        // precedes the failed-ground test which assigns quarter friction.
        // Optimized WALK carries this result into the next tick's AirAccelerate.
        let floats = self.velocity.z > 0. && self.velocity.z <= JUMP_SPEED && !self.grounded;
        self.surface_friction = if floats { 0.25 } else { 1. };
        gap
    }

    /// Whether something within two units under the hull carries him, or, where that is too
    /// steep, under a quarter of it (`TryTouchGroundInQuadrants`).
    pub(super) fn touch_ground(&mut self, world: &impl CollisionWorld) -> f32 {
        let (feet, below) = (self.feet, self.feet - Vec3::Z * 2.);
        let (mins, maxs) = (HULL_MINS, self.hull_maxs());
        let ground = world.trace_hull(feet, below, mins, maxs);
        let carries = |mins: Vec3, maxs: Vec3| {
            let part = world.trace_hull(feet, below, mins, maxs);
            part.fraction < 1. && part.normal.z >= WALKABLE
        };
        let quarters = || {
            [(false, false), (true, true), (false, true), (true, false)]
                .into_iter()
                .any(|(east, north)| {
                    let mut low = mins;
                    let mut high = maxs;
                    if east {
                        low.x = 0.
                    } else {
                        high.x = 0.
                    }
                    if north {
                        low.y = 0.
                    } else {
                        high.y = 0.
                    }
                    carries(low, high)
                })
        };
        self.grounded = self.velocity.z <= JUMP_SPEED
            && ground.fraction < 1.
            && (ground.normal.z >= WALKABLE || quarters());
        ground.fraction
    }

    /// StayOnGround: whoever walked keeps his feet on what is up to a step lower.
    pub(super) fn stay_on_ground(&mut self, world: &impl CollisionWorld) {
        let maxs = self.hull_maxs();
        let above = self.feet + Vec3::Z * 2.;
        let up = world.trace_hull(self.feet, above, HULL_MINS, maxs);
        let start = self.feet.lerp(above, up.fraction);
        let end = self.feet - Vec3::Z * STEP;
        let down = world.trace_hull(start, end, HULL_MINS, maxs);
        let lands = down.fraction > 0. && down.fraction < 1. && !down.start_solid;
        if lands && down.normal.z >= WALKABLE {
            let feet = start.lerp(end, down.fraction);
            if (feet.z - self.feet.z).abs() > 1. / 64. {
                self.feet = feet;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::{Input, TICK};
    use crate::{Brush, Plane, World};

    fn brush(planes: &[(Vec3, f32)]) -> Brush {
        let plane = |&(normal, distance): &(Vec3, f32)| Plane { normal, distance };
        Brush {
            contents: 1,
            planes: planes.iter().map(plane).collect(),
        }
    }

    fn block(min: Vec3, max: Vec3) -> Brush {
        brush(&[
            (Vec3::X, max.x),
            (Vec3::NEG_X, -min.x),
            (Vec3::Y, max.y),
            (Vec3::NEG_Y, -min.y),
            (Vec3::Z, max.z),
            (Vec3::NEG_Z, -min.z),
        ])
    }

    const AHEAD: Input = Input {
        forward: 1.,
        side: 0.,
        up: 0.,
        yaw: 0.,
        pitch: 0.,
        jump: false,
        crouch: false,
        sprint: false,
        slow: false,
        max_speed: None,
        surface: crate::movement::GroundSurface {
            friction: 0.8,
            max_speed_factor: 1.,
            jump_factor: 1.,
        },
        leash: None,
        no_steps: false,
    };

    #[test]
    fn his_feet_stay_on_stairs_that_lead_down() {
        let step = |n: i32| {
            let (x, z) = (n as f32 * 12., n as f32 * -8.);
            block(Vec3::new(x, -99., z - 500.), Vec3::new(x + 12., 99., z))
        };
        let world = World {
            brushes: (0..40).map(step).collect(),
            ..Default::default()
        };
        let mut player = Player::new(Vec3::new(17., 0., 64.));
        for tick in 0..100 {
            player.step(AHEAD, &world, TICK);
            assert!(player.grounded && player.landed.is_none(), "tick {tick}");
        }
        assert!(
            player.feet.x > 250. && player.feet.z < -140.,
            "{}",
            player.feet
        );
        // Over an edge higher than a step he falls.
        let world = World {
            brushes: vec![
                block(Vec3::new(-99., -99., -500.), Vec3::new(0., 99., 0.)),
                block(Vec3::new(0., -99., -500.), Vec3::new(999., 99., -30.)),
            ],
            ..Default::default()
        };
        let mut player = Player::new(Vec3::new(-40., 0., 64.));
        let mut fell = false;
        for _ in 0..60 {
            player.step(AHEAD, &world, TICK);
            fell |= !player.grounded;
        }
        assert!(fell && (player.feet.z + 30.).abs() < 0.1, "{}", player.feet);
    }

    #[test]
    fn the_floor_behind_him_carries_him_at_the_foot_of_a_steep_slope() {
        let slant = Vec3::new(-0.866_025_4, 0., 0.5);
        let slope = brush(&[
            (slant, 0.),
            (Vec3::X, 200.),
            (Vec3::Y, 99.),
            (Vec3::NEG_Y, 99.),
            (Vec3::Z, 150.),
            (Vec3::NEG_Z, 0.),
            (Vec3::NEG_X, 0.),
        ]);
        let floor = block(Vec3::new(-300., -99., -8.), Vec3::new(300., 99., 0.));
        let world = World {
            brushes: vec![floor, slope],
            ..Default::default()
        };
        let mut player = Player::new(Vec3::new(-60., 0., 64.));
        while player.feet.z < 0.5 {
            assert!(player.ticks < 100, "{}", player.feet);
            player.step(AHEAD, &world, TICK);
            assert!(player.grounded || player.ticks < 3, "{}", player.feet);
        }
        // The front edge of his hull is on the slope, the rest over the floor.
        assert!(
            player.feet.x > -16. && player.feet.z < 2.,
            "{}",
            player.feet
        );
        assert_eq!(player.velocity.z, 0.);
    }
}
