//! The map's constraints (Source SDK server/physconstraint.cpp): two objects, or an object and the
//! world, hold together until the map breaks the constraint (Break), switches it off (TurnOff) or
//! its load is over `forcelimit` or `torquelimit`. Rapier's impulse joints stand in for IVP's
//! constraints. Not modeled: the solver groups of phys_constraintsystem (Rapier solves every joint
//! together), mass scales, following a teleport, the sounds of a moving hinge.

use super::{angles, pose, vector, Physics, SCALE};
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, Entity, World};
use rapier3d::prelude::{
    ActiveHooks, GenericJoint, GenericJointBuilder, ImpulseJointHandle, JointAxesMask, JointAxis,
    MassProperties, RigidBodyBuilder, RigidBodyHandle, RopeJointBuilder,
};
use std::collections::{BTreeMap, BTreeSet};

/// The classes this module builds.
const CLASSES: [&str; 6] = [
    "phys_hinge",
    "phys_ballsocket",
    "phys_ragdollconstraint",
    "phys_lengthconstraint",
    "phys_slideconstraint",
    "phys_constraint",
];

/// physconstraint.cpp spawnflags.
const DISABLE_COLLISION: u32 = 0x1;
/// SF_SLIDE_LIMIT_ENDS, SF_LENGTH_RIGID and SF_RAGDOLL_FREEMOVEMENT, by class.
const LIMIT_ENDS: u32 = 0x2;
const START_INACTIVE: u32 = 0x4;
const ASSUME_WORLD_GEOMETRY: u32 = 0x8;
/// Looks for its objects only when it is turned on.
const NO_CONNECT_UNTIL_ACTIVATED: u32 = 0x10;

/// Break limits are the weight (pounds) that may hang on the constraint, torque limits that weight
/// times inches (halflife2.fgd), under Source's gravity of 600 units/s^2.
const POUND_WEIGHT: f32 = 0.453_592_37 * 600. * SCALE;

/// What the map asks of a constraint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// Break, ConstraintBroken.
    Break,
    TurnOn,
    TurnOff,
}

/// A constraint of the map; the world's side is a fixed body and comes first.
struct Constraint {
    bodies: [RigidBodyHandle; 2],
    joint: ImpulseJointHandle,
    on: bool,
    /// The force (N) and the torque (N m) it breaks at; 0: never.
    limits: [f32; 2],
    /// Its objects pass through each other (PhysDisableEntityCollisions).
    apart: bool,
}

#[derive(Default)]
pub(super) struct Constraints {
    made: BTreeMap<usize, Constraint>,
    /// Those whose point_template has not spawned them yet.
    waiting: BTreeSet<usize>,
    /// Those that broke since the last `take_broken`, and where.
    broken: Vec<(usize, Vec3)>,
    /// The fixed body that stands for the world.
    world: Option<RigidBodyHandle>,
}

/// The objects a constraint names.
struct Attached {
    bodies: [RigidBodyHandle; 2],
    /// The first is the world.
    to_world: bool,
    /// attach1 is the object and attach2 the world (hl_constraint_info_t swapped).
    swapped: bool,
}

fn number(e: &Entity, key: &str) -> f32 {
    let value = e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
    value.filter(|v| v.is_finite()).unwrap_or(0.)
}

/// UTIL_SnapDirectionToAxis: a direction within 0.002 of a world axis is that axis.
pub(super) fn snapped(direction: Vec3) -> Vec3 {
    let axis = (0..3).find(|&i| direction[i].abs() > 1. - 0.002);
    axis.map_or(direction, |i| Vec3::AXES[i] * direction[i].signum())
}

/// The direction from the entity to the point that `key` names.
fn axis_to(e: &Entity, key: &str) -> Option<Vec3> {
    let axis = (e.get(key).and_then(parse_vec3)? - e.origin()).normalize_or_zero();
    (axis.length_squared() > 0.5).then(|| snapped(axis))
}

impl Physics {
    /// CPhysConstraint::Activate of every constraint of the map.
    pub(super) fn add_constraints(&mut self, world: &World) {
        for (id, e) in world.entities.iter().enumerate() {
            let waits = crate::npc_makers::flags(e) & NO_CONNECT_UNTIL_ACTIVATED != 0;
            if CLASSES.contains(&e.class()) && !waits {
                self.add_constraint(world, id);
            }
        }
    }

