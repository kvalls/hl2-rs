//! The player's legs: crouching, standing up and the jump that draws them up
//! (`CGameMovement::Duck` with its helpers, as single player has it).
//!
//! On the ground a crouch takes a moment, and only its end makes the hull small. In the air it
//! draws the feet up at once. A jump does that by itself for half a second, so it clears not 21
//! units but 57, and the feet come down on whatever is under them by then.

use super::{CollisionWorld, Player, DUCKED_HULL_MAXS, HULL_MAXS, HULL_MINS};
use glam::Vec3;

/// TIME_TO_DUCK, TIME_TO_UNDUCK: how long going down and standing up take, milliseconds.
const DOWN: f32 = 400.;
const UP: f32 = 200.;
/// GAMEMOVEMENT_JUMP_TIME: how long a jump keeps the legs drawn up.
const JUMP: f32 = 510.;
/// Long enough ago for all of that to be over.
const LONG_AGO: f32 = 1000.;
/// How high the view is over the feet: VEC_VIEW, VEC_DUCK_VIEW, VEC_DEAD_VIEWHEIGHT.
pub const STANDING_VIEW: f32 = 64.;
pub const CROUCHED_VIEW: f32 = 28.;
const DEAD_VIEW: f32 = 14.;
/// What the feet gain when they are drawn up.
const DRAWN_UP: f32 = HULL_MAXS.z - DUCKED_HULL_MAXS.z;

#[derive(Clone, Debug)]
pub(super) struct Legs {
    /// The crouch key was down in the last tick.
    key: bool,
    /// On the way into a crouch or out of it, and since when.
    pub(super) moving: bool,
    since: f32,
    /// How much longer a jump keeps them up; it was a jump that did it.
    jump: f32,
    jumped: bool,
    /// Since when the view comes up, after they came down on something.
    landing: Option<f32>,
}

impl Default for Legs {
    fn default() -> Self {
        Self {
            key: false,
            moving: false,
            since: LONG_AGO,
            jump: 0.,
            jumped: false,
            landing: None,
        }
    }
}

/// SimpleSpline.
fn eased(part: f32) -> f32 {
    part * part * (3. - 2. * part)
}

impl Player {
    /// Nobody jumps while he stands up from a crouch or just came down from a jump.
    pub(super) fn legs_free(&self) -> bool {
        !(self.legs.moving && self.crouched) && self.legs.landing.is_none()
    }

    /// He jumps: the next tick draws the legs up.
    pub(super) fn draw_legs(&mut self) {
        (self.legs.jump, self.legs.jumped) = (JUMP, true);
    }

    /// Stands with nothing under way, as after a teleport or a new life.
    pub fn stand(&mut self) {
        self.legs = Legs::default();
        self.crouched = false;
        self.eye_height = STANDING_VIEW;
    }

    /// What the crouch key and a jump do to the hull and the view this tick; `grounded` is how
    /// the player stood before it.
    pub fn duck(&mut self, crouch: bool, grounded: bool, world: &impl CollisionWorld, dt: f32) {
        let passed = dt * 1000.;
        self.legs.since = (self.legs.since + passed).min(LONG_AGO);
        self.legs.jump = (self.legs.jump - passed).max(0.);
        let before = std::mem::replace(&mut self.legs.key, crouch);
        if self.dead {
            if self.crouched && self.can_stand(grounded, world) {
                self.stand_up(grounded);
            }
            // Event_Killed sets the dead view offset at once.
            self.eye_height = DEAD_VIEW;
            return;
        }
        if let Some(since) = &mut self.legs.landing {
            *since += passed;
            let rest = 1. - *since / UP;
            self.view_from(rest.max(0.));
            if rest < 0. {
                self.legs.landing = None;
            }
        }
        let landing = self.legs.landing.is_some();
        if self.legs.jump > 0. {
            if !self.crouched {
                self.crouch_down(false);
            } else if !crouch {
                self.come_down(world);
            }
        } else if crouch {
            // A press while the view still comes up from a jump is lost.
            if !before && !self.crouched && !landing {
                (self.legs.moving, self.legs.since) = (true, 0.);
            }
            if self.legs.moving && !landing {
                if self.crouched || !grounded || self.legs.since > DOWN {
                    self.crouch_down(grounded);
                } else {
                    self.view_from(self.legs.since / DOWN);
                }
            }
        } else if self.crouched || self.legs.moving {
            self.rise(before, grounded, world);
        }
    }

