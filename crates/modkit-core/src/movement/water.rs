//! The player in water: `CGameMovement::CheckWater`, `WaterMove`, `CheckWaterJump`, `WaterJump`
//! and the deep half of `FullWalkMove`. The installed game's server has the same rules as the
//! Source SDK. That the player swims at all, his depths and his strokes came with
//! @OrbitalMan's PR #5.

use super::{slide, CollisionWorld, Input, Player, HULL_MINS};
use crate::Liquid;
use glam::{Vec2, Vec3};

/// How deep he is in (`WL_Feet`, `WL_Waist`, `WL_Eyes`); 0 is dry.
pub const FEET: u8 = 1;
pub const WAIST: u8 = 2;
pub const EYES: u8 = 3;

/// Of the wished speed, what water leaves.
const SHARE: f32 = 0.8;
/// How fast he sinks who does nothing.
const SINK: f32 = 60.;
/// Between two strokes that are heard, milliseconds.
const STROKE: f32 = 1000.;
/// cl_forwardspeed and cl_sidespeed, cl_upspeed.
const COMMAND: Vec3 = Vec3::new(450., 450., 320.);
/// m_flStepSize and one.
const OVER_A_STEP: f32 = 19.;

/// A hop out of the water, over the edge in front.
#[derive(Clone, Copy, Debug)]
struct Hop {
    along: Vec2,
    /// Milliseconds.
    left: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Swim {
    hop: Option<Hop>,
    /// Until the next stroke is heard, milliseconds.
    quiet: f32,
}

impl Swim {
    pub(super) fn hopping(&self) -> bool {
        self.hop.is_some()
    }
}

impl Player {
    /// CheckWater: just above the feet, the middle of the hull, the eyes.
    pub(super) fn check_water(&mut self, world: &impl CollisionWorld) {
        self.liquid = world.liquid(self.feet + Vec3::Z);
        let up_to = |height: f32| world.liquid(self.feet + Vec3::Z * height).is_some();
        self.water = if self.liquid.is_none() {
            0
        } else if !up_to(self.hull_maxs().z * 0.5) {
            FEET
        } else if !up_to(self.eye_height) {
            WAIST
        } else {
            EYES
        };
    }

    /// A bobbing hull can move into a swimmer between two ticks. Puts him out along a clear
    /// axis, before the slow search for a free place holds him.
    pub(super) fn leave_contact(&mut self, world: &impl CollisionWorld) {
        let maxs = self.hull_maxs();
        let inside = |feet: Vec3| world.trace_hull(feet, feet, HULL_MINS, maxs).start_solid;
        if self.water < WAIST || !inside(self.feet) {
            return;
        }
        for axis in Vec3::AXES.into_iter().rev().flat_map(|axis| [axis, -axis]) {
            let outside = self.feet + axis * 2.;
            let back = world.trace_hull(outside, self.feet, HULL_MINS, maxs);
            if !back.start_solid && back.fraction < 1. && back.normal.dot(axis) > 0.7 {
                let free = outside.lerp(self.feet, back.fraction);
                if !inside(free) {
                    self.feet = free;
                    self.stuck_last = 0;
                    return;
                }
            }
        }
    }

    /// ReduceTimers, as far as swimming goes.
    pub(super) fn rest_from_stroke(&mut self, dt: f32) {
        self.stroke = false;
        self.swim.quiet = (self.swim.quiet - dt * 1000.).max(0.);
    }

    /// Off a ladder, out of a barnacle's tongue: nothing of a hop is left.
    pub(super) fn no_hop(&mut self) {
        self.swim.hop = None;
    }

    /// The tick of somebody who is in up to his waist or hops out.
    pub(super) fn swim(&mut self, input: &Input, world: &impl CollisionWorld, dt: f32) {
        if let Some(hop) = self.swim.hop {
            if self.water < WAIST {
                self.velocity.z -= self.half_gravity(dt);
            }
            self.velocity = hop.along.extend(self.velocity.z);
            let left = hop.left - dt * 1000.;
            self.swim.hop = (left > 0. && self.water > 0).then_some(Hop { left, ..hop });
            self.grounded = false;
            self.swept_velocity = self.velocity;
            self.slide(world, dt);
            self.check_water(world);
            return;
        }
        if self.water == WAIST {
            self.try_hop(input.yaw, world);
        }
        if input.jump && !self.swim.hopping() && !self.dead {
            self.stroke();
        }
        self.water_move(input, world, dt);
        self.categorize(world);
        if self.grounded {
            self.velocity.z = 0.;
        }
    }

