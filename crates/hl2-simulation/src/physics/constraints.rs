//! The map's constraints (Source SDK server/physconstraint.cpp): two objects, or an object and the
//! world, hold together until the map breaks the constraint (Break), switches it off (TurnOff) or
//! it takes more than `forcelimit` or `torquelimit`. Rapier's impulse joints stand in for IVP's
//! constraints. Not modeled: the solver groups of phys_constraintsystem (Rapier solves every joint
//! together), mass scales, the sounds of a moving hinge or slide.

use super::{angles, pose, vector, Physics, SCALE};
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, Entity, World};
use rapier3d::prelude::{
    ActiveHooks, GenericJoint, GenericJointBuilder, ImpulseJointHandle, JointAxesMask, JointAxis,
    MassProperties, Pose, RigidBody, RigidBodyBuilder, RigidBodyHandle, RopeJointBuilder,
};
use std::collections::{BTreeMap, BTreeSet};

mod movers;
mod overload;
mod pulley;
use pulley::Pulley;

/// The classes this module builds.
const CLASSES: [&str; 7] = [
    "phys_hinge",
    "phys_ballsocket",
    "phys_ragdollconstraint",
    "phys_lengthconstraint",
    "phys_slideconstraint",
    "phys_pulleyconstraint",
    "phys_constraint",
];

/// physconstraint.cpp spawnflags.
const DISABLE_COLLISION: u32 = 0x1;
/// SF_SLIDE_LIMIT_ENDS, SF_PULLEY_RIGID, SF_LENGTH_RIGID and SF_RAGDOLL_FREEMOVEMENT, by class.
const BY_CLASS: u32 = 0x2;
const START_INACTIVE: u32 = 0x4;
const ASSUME_WORLD_GEOMETRY: u32 = 0x8;
/// Looks for its objects only when it is turned on.
const NO_CONNECT_UNTIL_ACTIVATED: u32 = 0x10;

/// lbs2kg.
const POUND: f32 = 0.453_592_37;
/// How strongly a motor of a joint goes for its speed; its largest force is what counts.
const MOTOR: f32 = 1e3;

/// What the map asks of a constraint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// Break, ConstraintBroken.
    Break,
    TurnOn,
    TurnOff,
    /// SetVelocity of a phys_slideconstraint (units/s along its axis).
    Speed(f32),
}

/// What holds the two objects of a constraint.
pub(super) enum Hold {
    Joint(ImpulseJointHandle),
    /// A joint for what sleeps (`join_late`).
    Later(Box<GenericJoint>),
    Pulley(Pulley),
}

/// A constraint of the map; the world's side is a fixed body and comes first.
pub(super) struct Constraint {
    bodies: [RigidBodyHandle; 2],
    entities: [Option<usize>; 2],
    hold: Hold,
    on: bool,
    /// What it breaks at (see `overload`); 0: never.
    limits: [f32; 2],
    /// Its objects pass through each other (PhysDisableEntityCollisions).
    apart: bool,
    /// SetVelocity gave its slide a speed.
    driven: bool,
    /// Its object leans on something fixed (see `break_overloaded`).
    leans: bool,
}

#[derive(Default)]
pub(super) struct Constraints {
    made: BTreeMap<usize, Constraint>,
    /// Constraints, drives and sensors whose point_template has not spawned them yet.
    pub(super) waiting: BTreeSet<usize>,
    /// Those that broke since the last `take_broken`, and where.
    broken: Vec<(usize, Vec3)>,
    /// The fixed body that stands for the world.
    world: Option<RigidBodyHandle>,
    /// No step has seen it yet.
    world_is_new: bool,
    movers: BTreeMap<usize, RigidBodyHandle>,
    /// The root solids of the map's ragdolls, which a constraint holds.
    ragdolls: BTreeMap<usize, RigidBodyHandle>,
}

