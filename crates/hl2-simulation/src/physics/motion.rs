//! Objects whose motion is off (IPhysicsObject::EnableMotion): props and boxes the map starts that
//! way, what an input stopped and what a launch stuck in a wall; and what sets them moving: the
//! map's inputs, a pickup or a punt, a blow, damage (Source SDK server/props.cpp CPhysicsProp,
//! server/physobj.cpp CPhysBox). Such an object stands on a fixed body and follows its entity; [`Physics::dynamic`] holds only those that may move.

use super::{Physics, DEBRIS_GROUPS, INTERACTIVE_DEBRIS_GROUPS, SCALE};
use glam::{Quat, Vec3};
use modkit_core::{Entity, World};
use rapier3d::prelude::{MassProperties, Pose, RigidBodyBuilder, RigidBodyHandle, RigidBodyType};
use std::collections::{BTreeMap, HashMap};

/// What sets an object moving whose motion is off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    /// SF_PHYSPROP_ENABLE_ON_PHYSCANNON, SF_PHYSBOX_ENABLE_ON_PHYSCANNON: a pickup or a punt.
    by_hand: bool,
    /// `forcetoenablemotion`: a blow's speed times the mass behind it.
    by_force: f32,
    /// `damagetoenablemotion`: damage that leaves less health than this.
    by_damage: f32,
    /// SF_PHYSPROP_PREVENT_PLAYER_TOUCH_ENABLE and the box's: the player's blows do not count.
    spares_player: bool,
}

impl Hold {
    /// What frees this prop or box, and whether the map starts it with its motion off.
    fn read(e: &Entity) -> (Self, bool) {
        let flags = crate::npc_makers::flags(e);
        let (off, by_hand, spares_player) = if e.class().starts_with("func_physbox") {
            (0x8000, 0x2_0000, 0x80_0000)
        } else {
            (0x8, 0x40, 0x400)
        };
        let number = |key: &str| {
            let value = e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
            value.filter(|v| v.is_finite()).unwrap_or(0.)
        };
        let hold = Self {
            by_hand: flags & by_hand != 0,
            by_force: number("forcetoenablemotion"),
            by_damage: number("damagetoenablemotion"),
            spares_player: flags & spares_player != 0,
        };
        let starts = flags & off != 0 || hold.by_force > 0. || hold.by_damage > 0.;
        (hold, starts)
    }

    /// The hold of an object the map starts with its motion off; `None` when it may move.
    pub(crate) fn of(e: &Entity) -> Option<Self> {
        let (hold, starts) = Self::read(e);
        starts.then_some(hold)
    }

    /// What frees an object that DisableMotion stops: blows and damage free it only once.
    pub fn after_stop(e: &Entity) -> Self {
        Self {
            by_hand: Self::read(e).0.by_hand,
            ..Self::default()
        }
    }
}

/// The objects whose motion is off.
#[derive(Default)]
pub struct Motion {
    /// The fixed bodies of those that wait to move, and what sets them moving.
    still: BTreeMap<usize, (RigidBodyHandle, Hold)>,
    /// Props a launch stuck in the world (StickAtPosition: motion disabled, debris,
    /// SF_PHYSPROP_ENABLE_ON_PHYSCANNON until a gravity gun or +USE pickup) and the
    /// position they return to when freed (SetEnableMotionPosition: before the embed).
    pub stuck: HashMap<usize, Vec3>,
    /// Those that were set moving since the last `take_started`: OnMotionEnabled is due.
    started: Vec<usize>,
    /// Whether damage pushes an object, where an input said so; else its key `nodamageforces`
    /// does (EFL_NO_DAMAGE_FORCES).
    pub damage_forces: HashMap<usize, bool>,
}

/// The body of an object: a fixed one while it is held.
pub(super) fn builder(hold: Option<Hold>) -> RigidBodyBuilder {
    match hold {
        Some(_) => RigidBodyBuilder::fixed(),
        None => RigidBodyBuilder::dynamic(),
    }
}

/// Preserve the center and inertia per kilogram in the original principal frame.
pub(super) fn rescaled_mass(props: MassProperties, mass: f32) -> MassProperties {
    let scale = mass / props.mass().max(1e-6);
    MassProperties::with_principal_inertia_frame(
        props.local_com,
        mass,
        props.principal_inertia() * scale,
        props.principal_inertia_local_frame,
    )
}