    /// CPhysConstraint::ActivateConstraint: holds the objects as they stand to each other now.
    fn add_constraint(&mut self, world: &World, id: usize) {
        let Some(e) = world.entities.get(id) else {
            return;
        };
        let made = self
            .attached(world, e)
            .ok_or("no physics attachment")
            .and_then(|attached| Ok((self.joint(e, &attached)?, attached)));
        let (joint, attached) = match made {
            Ok(made) => made,
            Err(error) => {
                self.constraint_errors
                    .push(format!("{} #{id}: {error}", e.class()));
                return;
            }
        };
        let flags = crate::npc_makers::flags(e);
        let [a, b] = attached.bodies;
        let mut limits = [
            number(e, "forcelimit") * POUND_WEIGHT,
            number(e, "torquelimit") * POUND_WEIGHT * SCALE,
        ];
        // A ball socket turns freely; a ragdoll constraint takes no limits.
        match e.class() {
            "phys_ballsocket" => limits[1] = 0.,
            "phys_ragdollconstraint" => limits = [0.; 2],
            _ => {}
        }
        let joint = self.impulses.insert(a, b, joint, true);
        let constraint = Constraint {
            bodies: [a, b],
            joint,
            on: flags & START_INACTIVE == 0,
            limits,
            apart: false,
        };
        self.joints.made.insert(id, constraint);
        self.joints.waiting.remove(&id);
        self.set_apart(id, flags & DISABLE_COLLISION != 0);
        self.refresh_joint(joint);
        self.constraints += 1;
    }

    /// CPhysConstraint::GetConstraintObjects: the world stands in for an object that is missing,
    /// always as the first.
    fn attached(&mut self, world: &World, e: &Entity) -> Option<Attached> {
        let body = |key: &str| {
            let name = e.get(key).map(str::trim).filter(|n| !n.is_empty())?;
            let named = |e: &Entity| {
                (e.get("targetname")).is_some_and(|n| n.trim().eq_ignore_ascii_case(name))
            };
            self.object_body(world.entities.iter().position(named)?)
        };
        let (first, second) = (body("attach1"), body("attach2"));
        let only = match (first, second) {
            (Some(a), Some(b)) => {
                return Some(Attached {
                    bodies: [a, b],
                    to_world: false,
                    swapped: false,
                })
            }
            (first, second) => first.or(second)?,
        };
        let bodies = &mut self.bodies;
        let world =
            *(self.joints.world).get_or_insert_with(|| bodies.insert(RigidBodyBuilder::fixed()));
        Some(Attached {
            bodies: [world, only],
            to_world: true,
            swapped: first.is_some(),
        })
    }