/// One of the objects a constraint names.
#[derive(Clone, Copy)]
struct End {
    body: RigidBodyHandle,
    /// None: the world.
    entity: Option<usize>,
    /// The world, or a prop that never moves.
    still: bool,
    /// Where an info_constraint_anchor or the object itself is (world units).
    point: Vec3,
}

/// The objects a constraint names, the world first.
struct Attached {
    ends: [End; 2],
    /// attach1 is the object and attach2 the world (hl_constraint_info_t swapped).
    swapped: bool,
}

pub(super) fn number(e: &Entity, key: &str) -> f32 {
    let value = e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
    value.filter(|v| v.is_finite()).unwrap_or(0.)
}

/// The entities of a name, in the order of the map.
pub(super) fn named<'a>(world: &'a World, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let entities = world.entities.iter().enumerate();
    let is = move |e: &Entity| {
        e.get("targetname")
            .is_some_and(|n| n.trim().eq_ignore_ascii_case(name))
    };
    entities.filter(move |(_, e)| is(e)).map(|(id, _)| id)
}

/// UTIL_SnapDirectionToAxis: a direction within 0.002 of a world axis is that axis.
fn snapped(direction: Vec3) -> Vec3 {
    let axis = (0..3).find(|&i| direction[i].abs() > 1. - 0.002);
    axis.map_or(direction, |i| Vec3::AXES[i] * direction[i].signum())
}