impl Physics {
    /// A motion controller's step on an object: `change` gives what is added to its velocity and
    /// to its own angular velocity in degrees. An object at rest stays so unless it is woken.
    pub fn move_in_field(
        &mut self,
        id: usize,
        wake: bool,
        change: impl Fn(Vec3, Vec3) -> (Vec3, Vec3),
    ) {
        let Some(handle) = self.dynamic.get(&id).copied() else {
            return;
        };
        let asleep = self.bodies.get(handle).is_none_or(|b| b.is_sleeping());
        let Some(state) = self.body_state(handle).filter(|_| wake || !asleep) else {
            return;
        };
        let (added, turned) = change(state.velocity, state.local_angular_degrees);
        if wake || added != Vec3::ZERO || turned != Vec3::ZERO {
            self.add_entity_velocity(id, added, turned);
        }
    }

    /// Whether an object's motion is off, by the map, an input or a launch that stuck it.
    pub fn is_motion_disabled(&self, id: usize) -> bool {
        self.motion.still.contains_key(&id) || self.motion.stuck.contains_key(&id)
    }

    /// IPhysicsObject::SetVelocity: world units/s and rad/s; the body wakes.
    pub(crate) fn launch_body(&mut self, body: RigidBodyHandle, velocity: Vec3, spin: Vec3) {
        if let Some(b) = self.bodies.get_mut(body) {
            b.set_linvel(super::vector(velocity), true);
            b.set_angvel(spin, true);
        }
    }

    /// Authored mass (kg) even while the body is temporarily `RigidBodyType::Fixed`
    /// (`body.mass()` returns 0 for Fixed bodies).
    pub fn authored_mass(&self, id: usize) -> Option<f32> {
        let body = self.bodies.get(self.object_body(id)?)?;
        let local = body.mass_properties().local_mprops;
        if local.inv_mass > 0. {
            Some(local.mass())
        } else {
            let mass = body.mass();
            (mass > 0.).then_some(mass)
        }
    }

    /// IPhysicsObject::SetMass on an entity's body: the inertia goes with the mass. False when
    /// the entity has no body.
    pub(crate) fn set_entity_mass(&mut self, id: usize, mass: f32) -> bool {
        let Some(handle) = self.object_body(id) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(handle) else {
            return false;
        };
        let changed = rescaled_mass(body.mass_properties().local_mprops, mass);
        // The colliders carry no density: their mass is the authored additional mass.
        body.set_additional_mass_properties(changed, true);
        body.recompute_mass_properties_from_colliders(&self.colliders);
        self.drag_geometry.remove(&handle);
        true
    }

    /// Takes in the body of a prop or box of the map.
    pub(super) fn add_object(&mut self, id: usize, body: RigidBodyHandle, hold: Option<Hold>) {
        match hold {
            Some(hold) => {
                self.motion.still.insert(id, (body, hold));
            }
            None => {
                self.ccd_gated.insert(body, 0.);
                self.dynamic.insert(id, body);
            }
        }
    }

    /// The body of an object, whether it may move or not.
    pub(crate) fn object_body(&self, id: usize) -> Option<RigidBodyHandle> {
        let still = || self.motion.still.get(&id).map(|(body, _)| *body);
        self.dynamic.get(&id).copied().or_else(still)
    }

    /// Forgets the object whose body goes out of the simulation.
    pub(super) fn forget_object(&mut self, handle: RigidBodyHandle) {
        // A held body can retire before the controller detaches. Once its
        // binding is gone the controller can no longer find this handle.
        self.drag_disabled.remove(&handle);
        self.angular_drag_disabled.remove(&handle);
        self.motion.still.retain(|_, (body, _)| *body != handle);
        self.motion
            .stuck
            .retain(|id, _| self.dynamic.get(id) != Some(&handle));
        // A runtime fragment can also be known by the original prop's id.
        let runtime = self
            .dynamic
            .range(super::PROJECTILE_ENTITY_IDS)
            .find_map(|(&id, &body)| (body == handle).then_some(id));
        if let Some(id) = runtime {
            self.dynamic.remove(&id);
            self.entity_colliders.remove(&id);
            self.prop_materials.remove(&id);
            self.launched.remove(&id);
            self.thrown_by_player.remove(&id);
        }
    }

    /// The entity a body belongs to.
    pub(super) fn entity_of_body(&self, body: RigidBodyHandle) -> Option<usize> {
        let collider = *self.bodies.get(body)?.colliders().first()?;
        let id = self.colliders.get(collider)?.user_data.checked_sub(1)?;
        usize::try_from(id).ok()
    }

    /// An object that may not move stands where its entity is.
    pub(super) fn place_still(&mut self, id: usize, target: Option<Pose>, enabled: bool) {
        let still = self.motion.still.get(&id).map(|(body, _)| *body);
        let (Some(handle), Some(target)) = (still, target) else {
            return;
        };
        self.set_body_enabled(handle, enabled);
        let Some(body) = self.bodies.get_mut(handle) else {
            return;
        };
        if *body.position() != target {
            body.set_position(target, false);
        }
    }