    /// The key is up and he is not standing yet; `released`: just now.
    fn rise(&mut self, released: bool, grounded: bool, world: &impl CollisionWorld) {
        let landing = self.legs.landing.is_some();
        if self.legs.jumped {
            self.come_down(world);
        }
        if landing || !(self.crouched || self.legs.moving) {
            return;
        }
        if released {
            // Not all the way down yet: the way back is as much shorter.
            self.legs.since = if self.crouched {
                0.
            } else {
                UP * (1. - self.legs.since / DOWN)
            };
        }
        if !self.can_stand(grounded, world) {
            // The whole way up begins where there is room again.
            (self.crouched, self.legs.moving, self.legs.since) = (true, false, 0.);
            self.eye_height = CROUCHED_VIEW;
        } else if !grounded || self.legs.since > UP {
            self.stand_up(grounded);
        } else {
            self.legs.moving = true;
            self.view_from(1. - self.legs.since / UP);
        }
    }

    /// The view on its way between standing (0) and crouched (1).
    fn view_from(&mut self, crouched: f32) {
        self.eye_height =
            STANDING_VIEW + (CROUCHED_VIEW - STANDING_VIEW) * eased(crouched.clamp(0., 1.));
    }

    /// FinishDuck, StartUnDuckJump: the hull is small; off the ground the feet come up and the
    /// view stays where it was.
    fn crouch_down(&mut self, grounded: bool) {
        self.legs.moving = false;
        self.eye_height = CROUCHED_VIEW;
        if !std::mem::replace(&mut self.crouched, true) && !grounded {
            self.feet.z += DRAWN_UP;
        }
    }

    /// Where the feet of the standing hull are.
    fn standing_feet(&self, grounded: bool) -> Vec3 {
        if grounded {
            self.feet
        } else {
            self.feet - Vec3::Z * DRAWN_UP
        }
    }

    /// CanUnduck: the standing hull has room on the whole way there.
    fn can_stand(&self, grounded: bool, world: &impl CollisionWorld) -> bool {
        let trace = world.trace_hull(
            self.feet,
            self.standing_feet(grounded),
            HULL_MINS,
            HULL_MAXS,
        );
        !trace.start_solid && trace.fraction == 1.
    }

    /// FinishUnDuck.
    fn stand_up(&mut self, grounded: bool) {
        self.feet = self.standing_feet(grounded);
        self.stand_as_he_is();
    }

    /// CanUnDuckJump, FinishUnDuckJump: once something is near enough under the drawn-up feet
    /// to stand on, he stands on it, and the view follows.
    fn come_down(&mut self, world: &impl CollisionWorld) {
        let down = self.feet - Vec3::Z * DRAWN_UP;
        let trace = world.trace_hull(self.feet, down, HULL_MINS, DUCKED_HULL_MAXS);
        if trace.fraction >= 1. {
            return;
        }
        let feet = self.feet.lerp(down, trace.fraction);
        if world
            .trace_hull(feet, feet, HULL_MINS, HULL_MAXS)
            .start_solid
        {
            return;
        }
        let eye = self.eye();
        self.feet = feet;
        self.stand_as_he_is();
        self.eye_height = eye.z - feet.z;
        self.legs.landing = Some(UP * trace.fraction);
    }

    fn stand_as_he_is(&mut self) {
        let key = self.legs.key;
        self.stand();
        self.legs.key = key;
    }
}

#[cfg(test)]
mod tests;