/// The direction from the entity to the point that `key` names.
pub(super) fn axis_to(e: &Entity, key: &str) -> Option<Vec3> {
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
    pub(super) fn add_constraint(&mut self, world: &World, id: usize) {
        let Some(e) = world.entities.get(id) else {
            return;
        };
        if !CLASSES.contains(&e.class()) {
            return;
        }
        let made = self
            .attached(world, e)
            .ok_or("no physics attachment")
            .and_then(|attached| Ok((self.hold(e, &attached)?, attached)));
        let (hold, attached) = match made {
            Ok(made) => made,
            Err(error) => {
                self.constraint_errors
                    .push(format!("{} #{id}: {error}", e.class()));
                return;
            }
        };
        let flags = crate::npc_makers::flags(e);
        let mut limits = [
            number(e, "forcelimit") * POUND * SCALE,
            (number(e, "torquelimit") * POUND).to_radians(),
        ];
        // A ball socket turns freely; a ragdoll constraint takes no limits.
        match e.class() {
            "phys_ballsocket" => limits[1] = 0.,
            "phys_ragdollconstraint" => limits = [0.; 2],
            _ => {}
        }
        let constraint = Constraint {
            bodies: attached.ends.map(|end| end.body),
            entities: attached.ends.map(|end| end.entity),
            hold,
            on: flags & START_INACTIVE == 0,
            limits,
            apart: false,
            driven: false,
            leans: false,
        };
        self.insert_constraint(id, constraint, flags & DISABLE_COLLISION != 0);
    }

    fn insert_constraint(&mut self, id: usize, constraint: Constraint, apart: bool) {
        let object = constraint.bodies[1];
        let bodies = constraint.bodies;
        self.joints.made.insert(id, constraint);
        self.note_held(bodies);
        self.find_hung(object);
        self.set_apart(id, apart);
        self.refresh_constraint(id);
        self.constraints += 1;
    }

    /// A hinge between an object and the world that is not a constraint of the map (phys_motor);
    /// it goes with the entity that made it.
    pub(super) fn hinge_to_world(
        &mut self,
        id: usize,
        object: usize,
        at: Vec3,
        axis: Vec3,
        apart: bool,
    ) {
        let Some(body) = self.object_body(object) else {
            return;
        };
        let world = self.world_body();
        self.world_sides.turned_in_place.insert(body);
        let frame = pose(at, Quat::from_rotation_arc(Vec3::X, axis));
        let joint = self
            .joint_at(JointAxesMask::LOCKED_REVOLUTE_AXES, [world, body], frame)
            .build();
        let constraint = Constraint {
            bodies: [world, body],
            entities: [None, Some(object)],
            hold: Hold::Joint(self.impulses.insert(world, body, joint, false)),
            on: true,
            limits: [0.; 2],
            apart: false,
            driven: false,
            leans: false,
        };
        self.insert_constraint(id, constraint, apart);
    }

    /// The fixed body that stands for the world.
    fn world_body(&mut self) -> RigidBodyHandle {
        if let Some(world) = self.joints.world {
            return world;
        }
        let world = self.bodies.insert(RigidBodyBuilder::fixed());
        (self.joints.world, self.joints.world_is_new) = (Some(world), true);
        world
    }

    /// Joins what sleeps to the world's body, once a step has seen that: Rapier wakes whatever is
    /// joined to a fixed body that it sees for the first time.
    pub(super) fn join_late(&mut self) {
        if !std::mem::take(&mut self.joints.world_is_new) {
            return;
        }
        let late = self.joints.made.iter();
        let late: Vec<usize> = late
            .filter(|(_, c)| matches!(c.hold, Hold::Later(_)))
            .map(|(id, _)| *id)
            .collect();
        for id in late {
            let Some(constraint) = self.joints.made.get_mut(&id) else {
                continue;
            };
            let [a, b] = constraint.bodies;
            if let Hold::Later(joint) = &constraint.hold {
                let mut joint = **joint;
                joint.set_contacts_enabled(!constraint.apart);
                constraint.hold = Hold::Joint(self.impulses.insert(a, b, joint, false));
            }
            self.refresh_constraint(id);
        }
    }

    /// FindPhysicsAnchor: the first object of the name `key` gives, or the parent of the
    /// info_constraint_anchor of that name.
    fn end(&mut self, world: &World, e: &Entity, key: &str) -> Option<End> {
        let name = e.get(key).map(str::trim).filter(|n| !n.is_empty())?;
        let is_anchor = |id: &usize| world.entities[*id].class() == "info_constraint_anchor";
        let anchor = named(world, name)
            .find(is_anchor)
            .map(|id| &world.entities[id]);
        let name = anchor.and_then(|a| a.get("parentname")).unwrap_or(name);
        let ids: Vec<usize> = named(world, name.trim()).collect();
        let (entity, body) =
            (ids.into_iter()).find_map(|id| Some((id, self.attachable(world, id)?)))?;
        let now = *self.bodies.get(body)?.position();
        let offset = anchor.map_or(Vec3::ZERO, |a| {
            let parent = &world.entities[entity];
            let turned = parent.get("angles").and_then(parse_vec3);
            let built = pose(parent.origin(), angles(turned.unwrap_or(Vec3::ZERO)));
            built.inverse_transform_point(vector(a.origin()))
        });
        Some(End {
            body,
            entity: Some(entity),
            still: world.entities[entity].class().starts_with("prop_dynamic"),
            point: now.transform_point(offset) / SCALE,
        })
    }

    /// CPhysConstraint::GetConstraintObjects: the world stands in for an object that is missing,
    /// always as the first.
    fn attached(&mut self, world: &World, e: &Entity) -> Option<Attached> {
        let (first, second) = (self.end(world, e, "attach1"), self.end(world, e, "attach2"));
        let (ends, swapped) = match (first, second) {
            (Some(first), Some(second)) => ([first, second], false),
            (first, second) => {
                let world = End {
                    body: self.world_body(),
                    entity: None,
                    still: true,
                    point: Vec3::ZERO,
                };
                ([world, first.or(second)?], first.is_some())
            }
        };
        Some(Attached { ends, swapped })
    }

    /// A joint around `frame`, with both objects where they are now.
    fn joint_at(
        &self,
        locked: JointAxesMask,
        bodies: [RigidBodyHandle; 2],
        frame: Pose,
    ) -> GenericJointBuilder {
        let local = |handle: RigidBodyHandle| {
            (self.bodies.get(handle)).map_or(frame, |body| body.position().inv_mul(&frame))
        };
        GenericJointBuilder::new(locked)
            .local_frame1(local(bodies[0]))
            .local_frame2(local(bodies[1]))
    }

    /// CreateConstraint of each class.
    fn hold(&mut self, e: &Entity, attached: &Attached) -> Result<Hold, &'static str> {
        let flags = crate::npc_makers::flags(e);
        if e.class() == "phys_pulleyconstraint" {
            let points = attached.ends.map(|end| (end.body, end.point));
            let pulley = Pulley::new(e, points, flags & BY_CLASS != 0, &self.bodies);
            return pulley.map(Hold::Pulley).ok_or("no position2");
        }
        let [a, b] = attached.ends.map(|end| end.body);
        let joint = self.joint(e, attached, flags)?;
        // What starts asleep stays asleep: d2_coast_04's signs are heavier than their posts bear.
        let sleeps = self.bodies.get(b).is_some_and(RigidBody::is_sleeping);
        if self.joints.world_is_new && attached.ends[0].entity.is_none() && sleeps {
            return Ok(Hold::Later(Box::new(joint)));
        }
        Ok(Hold::Joint(self.impulses.insert(a, b, joint, false)))
    }

    fn joint(
        &mut self,
        e: &Entity,
        attached: &Attached,
        flags: u32,
    ) -> Result<GenericJoint, &'static str> {
        let class = e.class();
        let bodies = attached.ends.map(|end| end.body);
        let (origin, object) = (e.origin(), bodies[1]);
        let turned = match class {
            "phys_hinge" => {
                let axis = axis_to(e, "hingeaxis").ok_or("bad hinge axis")?;
                // CPhysHinge::Spawn, SF_CONSTRAINT_ASSUME_WORLD_GEOMETRY on a hinge of the
                // world: the object's mass center is snapped onto the axis
                // (masscenteroverride_t::SnapToAxis) and IVP makes it a BecomeHinged object;
                // here the snapped body keeps an ordinary revolute joint to the world. The SDK
                // leaves the center alone when both objects are named; d1_canals_06's teeter
                // bridge, which hangs on a prop_dynamic, then falls over (retail not compared).
                let still = attached.ends.map(|end| end.still);
                if flags & ASSUME_WORLD_GEOMETRY != 0 && still.contains(&true) {
                    let turns = attached.ends[usize::from(still[0])].body;
                    self.snap_mass_center_to_axis(turns, origin, axis);
                }
                Quat::from_rotation_arc(Vec3::X, axis)
            }
            "phys_slideconstraint" => {
                let axis = axis_to(e, "slideaxis").ok_or("bad slide axis")?;
                Quat::from_rotation_arc(Vec3::X, axis)
            }
            _ => angles(e.get("angles").and_then(parse_vec3).unwrap_or(Vec3::ZERO)),
        };
        let frame = pose(origin, turned);
        let with = |locked: JointAxesMask| self.joint_at(locked, bodies, frame);
        // A motor to standing still with a limited force is the friction.
        let friction = |joint: GenericJointBuilder, axis: JointAxis, force: f32| {
            if force > 0. {
                let still = joint.motor_velocity(axis, 0., MOTOR);
                still.motor_max_force(axis, force)
            } else {
                joint
            }
        };
        Ok(match class {
            "phys_hinge" => {
                // SetAxisFriction(hingefriction x 1000), turned to radians for IVP.
                let force = (number(e, "hingefriction") * 1000.).to_radians();
                let joint = with(JointAxesMask::LOCKED_REVOLUTE_AXES);
                friction(joint, JointAxis::AngX, force).build()
            }
            "phys_slideconstraint" => {
                // A force in kg in/s^2.
                let force = number(e, "slidefriction") * SCALE;
                let joint = with(JointAxesMask::LOCKED_PRISMATIC_AXES);
                let mut joint = friction(joint, JointAxis::LinX, force);
                if flags & BY_CLASS != 0 {
                    let at = (self.bodies.get(object)).map_or(Vec3::ZERO, |b| b.translation());
                    joint = joint.limits(JointAxis::LinX, slide_limits(e, at / SCALE));
                }
                joint.build()
            }
            "phys_ballsocket" => with(JointAxesMask::LOCKED_SPHERICAL_AXES).build(),
            "phys_ragdollconstraint" => {
                let limit =
                    |min: &str, max: &str| [number(e, min), number(e, max)].map(f32::to_radians);
                // SF_RAGDOLL_FREEMOVEMENT: only the turning is limited.
                let free = flags & BY_CLASS != 0;
                let locked = [JointAxesMask::LOCKED_SPHERICAL_AXES, JointAxesMask::empty()];
                with(locked[usize::from(free)])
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
            let body = self.bodies.get(attached.ends[side].body);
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
        if constraint.apart == apart {
            return;
        }
        constraint.apart = apart;
        let (bodies, entities) = (constraint.bodies, constraint.entities);
        if let Hold::Joint(joint) = constraint.hold {
            if let Some(joint) = self.impulses.get_mut(joint, false) {
                joint.data.set_contacts_enabled(!apart);
            }
        }
        let mut others = self.joints.made.values();
        let apart = others.any(|c| c.apart && c.bodies == bodies);
        match entities {
            [None, _] if apart => {
                self.world_sides.world_disabled_bodies.insert(bodies[1]);
            }
            [None, _] => {
                self.world_sides.world_disabled_bodies.remove(&bodies[1]);
            }
            [Some(a), Some(b)] if apart => {
                self.world_sides.disabled_pairs.insert((a.min(b), a.max(b)));
            }
            [Some(a), Some(b)] => {
                self.world_sides
                    .disabled_pairs
                    .remove(&(a.min(b), a.max(b)));
            }
            _ => {}
        }
        let colliders = |body: RigidBodyHandle| self.bodies.get(body).map(|b| b.colliders());
        let colliders: Vec<_> = (bodies.into_iter())
            .filter_map(colliders)
            .flatten()
            .copied()
            .collect();
        for c in colliders {
            if let Some(collider) = self.colliders.get_mut(c) {
                let hooks = collider.active_hooks() | ActiveHooks::FILTER_CONTACT_PAIRS;
                collider.set_active_hooks(hooks);
            }
        }
    }

    fn refresh_constraint(&mut self, id: usize) {
        if let Some(Hold::Joint(joint)) = self.joints.made.get(&id).map(|c| &c.hold) {
            self.refresh_joint(*joint);
        }
    }

    /// A joint works while both its objects are in the simulation and its constraint is on.
    fn refresh_joint(&mut self, handle: ImpulseJointHandle) {
        let is = |hold: &Hold| matches!(hold, Hold::Joint(joint) if *joint == handle);
        let off = (self.joints.made.values()).any(|c| !c.on && is(&c.hold));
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
        let changes = |b: &RigidBody| b.is_enabled() != enabled;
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

    /// Break, TurnOn, TurnOff and SetVelocity of a constraint.
    pub fn constraint_input(&mut self, world: &World, id: usize, input: Input) {
        let Some(e) = world.entities.get(id) else {
            return;
        };
        let flags = crate::npc_makers::flags(e);
        let late = flags & NO_CONNECT_UNTIL_ACTIVATED != 0;
        match input {
            Input::Break => self.break_constraint(id, e.origin()),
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
            Input::Speed(speed) => self.drive_slide(id, speed, number(e, "systemloadscale")),
        }
    }

    fn switch_constraint(&mut self, id: usize, on: bool) {
        let Some(constraint) = self.joints.made.get_mut(&id) else {
            return;
        };
        constraint.on = on;
        let bodies = constraint.bodies;
        self.refresh_constraint(id);
        self.wake(bodies);
    }

    /// CPhysSlideConstraint::InputSetVelocity: a motor along the slide, strong enough to give its
    /// load that speed in one tick, `systemloadscale` times.
    fn drive_slide(&mut self, id: usize, speed: f32, load_scale: f32) {
        let Some(constraint) = self.joints.made.get_mut(&id) else {
            return;
        };
        let (&Hold::Joint(joint), bodies) = (&constraint.hold, constraint.bodies) else {
            return;
        };
        constraint.driven = speed != 0.;
        let mass = |body: RigidBodyHandle| {
            let body = self.bodies.get(body).filter(|b| b.is_dynamic());
            body.map(|b| b.mass())
        };
        let load = match bodies.map(mass) {
            [Some(a), Some(b)] => (a + b) / 2.,
            [a, b] => 1. + a.or(b).unwrap_or(0.),
        };
        let scale = if load_scale == 0. { 1. } else { load_scale };
        let force = (speed * scale * load / TICK).abs() * SCALE;
        if let Some(joint) = self.impulses.get_mut(joint, true) {
            let axis = JointAxis::LinX;
            joint.data.set_motor_velocity(axis, speed * SCALE, MOTOR);
            joint.data.set_motor_max_force(axis, force);
        }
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
        let made = self.joints.made.get(&id);
        let objects = made.map_or(Vec::new(), |c| {
            let objects = c.bodies.into_iter().zip(c.entities);
            let place = |(body, entity): (RigidBodyHandle, Option<usize>)| {
                entity
                    .and(self.bodies.get(body))
                    .map(RigidBody::translation)
            };
            objects.filter_map(place).collect()
        });
        let middle = objects.iter().sum::<Vec3>() / objects.len().max(1) as f32 / SCALE;
        let at = if objects.is_empty() { at } else { middle };
        self.remove_constraint(id);
        self.joints.broken.push((id, at));
    }

    /// The constraint is gone (CPhysConstraint's destructor): its objects are free.
    pub(super) fn remove_constraint(&mut self, id: usize) {
        self.set_apart(id, false);
        if let Some(constraint) = self.joints.made.remove(&id) {
            if let Hold::Joint(joint) = constraint.hold {
                self.impulses.remove(joint, true);
            }
            self.note_held(constraint.bodies);
            self.find_hung(constraint.bodies[1]);
            self.wake(constraint.bodies);
        }
    }

    /// Notes which of these objects a constraint holds.
    fn note_held(&mut self, bodies: [RigidBodyHandle; 2]) {
        for body in bodies {
            if self.joints.made.values().any(|c| c.bodies.contains(&body)) {
                self.world_sides.held.insert(body);
            } else {
                self.world_sides.held.remove(&body);
            }
        }
    }

    /// Notes the line an object turns about when two ball sockets hang it on the world.
    fn find_hung(&mut self, object: RigidBodyHandle) {
        let world = self.joints.world;
        let sockets = self.joints.made.values().filter_map(|c| {
            let Hold::Joint(joint) = c.hold else {
                return None;
            };
            let joint = &self.impulses.get(joint)?.data;
            let socket = joint.locked_axes == JointAxesMask::LOCKED_SPHERICAL_AXES;
            let own = c.bodies[1] == object && Some(c.bodies[0]) == world;
            (own && socket).then_some(joint.local_frame1.translation)
        });
        let points: Vec<Vec3> = sockets.collect();
        let line = match points[..] {
            [a, b] => (b - a).try_normalize().map(|along| (a, along)),
            _ => None,
        };
        match line {
            Some(line) => self.world_sides.hung.insert(object, line),
            None => self.world_sides.hung.remove(&object),
        };
    }

    pub(super) fn constraint_ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.joints.made.keys().copied()
    }

    /// The constraints that broke since the last call, and where.
    pub(crate) fn take_broken(&mut self) -> Vec<(usize, Vec3)> {
        std::mem::take(&mut self.joints.broken)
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
        body.set_additional_mass_properties(snapped_props, false);
        body.recompute_mass_properties_from_colliders(&self.colliders);
    }
}

/// gpGlobals->interval_per_tick.
const TICK: f32 = 0.015;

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
pub(in crate::physics) mod tests;