    /// CPhysicsProp::EnableMotion and CPhysBox::EnableMotion: the object may move from now on and
    /// is awake. A stuck prop first returns to where it was before it went into the wall. False
    /// for what has no body.
    pub fn enable_motion(&mut self, id: usize) -> bool {
        let Some(handle) = self.object_body(id) else {
            return false;
        };
        let held = self.motion.still.remove(&id).is_some();
        let back = self.motion.stuck.remove(&id);
        let Some(body) = self.bodies.get_mut(handle) else {
            return false;
        };
        if held || back.is_some() {
            body.set_body_type(RigidBodyType::Dynamic, true);
            body.recompute_mass_properties_from_colliders(&self.colliders);
        }
        if let Some(back) = back {
            let mut pose = *body.position();
            pose.translation = back * SCALE;
            body.set_position(pose, true);
        }
        body.wake_up(true);
        if held {
            self.add_object(id, handle, None);
        }
        self.motion.started.push(id);
        true
    }

    /// EnableMotion(false): the object stops where it is.
    pub fn disable_motion(&mut self, id: usize, hold: Hold) {
        let Some(handle) = self.dynamic.remove(&id) else {
            return;
        };
        self.ccd_gated.remove(&handle);
        self.motion.stuck.remove(&id);
        if let Some(body) = self.bodies.get_mut(handle) {
            body.set_linvel(Vec3::ZERO, false);
            body.set_angvel(Vec3::ZERO, false);
            body.set_body_type(RigidBodyType::Fixed, false);
        }
        self.motion.still.insert(id, (handle, hold));
    }

    /// An object that may move whatever its entity's keys say, without OnMotionEnabled.
    pub(super) fn free(&mut self, id: usize) {
        if self.motion.still.contains_key(&id) && self.enable_motion(id) {
            self.motion.started.pop();
        }
    }