    /// CheckJumpButton of a swimmer: it lifts him in every tick the key is down.
    fn stroke(&mut self) {
        self.grounded = false;
        self.velocity.z = match self.liquid {
            Some(Liquid::Slime) => 80.,
            _ => 100.,
        };
        if self.swim.quiet <= 0. {
            self.swim.quiet = STROKE;
            self.stroke = true;
        }
    }

    /// CheckWaterJump: an edge in front of the waist with room over it and a floor behind it
    /// lifts him out, whatever keys are down.
    fn try_hop(&mut self, yaw: f32, world: &impl CollisionWorld) {
        let ahead = Vec2::from_angle(yaw).extend(0.);
        if self.velocity.z < -180. || self.velocity.truncate().extend(0.).dot(ahead) < 0. {
            return;
        }
        let maxs = self.hull_maxs();
        let waist = self.feet + (HULL_MINS + maxs) * 0.5;
        let edge = world.trace_hull(waist, waist + ahead * 24., HULL_MINS, maxs);
        if edge.fraction >= 1. {
            return;
        }
        let over = waist.with_z(self.eye().z + 8.);
        let beyond = over + ahead * 24.;
        if world.trace_hull(over, beyond, HULL_MINS, maxs).fraction < 1. {
            return;
        }
        let floor = world.trace_hull(beyond, beyond - Vec3::Z * 1024., HULL_MINS, maxs);
        if floor.fraction < 1. && floor.normal.z >= 0.7 {
            self.velocity.z = 256.;
            self.swim.hop = Some(Hop {
                along: edge.normal.truncate() * -50.,
                left: 2000.,
            });
        }
    }

    /// Where the keys lead a swimmer, and how fast.
    fn swim_wish(&self, input: &Input) -> Vec3 {
        let top = self.max_speed(input);
        let mut command =
            (Vec3::new(input.forward, input.side, input.up) * COMMAND).clamp_length_max(top);
        if self.crouched && self.grounded {
            command *= 1. / 3.;
        }
        let ((sy, cy), (sp, cp)) = (input.yaw.sin_cos(), input.pitch.sin_cos());
        let ahead = Vec3::new(cp * cy, cp * sy, sp);
        let mut wish = ahead * command.x + Vec3::new(sy, -cy, 0.) * command.y;
        wish.z += if input.jump {
            top
        } else if command == Vec3::ZERO {
            -SINK
        } else {
            // Whoever swims up gets there faster.
            command.z + (command.x * ahead.z * 2.).clamp(0., top)
        };
        wish.clamp_length_max(top) * SHARE
    }

    fn water_move(&mut self, input: &Input, world: &impl CollisionWorld, dt: f32) {
        let wish = self.swim_wish(input);
        let friction = if self.grounded {
            input.surface.player_friction()
        } else {
            self.surface_friction
        };
        let slower = self.velocity * (1. - dt * 4. * friction);
        self.velocity = if slower.length() < 0.1 {
            Vec3::ZERO
        } else {
            slower
        };
        // Speed in any direction counts against the wished one, unlike on land.
        let (speed, wished) = (self.velocity.length(), wish.length());
        if wished >= 0.1 && wished > speed {
            let gained = wish.normalize() * (10. * wished * dt * friction).min(wished - speed);
            self.velocity += gained;
            self.wish_velocity += gained;
        }
        self.swept_velocity = self.velocity;
        let base = self.base_velocity;
        self.velocity += base;
        self.swim_along(world, dt);
        self.velocity -= base;
    }

    /// The rest of WaterMove: where the velocity takes him.
    fn swim_along(&mut self, world: &impl CollisionWorld, dt: f32) {
        let (from, maxs) = (self.feet, self.hull_maxs());
        let to = from + self.velocity * dt;
        if world.trace_hull(from, to, HULL_MINS, maxs).fraction < 1. {
            if self.grounded {
                // It carries him along by itself.
                let base = self.base_velocity;
                self.velocity -= base;
                self.step_move(world, dt);
                self.velocity += base;
            } else {
                self.slide(world, dt);
            }
            return;
        }
        // Pressed down onto it from the height of a step, where there is room for that.
        let over = to + Vec3::Z * OVER_A_STEP;
        let down = world.trace_hull(over, to, HULL_MINS, maxs);
        if down.start_solid {
            self.slide(world, dt);
        } else {
            self.feet = over.lerp(to, down.fraction);
            self.step_height += self.feet.z - from.z;
        }
    }

    /// TryPlayerMove off the ground.
    fn slide(&mut self, world: &impl CollisionWorld, dt: f32) {
        let maxs = self.hull_maxs();
        (self.feet, self.velocity) = slide(
            world,
            self.feet,
            self.velocity,
            dt,
            HULL_MINS,
            maxs,
            self.grounded,
        );
    }
}

#[cfg(test)]
mod tests;
