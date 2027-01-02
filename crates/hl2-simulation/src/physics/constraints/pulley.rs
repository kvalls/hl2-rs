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
/// An end that something else holds (a slide's end, a lock, the floor) gives way less than its mass
/// says; at least this part of it.
const LEAST_GIVE: f32 = 0.01;
/// Ropes that run faster than this (m/s) keep both objects awake: Rapier would put one that moves
/// slower than 0.4 m/s to sleep on its own.
const RUNS: f32 = 0.01;

pub(in crate::physics) struct Pulley {
    /// Where each rope is tied, in its object's frame, and its wheel (meters).
    ties: [Vec3; 2],
    wheels: [Vec3; 2],
    /// 1 and `gearratio`: how much of each rope counts, and how much of the pull it gets.
    share: [f32; 2],
    /// The ropes' length (meters).
    length: f32,
    /// SF_PULLEY_RIGID: they push as well as they pull.
    rigid: bool,
    /// How much a pull of one slows each end down, as the last steps showed.
    gives: Option<[f32; 2]>,
    last: Option<Pull>,
}

/// The pull of a step.
struct Pull {
    /// kg m/s.
    impulse: f32,
    /// How fast each end made the ropes longer before it, and what its weight added in the step.
    growth: [f32; 2],
    weight: [f32; 2],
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
        let length = ends[0].1.distance(wheels[0]) + ends[1].1.distance(wheels[1]) * ratio;
        let tie = |(body, at): (RigidBodyHandle, Vec3)| {
            let body = bodies.get(body)?;
            Some(body.position().inverse_transform_point(at * SCALE))
        };
        Some(Self {
            ties: [tie(ends[0])?, tie(ends[1])?],
            wheels: wheels.map(|wheel| wheel * SCALE),
            share: [1., if ratio == 0. { 1. } else { ratio }],
            length: (length + number(e, "addlength")) * SCALE,
            rigid,
            gives: None,
            last: None,
        })
    }

    /// The pull of the last step (kg m/s).
    pub(super) fn pulled(&self) -> f32 {
        self.last.as_ref().map_or(0., |last| last.impulse)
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

    /// How each end really gave way to the last pull. Rapier's solver only holds the objects'
    /// other joints and contacts after the pull, so what they take shows a step later.
    fn learn(&mut self, growth: [f32; 2], free: [f32; 2]) -> [f32; 2] {
        let mut gives = self.gives.unwrap_or(free);
        for side in 0..2 {
            if let Some(last) = self.last.as_ref().filter(|last| last.impulse > 1e-6) {
                let moved = growth[side] - last.growth[side];
                let seen = (last.weight[side] - moved) / last.impulse;
                gives[side] += (seen - gives[side]) / 2.;
            }
            gives[side] = gives[side].clamp(free[side] * LEAST_GIVE, free[side]);
        }
        self.gives = Some(gives);
        gives
    }

    /// Pulls (or, when rigid, pushes) so that the ropes are no longer than they may be after a
    /// step of `dt`.
    fn pull(
        &mut self,
        bodies: &mut RigidBodySet,
        ends: [RigidBodyHandle; 2],
        gravity: Vec3,
        dt: f32,
    ) {
        let [Some(a), Some(b)] = ends.map(|end| bodies.get(end)) else {
            return;
        };
        let moves = |body: &RigidBody| body.is_dynamic() && body.is_enabled();
        if ![a, b].iter().any(|body| moves(body) && !body.is_sleeping()) {
            self.last = None;
            return;
        }
        let ropes = [self.rope(0, a), self.rope(1, b)];
        let side = |i: usize| {
            let (body, rope, share) = ([a, b][i], &ropes[i], self.share[i]);
            let growth = share * rope.along.dot(body.velocity_at_point(rope.at));
            let weight = share * rope.along.dot(gravity) * dt;
            let give = share * share * mobility(body, rope.at, rope.along);
            (growth, if moves(body) { weight } else { 0. }, give)
        };
        let (first, second) = (side(0), side(1));
        let (growth, weight) = ([first.0, second.0], [first.1, second.1]);
        let free = [first.2, second.2];
        let gives = self.learn(growth, free);
        // What lands on an end slows it down too and looks as if it were held. Were both, the rope
        // would pull a hundred times too hard: the heavier end always gives way.
        let heavier = free.into_iter().filter(|give| *give > 0.).reduce(f32::min);
        let give = (gives[0] + gives[1]).max(heavier.unwrap_or(0.));
        if give <= 0. {
            return;
        }
        let long = self.share[0] * ropes[0].length + self.share[1] * ropes[1].length;
        let over = long - self.length;
        let back = if over > 0. || self.rigid {
            GIVE_BACK
        } else {
            1.
        };
        let faster = growth[0] + growth[1] + weight[0] + weight[1] + over * back / dt;
        let least = if self.rigid { f32::NEG_INFINITY } else { 0. };
        let impulse = (faster / give).max(least);
        let runs = growth.iter().any(|speed| speed.abs() > RUNS);
        self.last = Some(Pull {
            impulse,
            growth,
            weight,
        });
        for (side, end) in ends.into_iter().enumerate() {
            if let Some(body) = bodies.get_mut(end).filter(|b| b.is_dynamic()) {
                if runs || body.is_sleeping() {
                    body.wake_up(runs);
                }
                // Spread over the step like the weight it holds, along the rope as it hangs in
                // the middle of the step: from its start a swing would gain a little each time.
                let (at, half) = (ropes[side].at, dt / 2.);
                let there = at + body.velocity_at_point(at) * half;
                let along = (there - self.wheels[side]).normalize_or_zero();
                let force = along * (-impulse * self.share[side] / dt);
                let arm = at - body.center_of_mass();
                let arm = arm + body.angvel().cross(arm) * half;
                body.add_force(force, false);
                body.add_torque(arm.cross(force), false);
            }
        }
    }
}

impl Physics {
    /// The ropes' forces are for one step only.
    pub(in crate::physics) fn rest_pulleys(&mut self) {
        for constraint in self.joints.made.values() {
            if !matches!(constraint.hold, super::Hold::Pulley(_)) {
                continue;
            }
            for body in constraint.bodies {
                if let Some(body) = self.bodies.get_mut(body) {
                    body.reset_forces(false);
                    body.reset_torques(false);
                }
            }
        }
    }

    /// One step of every pulley that is on; what a slide drives stays awake.
    pub(in crate::physics) fn pull_pulleys(&mut self, gravity: Vec3, dt: f32) {
        let bodies = &mut self.bodies;
        for constraint in self.joints.made.values_mut().filter(|c| c.on) {
            if let super::Hold::Pulley(pulley) = &mut constraint.hold {
                pulley.pull(bodies, constraint.bodies, gravity, dt);
            }
            for body in constraint.bodies.into_iter().filter(|_| constraint.driven) {
                if let Some(body) = bodies.get_mut(body).filter(|b| b.is_dynamic()) {
                    body.wake_up(true);
                }
            }
        }
    }
}