    /// The objects set moving since the last call.
    pub fn take_started(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.motion.started)
    }

    /// CanBePickedUpByPhyscannon for an object whose motion is off: the mass (kg) of one that a
    /// pickup or a punt sets moving.
    pub(crate) fn waiting_mass(&self, id: usize) -> Option<f32> {
        let held = self.motion.still.get(&id);
        held.filter(|(_, hold)| hold.by_hand)?;
        self.authored_mass(id)
    }

    /// The objects a pickup would set moving.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = usize> + '_ {
        let by_hand = self
            .motion
            .still
            .iter()
            .filter(|(_, (_, hold))| hold.by_hand);
        by_hand.map(|(id, _)| *id)
    }

    /// The objects that enough damage sets moving.
    pub(crate) fn held_by_health(&self) -> Vec<usize> {
        let held = self.motion.still.iter();
        let held = held.filter(|(_, (_, hold))| hold.by_damage > 0.);
        held.map(|(id, _)| *id).collect()
    }

    /// CPhysicsProp::OnTakeDamage: damage whose push (kg m/s) is as strong as
    /// `forcetoenablemotion` sets it moving.
    pub(super) fn start_by_push(&mut self, id: usize, push: Vec3) -> bool {
        let held = self.motion.still.get(&id);
        let strong = |hold: &Hold| hold.by_force > 0. && push.length() / SCALE >= hold.by_force;
        held.is_some_and(|(_, hold)| strong(hold)) && self.enable_motion(id)
    }

    /// CBaseEntity::OnTakeDamage: the damage's push (kg m/s) at a point, or on the middle of the
    /// object. One that no damage pushes takes only the push that sets it moving.
    pub fn damage_push(&mut self, world: &World, id: usize, push: Vec3, at: Option<Vec3>) {
        let started = self.start_by_push(id, push);
        let spared = || world.entities.get(id)?.get("nodamageforces")?.parse().ok();
        let told = self.motion.damage_forces.get(&id).copied();
        if !started && !told.unwrap_or_else(|| spared().unwrap_or(0) == 0) {
            return;
        }
        match at {
            Some(at) => self.impulse_at(id, push, at),
            None => self.impulse(id, push, 1.),
        }
    }

    /// CPhysicsProp::OnTakeDamage: damage that leaves it less health than `damagetoenablemotion`
    /// sets it moving.
    pub fn start_by_damage(&mut self, id: usize, health: f32) {
        let held = self.motion.still.get(&id);
        if held.is_some_and(|(_, hold)| hold.by_damage > 0. && health < hold.by_damage) {
            self.enable_motion(id);
        }
    }

    /// CPhysicsProp::VPhysicsCollision: a blow of enough speed times mass sets it moving, with the
    /// momentum that hit it (ComputeEnablingImpulse).
    pub(super) fn start_by_blows(&mut self) {
        if self.motion.still.is_empty() {
            return;
        }
        let mut due = Vec::new();
        for event in &self.resolved_collisions {
            for side in 0..2 {
                let held =
                    event.entities[side].and_then(|id| Some((id, self.motion.still.get(&id)?)));
                let Some((id, (_, hold))) = held.filter(|(_, (_, hold))| hold.by_force > 0.) else {
                    continue;
                };
                let other = 1 - side;
                let body = self
                    .colliders
                    .get(event.colliders[other])
                    .and_then(|c| c.parent());
                let player = body.is_some() && body == self.player_shadow.map(|(body, _)| body);
                let mass = event.masses[other];
                if player && hold.spares_player || event.speed * mass < hold.by_force {
                    continue;
                }
                let arm = event.position - event.origins[other];
                let speed = event.pre_velocities[other] + event.spins[other].cross(arm);
                due.push((id, speed * mass * SCALE, event.position));
            }
        }
        for (id, push, at) in due {
            if self.motion.still.contains_key(&id) && self.enable_motion(id) {
                self.impulse_at(id, push, at);
            }
        }
    }

    /// CBaseEntity::Teleport of an object: where it goes and how it stands there; it keeps its
    /// speed.
    pub fn teleport_object(&mut self, id: usize, origin: Vec3, rotation: Option<Quat>) {
        let body = self
            .object_body(id)
            .and_then(|body| self.bodies.get_mut(body));
        if let Some(body) = body {
            let rotation = rotation.unwrap_or(body.position().rotation);
            body.set_position(super::pose(origin, rotation), true);
        }
    }

    /// CBreakableProp::StickAtPosition: teleport to `position`, EnableMotion(false),
    /// SF_PHYSPROP_ENABLE_ON_PHYSCANNON and COLLISION_GROUP_DEBRIS; `save` is the
    /// position before the embed, where EnableMotion puts it back.
    pub fn stick(&mut self, id: usize, position: Vec3, save: Vec3) {
        let Some(&handle) = self.dynamic.get(&id) else {
            return;
        };
        let Some(body) = self.bodies.get_mut(handle) else {
            return;
        };
        let mut pose = *body.position();
        pose.translation = position * SCALE;
        body.set_body_type(RigidBodyType::Fixed, true);
        body.set_position(pose, true);
        body.set_linvel(Vec3::ZERO, false);
        body.set_angvel(Vec3::ZERO, false);
        for collider in body.colliders().to_vec() {
            if let Some(c) = self.colliders.get_mut(collider) {
                c.set_collision_groups(DEBRIS_GROUPS);
            }
        }
        self.interactive_debris.remove(&handle);
        self.motion.stuck.insert(id, save);
    }

    /// Physgun_OnPhysGunPickup (gravity gun pickups and punts, +USE pickups): what waits for a
    /// hand and what is stuck may move again, and held debris becomes interactive debris
    /// (COLLISION_GROUP_INTERACTIVE_DEBRIS; other groups are left alone).
    pub fn physgun_pickup(&mut self, id: usize) {
        let waits = self
            .motion
            .still
            .get(&id)
            .is_some_and(|(_, hold)| hold.by_hand);
        if waits || self.motion.stuck.contains_key(&id) {
            self.enable_motion(id);
        }
        let Some(&handle) = self.dynamic.get(&id) else {
            return;
        };
        let Some(body) = self.bodies.get(handle) else {
            return;
        };
        let mut changed = false;
        for collider in body.colliders().to_vec() {
            if let Some(c) = self.colliders.get_mut(collider) {
                if c.collision_groups() == DEBRIS_GROUPS {
                    c.set_collision_groups(INTERACTIVE_DEBRIS_GROUPS);
                    changed = true;
                }
            }
        }
        if changed {
            self.interactive_debris.insert(handle);
        }
    }

    pub fn is_interactive_debris(&self, id: usize) -> bool {
        self.dynamic
            .get(&id)
            .is_some_and(|h| self.interactive_debris.contains(h))
    }

    /// Interactive debris converts back to debris when it comes to rest.
    pub(super) fn settle_interactive_debris(&mut self) {
        if self.interactive_debris.is_empty() {
            return;
        }
        let bodies = &self.bodies;
        let asleep: Vec<RigidBodyHandle> = self
            .interactive_debris
            .iter()
            .copied()
            .filter(|h| bodies.get(*h).is_none_or(|b| b.is_sleeping()))
            .collect();
        for handle in asleep {
            self.interactive_debris.remove(&handle);
            let Some(body) = self.bodies.get(handle) else {
                continue;
            };
            for collider in body.colliders().to_vec() {
                if let Some(c) = self.colliders.get_mut(collider) {
                    if c.collision_groups() == INTERACTIVE_DEBRIS_GROUPS {
                        c.set_collision_groups(DEBRIS_GROUPS);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
