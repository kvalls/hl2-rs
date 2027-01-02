//! Constraints that break under their load (`forcelimit`, `torquelimit`).

use super::super::{Physics, SCALE, VPHYSICS_CONTACT_MARGIN};
use super::{Constraint, Hold};
use crate::physics::drives::{inertia_along, spin_by};
use glam::Vec3;
use rapier3d::prelude::{
    ColliderHandle, ImpulseJoint, IntegrationParameters, RigidBody, RigidBodyHandle,
};

/// What a constraint gives an object in one step: a push (kg m/s) and a turn around its mass
/// center (kg m^2/s).
struct Given {
    push: Vec3,
    turn: Vec3,
    mass: f32,
}

impl Given {
    /// Retail's rule: a constraint breaks when the speed
    /// it gives one of its objects in a step times the root of the object's mass reaches the force
    /// limit (pounds as kg, inches as meters), or the turn reaches the torque limit (pounds as kg,
    /// degrees as radians).
    fn breaks(&self, limits: [f32; 2]) -> bool {
        let force = self.push.length() / self.mass.max(1e-6).sqrt();
        let over = |limit: f32, load: f32| limit > 0. && load >= limit;
        over(limits[0], force) || over(limits[1], self.turn.length())
    }
}

/// One locked axis of a joint: a unit of its impulse pushes the first object along `push` and turns
/// the two by `turns` (the second the other way).
#[derive(Clone, Copy, Default)]
struct Row {
    push: Vec3,
    turns: [Vec3; 2],
    impulse: f32,
}

/// What a joint did to its two objects in the last step: the push, and the turn of each around its
/// mass center. Rapier keeps one impulse per axis, for axes it has made independent of each other
/// (JointConstraintHelper::finalize_constraints: the locked angles first, then the locked
/// directions, each less what the ones before it do), of the last of its substeps, which stands
/// for all of them.
fn effect(joint: &ImpulseJoint, bodies: [&RigidBody; 2]) -> (Vec3, [Vec3; 2]) {
    let data = &joint.data;
    let frame = bodies[0].position() * data.local_frame1;
    let at = (bodies[1].position() * data.local_frame2).translation;
    let arms = bodies.map(|body| at - body.center_of_mass());
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| frame.rotation * axis);
    let locked = data.locked_axes.bits();
    let mut rows = [Row::default(); 6];
    let mut count = 0;
    for i in [3, 4, 5, 0, 1, 2] {
        if locked >> i & 1 == 0 {
            continue;
        }
        let axis = axes[i % 3];
        let mut row = if i >= 3 {
            // The angles are a quaternion's: half of the turn.
            Row {
                turns: [axis * 0.5; 2],
                ..Row::default()
            }
        } else {
            Row {
                push: axis,
                turns: arms.map(|arm| arm.cross(axis)),
                ..Row::default()
            }
        };
        row.impulse = joint.impulses[i];
        for before in &rows[..count] {
            let own = together(before, before, bodies);
            let shared = if own > 0. {
                together(&row, before, bodies) / own
            } else {
                0.
            };
            row.push -= before.push * shared;
            for side in 0..2 {
                row.turns[side] -= before.turns[side] * shared;
            }
        }
        rows[count] = row;
        count += 1;
    }
    let steps = IntegrationParameters::default().num_solver_iterations as f32;
    let mut push = Vec3::ZERO;
    let mut turns = [Vec3::ZERO; 2];
    for row in &rows[..count] {
        push += row.push * row.impulse * steps;
        for (turn, own) in turns.iter_mut().zip(row.turns) {
            *turn += own * row.impulse * steps;
        }
    }
    for (i, axis) in axes.into_iter().enumerate() {
        push += axis * ((data.motors[i].impulse + data.limits[i].impulse) * steps);
        for turn in &mut turns {
            *turn +=
                axis * ((data.motors[i + 3].impulse + data.limits[i + 3].impulse * 0.5) * steps);
        }
    }
    (push, turns)
}

/// How much an impulse on one axis moves the objects along another.
fn together(a: &Row, b: &Row, bodies: [&RigidBody; 2]) -> f32 {
    let mut sum = 0.;
    for (side, body) in bodies.into_iter().enumerate() {
        if moves(&body) {
            sum += a.push.dot(b.push) / body.mass().max(1e-6);
            sum += a.turns[side].dot(spin_by(body, b.turns[side]));
        }
    }
    sum
}

fn moves(body: &&RigidBody) -> bool {
    body.is_dynamic() && body.is_enabled()
}

impl Physics {
    /// Breaks what the last step loaded over its limits. An object that also leans on something
    /// fixed shares its load with that (d2_coast_04's posts stand in the ground, d2_coast_11's
    /// garage door is built into it), but Rapier's joint takes all of it and fights the contact:
    /// only a blow breaks such a constraint.
    pub(in crate::physics) fn break_overloaded(&mut self) {
        for id in self.over_limits(Self::given) {
            let Some(constraint) = self.joints.made.get(&id).filter(|c| !c.leans) else {
                continue;
            };
            let bodies = constraint.bodies;
            if bodies.iter().any(|body| self.leans_on_fixed(*body)) {
                if let Some(constraint) = self.joints.made.get_mut(&id) {
                    constraint.leans = true;
                }
            } else {
                self.break_constraint(id, Vec3::ZERO);
            }
        }
    }