    /// The joint of a constraint, with both objects where they are now.
    fn joint(&mut self, e: &Entity, attached: &Attached) -> Result<GenericJoint, &'static str> {
        let class = e.class();
        let flags = crate::npc_makers::flags(e);
        let origin = e.origin();
        let [a, b] = attached.bodies;
        let frame_rotation = match class {
            "phys_hinge" => {
                let axis = axis_to(e, "hingeaxis").ok_or("bad hinge axis")?;
                // CPhysHinge::Spawn, SF_CONSTRAINT_ASSUME_WORLD_GEOMETRY on a hinge of the
                // world: the object's mass center is snapped onto the axis
                // (masscenteroverride_t::SnapToAxis) and IVP makes it a BecomeHinged object;
                // here the snapped body keeps an ordinary revolute joint to the world.
                if flags & ASSUME_WORLD_GEOMETRY != 0 && attached.to_world {
                    self.snap_mass_center_to_axis(b, origin, axis);
                }
                Quat::from_rotation_arc(Vec3::X, axis)
            }
            "phys_slideconstraint" => {
                let axis = axis_to(e, "slideaxis").ok_or("bad slide axis")?;
                Quat::from_rotation_arc(Vec3::X, axis)
            }
            _ => angles(e.get("angles").and_then(parse_vec3).unwrap_or(Vec3::ZERO)),
        };
        let frame = pose(origin, frame_rotation);
        let local = |handle: RigidBodyHandle| {
            (self.bodies.get(handle)).map_or(frame, |body| body.position().inv_mul(&frame))
        };
        let with = |axes: JointAxesMask| {
            let builder = GenericJointBuilder::new(axes);
            builder.local_frame1(local(a)).local_frame2(local(b))
        };
        // A motor to standing still with a limited force is the friction.
        let friction = |joint: GenericJointBuilder, axis: JointAxis, force: f32| {
            if force > 0. {
                let still = joint.motor_velocity(axis, 0., 1e3);
                still.motor_max_force(axis, force)
            } else {
                joint
            }
        };
        Ok(match class {
            "phys_hinge" => {
                // SetAxisFriction(hingefriction x 1000), x DEG2RAD into IVP (retail
                // vphysics InitHinge FUN_1000b110).
                let force = (number(e, "hingefriction") * 1000.).to_radians();
                let joint = with(JointAxesMask::LOCKED_REVOLUTE_AXES);
                friction(joint, JointAxis::AngX, force).build()
            }
            "phys_slideconstraint" => {
                let joint = with(JointAxesMask::LOCKED_PRISMATIC_AXES);
                let force = number(e, "slidefriction") * SCALE;
                let mut joint = friction(joint, JointAxis::LinX, force);
                if flags & LIMIT_ENDS != 0 {
                    let at = self.bodies.get(b).map_or(Vec3::ZERO, |b| b.translation());
                    joint = joint.limits(JointAxis::LinX, slide_limits(e, at / SCALE));
                }
                joint.build()
            }
            "phys_ballsocket" => with(JointAxesMask::LOCKED_SPHERICAL_AXES).build(),
            "phys_ragdollconstraint" => {
                let limit =
                    |min: &str, max: &str| [number(e, min), number(e, max)].map(f32::to_radians);
                let free = flags & LIMIT_ENDS != 0;
                let held = if free {
                    JointAxesMask::empty()
                } else {
                    JointAxesMask::LOCKED_SPHERICAL_AXES
                };
                with(held)
                    .limits(JointAxis::AngX, limit("xmin", "xmax"))
                    .limits(JointAxis::AngY, limit("ymin", "ymax"))
                    .limits(JointAxis::AngZ, limit("zmin", "zmax"))
                    .build()
            }
            "phys_lengthconstraint" => self.rope(e, attached).ok_or("no attachpoint")?,
            _ => with(JointAxesMask::LOCKED_FIXED_AXES).build(),
        })
    }

    /// CPhysLength::CreateConstraint: a rope from the constraint (attach1's end) to `attachpoint`
    /// (attach2's end), as long as they are apart now and `addlength`. With the object as attach1
    /// and the world as attach2 the ends change places, as @OrbitalMan found in PR #5: the ropes
    /// that flung their loads were tied to the wrong ends.
    fn rope(&self, e: &Entity, attached: &Attached) -> Option<GenericJoint> {
        let (origin, attach) = (e.origin(), e.get("attachpoint").and_then(parse_vec3)?);
        let length = (origin.distance(attach) + number(e, "addlength")).max(1e-3);
        let ends = if attached.swapped {
            [attach, origin]
        } else {
            [origin, attach]
        };
        let anchor = |side: usize| {
            let at = vector(ends[side]);
            let body = self.bodies.get(attached.bodies[side]);
            body.map_or(at, |body| body.position().inverse_transform_point(at))
        };
        let rope = RopeJointBuilder::new(length * SCALE)
            .local_anchor1(anchor(0))
            .local_anchor2(anchor(1));
        Some(rope.build().data)
    }

    /// PhysDisableEntityCollisions and PhysEnableEntityCollisions between a constraint's objects.
    fn set_apart(&mut self, id: usize, apart: bool) {
        let Some(constraint) = self.joints.made.get_mut(&id) else {
            return;
        };
        constraint.apart = apart;
        let (joint, bodies) = (constraint.joint, constraint.bodies);
        if let Some(joint) = self.impulses.get_mut(joint, false) {
            joint.data.set_contacts_enabled(!apart);
        }
        if Some(bodies[0]) != self.joints.world {
            return;
        }
        let object = bodies[1];
        let mut others = self.joints.made.values();
        if others.any(|c| c.apart && c.bodies == bodies) {
            self.world_sides.world_disabled_bodies.insert(object);
        } else {
            self.world_sides.world_disabled_bodies.remove(&object);
        }
        let colliders = self.bodies.get(object).map(|b| b.colliders().to_vec());
        for c in colliders.unwrap_or_default() {
            if let Some(collider) = self.colliders.get_mut(c) {
                let hooks = collider.active_hooks() | ActiveHooks::FILTER_CONTACT_PAIRS;
                collider.set_active_hooks(hooks);
            }
        }
    }

    /// A joint works while both its objects are in the simulation and its constraint is on.
    fn refresh_joint(&mut self, handle: ImpulseJointHandle) {
        let off = self
            .joints
            .made
            .values()
            .any(|c| c.joint == handle && !c.on);
        let there = |body| self.bodies.get(body).is_some_and(|b| b.is_enabled());
        let Some(joint) = self.impulses.get(handle) else {
            return;
        };
        let works = !off && there(joint.body1()) && there(joint.body2());
        if joint.data.is_enabled() != works {
            if let Some(joint) = self.impulses.get_mut(handle, false) {
                joint.data.set_enabled(works);
            }
        }
    }

    /// Takes an object out of the simulation (hidden, killed or not solid) or puts it back, with
    /// its joints. Rapier 0.36 works a joint again as soon as either of its bodies is back, and
    /// panics in the solver when neither may move (@OrbitalMan, PR #5).
    pub(super) fn set_body_enabled(&mut self, handle: RigidBodyHandle, enabled: bool) {
        let changes = |b: &rapier3d::prelude::RigidBody| b.is_enabled() != enabled;
        if !self.bodies.get(handle).is_some_and(changes) {
            return;
        }
        self.bodies[handle].set_enabled(enabled);
        let joints: Vec<_> = (self.impulses.attached_joints(handle))
            .map(|(_, _, joint, _)| joint)
            .collect();
        for joint in joints {
            self.refresh_joint(joint);
        }
    }

    /// Break, TurnOn and TurnOff of a constraint.
    pub fn constraint_input(&mut self, world: &World, id: usize, input: Input) {
        let flags = (world.entities.get(id)).map_or(0, crate::npc_makers::flags);
        let late = flags & NO_CONNECT_UNTIL_ACTIVATED != 0;
        match input {
            Input::Break => {
                let at = world.entities.get(id).map_or(Vec3::ZERO, Entity::origin);
                self.break_constraint(id, at);
            }
            Input::TurnOn => {
                if late && !self.joints.made.contains_key(&id) {
                    self.add_constraint(world, id);
                } else if late {
                    self.set_apart(id, flags & DISABLE_COLLISION != 0);
                }
                self.switch_constraint(id, true);
            }
            Input::TurnOff => {
                self.switch_constraint(id, false);
                self.set_apart(id, false);
            }
        }
    }

    fn switch_constraint(&mut self, id: usize, on: bool) {
        let Some(constraint) = self.joints.made.get_mut(&id) else {
            return;
        };
        constraint.on = on;
        let (joint, bodies) = (constraint.joint, constraint.bodies);
        self.refresh_joint(joint);
        self.wake(bodies);
    }

    fn wake(&mut self, bodies: [RigidBodyHandle; 2]) {
        for body in bodies {
            if let Some(body) = self.bodies.get_mut(body).filter(|b| b.is_dynamic()) {
                body.wake_up(true);
            }
        }
    }

    /// CPhysConstraint::OnBreak: it lets go for good. Its sound comes from half way between its
    /// objects, or from the only one.
    fn break_constraint(&mut self, id: usize, at: Vec3) {
        let objects = self.joints.made.get(&id).map(|c| c.bodies);
        let places: Vec<Vec3> = objects
            .into_iter()
            .flatten()
            .filter(|body| Some(*body) != self.joints.world)
            .filter_map(|body| Some(self.bodies.get(body)?.translation() / SCALE))
            .collect();
        let at = match places.as_slice() {
            [] => at,
            places => places.iter().sum::<Vec3>() / places.len() as f32,
        };
        self.remove_constraint(id);
        self.joints.broken.push((id, at));
    }

    /// The constraint is gone (CPhysConstraint's destructor): its objects are free.
    pub(crate) fn remove_constraint(&mut self, id: usize) {
        self.set_apart(id, false);
        if let Some(constraint) = self.joints.made.remove(&id) {
            self.impulses.remove(constraint.joint, true);
            self.wake(constraint.bodies);
        }
    }

    /// The constraints that hold something or wait for their template.
    pub(crate) fn constraint_ids(&self) -> Vec<usize> {
        let made = self.joints.made.keys();
        made.chain(&self.joints.waiting).copied().collect()
    }

    /// A template keeps the constraint: it is made when it spawns, from how its objects stand then.
    pub(crate) fn await_constraint(&mut self, id: usize) {
        self.remove_constraint(id);
        self.joints.waiting.insert(id);
    }

    /// The template of a waiting constraint spawned it.
    pub(crate) fn spawn_constraint(&mut self, world: &World, id: usize) {
        if self.joints.waiting.remove(&id) {
            self.add_constraint(world, id);
        }
    }

    /// The constraints that broke since the last call, and where.
    pub(crate) fn take_broken(&mut self) -> Vec<(usize, Vec3)> {
        std::mem::take(&mut self.joints.broken)
    }

    /// Breaks what the last step loaded over its limits.
    pub(super) fn break_overloaded(&mut self, dt: f32) {
        let mut over = Vec::new();
        for (id, constraint) in &self.joints.made {
            if !constraint.on || constraint.limits == [0.; 2] {
                continue;
            }
            let Some(joint) = self.impulses.get(constraint.joint) else {
                continue;
            };
            let load = joint_load(joint, dt);
            if (constraint.limits.iter().zip(load))
                .any(|(limit, load)| *limit > 0. && load > *limit)
            {
                over.push(*id);
            }
        }
        for id in over {
            self.break_constraint(id, Vec3::ZERO);
        }
    }

    /// masscenteroverride_t::SnapToAxis: move a body's mass center to the closest point
    /// on the line through `point` along `axis` (world space), keeping mass and inertia.
    fn snap_mass_center_to_axis(&mut self, handle: RigidBodyHandle, point: Vec3, axis: Vec3) {
        // CanPickupObject refuses what IsHinged.
        self.no_pickup.extend(self.entity_of_body(handle));
        let Some(body) = self.bodies.get_mut(handle) else {
            return;
        };
        let props = body.mass_properties().local_mprops;
        let com = body.position() * props.local_com;
        let com = Vec3::new(com.x, com.y, com.z) / SCALE;
        let snapped = point + axis * (com - point).dot(axis);
        let local = body.position().inverse_transform_point(vector(snapped));
        let mass = props.mass();
        let snapped_props = MassProperties::with_principal_inertia_frame(
            local,
            mass,
            props.principal_inertia(),
            props.principal_inertia_local_frame,
        );
        // Map props carry their mass as additional properties over zero-density
        // colliders, so replacing them moves the center.
        body.set_additional_mass_properties(snapped_props, true);
        body.recompute_mass_properties_from_colliders(&self.colliders);
    }
}

/// The force (N) and the torque (N m) a joint worked with in a step.
fn joint_load(joint: &rapier3d::prelude::ImpulseJoint, dt: f32) -> [f32; 2] {
    let i = &joint.impulses;
    let force = Vec3::new(i[0], i[1], i[2]).length();
    let torque = Vec3::new(i[3], i[4], i[5]).length();
    [force / dt, torque / dt]
}

/// SF_SLIDE_LIMIT_ENDS: the object's origin stays between the constraint and `slideaxis`, or where
/// it stands if that is outside; from its place now, in meters.
fn slide_limits(e: &Entity, at: Vec3) -> [f32; 2] {
    let axis = axis_to(e, "slideaxis").unwrap_or(Vec3::X);
    let end = (e.get("slideaxis").and_then(parse_vec3)).unwrap_or(e.origin());
    let (from, to, now) = (axis.dot(e.origin()), axis.dot(end), axis.dot(at));
    let (min, max) = (from.min(to).min(now), from.max(to).max(now));
    [(min - now) * SCALE, (max - now) * SCALE]
}

#[cfg(test)]
mod tests;
