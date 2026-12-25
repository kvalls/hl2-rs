//! phys_pulleyconstraint (Source SDK server/physconstraint.cpp CPhysPulley): two ropes over two
//! fixed wheels, one to each object, tied together: the first's length and `gearratio` times the
//! second's never exceed what they were when it was made, plus `addlength`. Rapier has no such
//! joint, so the pull is worked out here, before the step in which it acts.

use super::super::SCALE;
use super::{number, parse_vec3, Physics};
use glam::Vec3;
use modkit_core::Entity;
use rapier3d::prelude::{RigidBody, RigidBodyHandle, RigidBodySet};

/// How much of a rope that is too long comes back in a step.
const GIVE_BACK: f32 = 0.2;
/// The most that one step may change the guess of what else pulls on the ropes, in steps of
/// gravity.
const MOST_ELSE: f32 = 40.;

pub(in crate::physics) struct Pulley {
    /// Where each rope is tied, in its object's frame, and its wheel (meters).
    ties: [Vec3; 2],
    wheels: [Vec3; 2],
    ratio: f32,
    /// The ropes' length (meters).
    length: f32,
    /// SF_PULLEY_RIGID: they push as well as they pull.
    rigid: bool,
    /// How fast the ropes grew before the last pull, and that pull (kg m/s).
    last: Option<(f32, f32)>,
}

/// One rope now.
struct Rope {
    at: Vec3,
    /// From the wheel to the tie.
    along: Vec3,
    length: f32,
}

/// What one unit of impulse along `along` at `at` does to the speed of that point there.
fn mobility(body: &RigidBody, at: Vec3, along: Vec3) -> f32 {
    if !body.is_dynamic() || !body.is_enabled() {
        return 0.;
    }
    let props = body.mass_properties().local_mprops;
    let frame = *body.rotation() * props.principal_inertia_local_frame;
    let turn = frame.inverse() * (at - body.center_of_mass()).cross(along);
    // The square roots of the inverse inertia, as Rapier stores the inertia itself.
    let inertia = props.principal_inertia();
    let part = |i: usize| {
        if inertia[i] > 0. {
            turn[i] * turn[i] / inertia[i]
        } else {
            0.
        }
    };
    props.inv_mass + part(0) + part(1) + part(2)
}

impl Pulley {
    /// `ends`: each object and where its rope is tied (world units).
    pub(super) fn new(
        e: &Entity,
        ends: [(RigidBodyHandle, Vec3); 2],
        rigid: bool,
        bodies: &RigidBodySet,
    ) -> Option<Self> {
        let wheels = [e.origin(), e.get("position2").and_then(parse_vec3)?];
        let ratio = number(e, "gearratio");
        // totalLength takes the ratio as it is, the ropes take 1 instead of 0.
        let ratio = if ratio == 0. { 1. } else { ratio };
        let length = ends[0].1.distance(wheels[0]) + ends[1].1.distance(wheels[1]) * ratio;
        let tie = |(body, at): (RigidBodyHandle, Vec3)| {
            let body = bodies.get(body)?;
            Some(body.position().inverse_transform_point(at * SCALE))
        };
        Some(Self {
            ties: [tie(ends[0])?, tie(ends[1])?],
            wheels: wheels.map(|wheel| wheel * SCALE),
            ratio,
            length: (length + number(e, "addlength")) * SCALE,
            rigid,
            last: None,
        })
    }

    /// The pull of the last step (kg m/s).
    pub(super) fn pulled(&self) -> f32 {
        self.last.map_or(0., |(_, pull)| pull)
    }

    fn rope(&self, side: usize, body: &RigidBody) -> Rope {
        let at = body.position().transform_point(self.ties[side]);
        let rope = at - self.wheels[side];
        Rope {
            at,
            along: rope.normalize_or_zero(),
            length: rope.length(),
        }
    }

    /// Pulls (or, when rigid, pushes) so that the ropes are no longer than they may be after a
    /// step of `dt`. What else moves the ends (their weight, a slide's end, a load on top) shows
    /// in how the ropes grew since the last pull.
    fn pull(
        &mut self,
        bodies: &mut RigidBodySet,
        ends: [RigidBodyHandle; 2],
        gravity: Vec3,
        dt: f32,
    ) {
        let share = [1., self.ratio];
        let [Some(a), Some(b)] = ends.map(|end| bodies.get(end)) else {
            return;
        };
        let moves = |body: &RigidBody| body.is_dynamic() && body.is_enabled();
        if ![a, b].iter().any(|body| moves(body) && !body.is_sleeping()) {
            return;
        }
        let ropes = [self.rope(0, a), self.rope(1, b)];
        let (mut growth, mut give, mut weight) = (0., 0., 0.);
        for (side, body) in [a, b].into_iter().enumerate() {
            let rope = &ropes[side];
            growth += share[side] * rope.along.dot(body.velocity_at_point(rope.at));
            give += share[side] * share[side] * mobility(body, rope.at, rope.along);
            if moves(body) {
                weight += share[side] * rope.along.dot(gravity) * dt;
            }
        }
        if give <= 0. {
            return;
        }
        let over = ropes[0].length + self.ratio * ropes[1].length - self.length;
        let most = MOST_ELSE * gravity.length() * dt * (1. + self.ratio.abs());
        let else_moves = self.last.map_or(weight, |(before, pulled)| {
            (growth - before + pulled * give).clamp(-most, most)
        });
        let back = if over > 0. || self.rigid {
            GIVE_BACK
        } else {
            1.
        };
        let pull = (growth + else_moves + over * back / dt) / give;
        let pull = if self.rigid { pull } else { pull.max(0.) };
        self.last = Some((growth, pull));
        for (side, end) in ends.into_iter().enumerate() {
            let rope = &ropes[side];
            if let Some(body) = bodies.get_mut(end).filter(|b| b.is_dynamic()) {
                if body.is_sleeping() {
                    body.wake_up(false);
                }
                let impulse = rope.along * (-pull * share[side]);
                body.apply_impulse_at_point(impulse, rope.at, false);
            }
        }
    }
}

impl Physics {
    /// One step of every pulley that is on.
    pub(in crate::physics) fn pull_pulleys(&mut self, gravity: Vec3, dt: f32) {
        let bodies = &mut self.bodies;
        for constraint in self.joints.made.values_mut().filter(|c| c.on) {
            if let super::Hold::Pulley(pulley) = &mut constraint.hold {
                pulley.pull(bodies, constraint.bodies, gravity, dt);
            }
        }
    }
}