    /// A blow between two steps shows in how fast the objects part where the joint holds them
    /// together: a joint that would have to give them too much to stop that breaks.
    pub(in crate::physics) fn break_kicked(&mut self) {
        for id in self.over_limits(Self::needed) {
            self.break_constraint(id, Vec3::ZERO);
        }
    }

    /// The constraints whose load is over their limits.
    fn over_limits(&self, load: impl Fn(&Self, &Constraint) -> Vec<Given>) -> Vec<usize> {
        let awake = |body: RigidBodyHandle| {
            let body = self.bodies.get(body).filter(moves);
            body.is_some_and(|b| !b.is_sleeping())
        };
        let over = |c: &Constraint| {
            // What sleeps bears nothing; its joint still has the impulses of its last step.
            let bears = c.on && c.limits != [0.; 2] && c.bodies.into_iter().any(awake);
            bears && load(self, c).iter().any(|given| given.breaks(c.limits))
        };
        let made = self.joints.made.iter();
        made.filter(|(_, c)| over(c)).map(|(id, _)| *id).collect()
    }

    /// Whether a body is within the contact margin of something fixed, or a little above it: that
    /// far a contact holds it.
    fn leans_on_fixed(&self, body: RigidBodyHandle) -> bool {
        let fixed = |c: ColliderHandle| {
            let parent = self.colliders.get(c).and_then(|c| c.parent());
            parent.is_none_or(|b| self.bodies.get(b).is_none_or(|b| b.is_fixed()))
        };
        let near = 1.1 * VPHYSICS_CONTACT_MARGIN * SCALE;
        let Some(body) = self.bodies.get(body).filter(moves) else {
            return false;
        };
        body.colliders().iter().any(|c| {
            self.narrow.contact_pairs_with(*c).any(|pair| {
                let points = pair.manifolds().iter().flat_map(|m| m.points.iter());
                (fixed(pair.collider1) || fixed(pair.collider2))
                    && points.map(|p| p.dist).fold(f32::MAX, f32::min) <= near
            })
        })
    }

    fn working_joint(&self, constraint: &Constraint) -> Option<&ImpulseJoint> {
        let Hold::Joint(joint) = constraint.hold else {
            return None;
        };
        self.impulses.get(joint).filter(|j| j.data.is_enabled())
    }

    /// What a constraint gave its movable objects in the last step.
    fn given(&self, constraint: &Constraint) -> Vec<Given> {
        let [Some(a), Some(b)] = constraint.bodies.map(|body| self.bodies.get(body)) else {
            return Vec::new();
        };
        let (push, turns) = if let Hold::Pulley(pulley) = &constraint.hold {
            (Vec3::X * pulley.pulled(), [Vec3::ZERO; 2])
        } else if let Some(joint) = self.working_joint(constraint) {
            effect(joint, [a, b])
        } else {
            return Vec::new();
        };
        let objects = [(a, turns[0]), (b, turns[1])].into_iter();
        let given = |(body, turn): (&RigidBody, Vec3)| Given {
            push,
            turn,
            mass: body.mass(),
        };
        objects.filter(|(body, _)| moves(body)).map(given).collect()
    }

    /// What a joint has to give its objects to stop them parting.
    fn needed(&self, constraint: &Constraint) -> Vec<Given> {
        let bodies = constraint.bodies.map(|body| self.bodies.get(body));
        let ([Some(a), Some(b)], Some(joint)) = (bodies, self.working_joint(constraint)) else {
            return Vec::new();
        };
        let frame = a.position() * joint.data.local_frame1;
        let locked = joint.data.locked_axes.bits();
        // Only along the axes that the joint locks.
        let held = |speed: Vec3, first: u8| {
            let along = frame.rotation.inverse() * speed;
            let kept = |i: usize| f32::from(locked >> (first as usize + i) & 1);
            frame.rotation * (along * Vec3::new(kept(0), kept(1), kept(2)))
        };
        let at = frame.translation;
        let part = held(b.velocity_at_point(at) - a.velocity_at_point(at), 0);
        let spin = held(b.angvel() - a.angvel(), 3);
        let axis = spin.normalize_or_zero();
        let both = || [a, b].into_iter().filter(moves);
        let give: f32 = both().map(|body| 1. / body.mass().max(1e-6)).sum();
        let turns: f32 = (both().map(|body| 1. / inertia_along(body, axis).max(1e-6))).sum();
        let given = |body: &RigidBody| Given {
            push: part / give.max(1e-6),
            turn: spin / turns.max(1e-6),
            mass: body.mass(),
        };
        both().map(given).collect()
    }
}
