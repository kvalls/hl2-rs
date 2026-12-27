//! What the map asks of its physics objects (the inputs EnableMotion, DisableMotion, Wake, Sleep
//! and ForceDrop, a trigger_teleport's move, a trigger_push's push): the scene takes the orders and the physics world
//! carries them out after the scene's tick (Source SDK server/props.cpp CPhysicsProp,
//! server/physobj.cpp CPhysBox, server/triggers.cpp CTriggerTeleport).

use crate::entities::{brush_triggers::motion::Motion, Scene};
use crate::gameplay::{Inventory, Weapon};
use crate::physics::{motion::Hold, Physics};
use glam::{Quat, Vec3};
use modkit_core::{movement::TICK, World};
use std::collections::BTreeMap;

pub mod devices;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// EnableMotion: it may move from now on.
    Start,
    /// DisableMotion: it stops where it is; only what the hold names frees it again.
    Stop(Hold),
    Wake,
    Sleep,
    /// EnableDamageForces, DisableDamageForces: whether damage pushes it.
    DamageForces(bool),
    /// ForceDrop: the player lets go of what they carry (ForceDropOfCarriedPhysObjects).
    Drop,
    /// CBaseEntity::Teleport; without a rotation it stays turned as it is.
    Move {
        origin: Vec3,
        rotation: Option<Quat>,
    },
    /// An input of a constraint, a motor, a thruster or a sensor.
    Device(devices::Input),
    /// CTriggerPush::Touch: a speed at once, or for this tick the force that gives it to 100 kg in
    /// a second.
    Push {
        velocity: Vec3,
        once: bool,
    },
    /// CTriggerVPhysicsMotion: how a field changes this tick's motion of what is awake in it.
    Motion {
        motion: Motion,
        wake: bool,
    },
}

impl Scene {
    /// VPhysics objects move in the physics world; scene logic (trigger touches of physics
    /// objects and their filters) reads their current pose.
    pub fn follow_objects(&mut self, physics: &Physics) {
        for &id in physics.dynamic.keys() {
            if let (Some((origin, rotation)), Some(state)) =
                (physics.entity_pose(id), self.states.get_mut(id))
            {
                state.origin = origin;
                state.rotation = rotation;
            }
        }
    }
}

impl Inventory {
    /// Carries out the scene's orders, then tells it which objects were set moving.
    pub fn carry_out_orders(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
    ) {
        for (id, order) in std::mem::take(&mut scene.trains.object_orders) {
            match order {
                Order::Start => {
                    physics.enable_motion(id);
                }
                Order::Stop(hold) => physics.disable_motion(id, hold),
                Order::Wake => physics.rest_object(id, false),
                Order::Sleep => physics.rest_object(id, true),
                Order::DamageForces(on) => {
                    physics.motion.damage_forces.insert(id, on);
                }
                Order::Drop => self.let_go_of(id, weapons, (world, scene), physics),
                Order::Move { origin, rotation } => physics.teleport_object(id, origin, rotation),
                Order::Device(input) => scene.device_input(world, physics, id, input),
                Order::Push { velocity, once } => {
                    let mass = physics.entity_mass(id).unwrap_or(100.).max(1.);
                    let share = if once { 1. } else { 100. * TICK / mass };
                    physics.add_entity_velocity(id, velocity * share, Vec3::ZERO);
                }
                Order::Motion { motion, wake } => {
                    let held = self.physcannon.held == Some(id)
                        || self.carry.as_ref().is_some_and(|grab| grab.entity == id);
                    physics.move_in_field(id, wake, |velocity, turn| {
                        motion.change(velocity, turn, held, TICK)
                    });
                }
            }
        }
        scene.hear_devices(world, physics);
        // What damage has left of those that enough of it sets moving (0 until the first hit).
        for id in physics.held_by_health() {
            let health = scene.states.get(id).map_or(0., |state| state.value);
            if health > 0. {
                physics.start_by_damage(id, health);
            }
        }
        for id in physics.take_started() {
            scene.fire(id, "OnMotionEnabled", id);
        }
    }

    /// The player lets go of `id`, whether a hand or the gravity gun holds it.
    fn let_go_of(
        &mut self,
        id: usize,
        weapons: &BTreeMap<String, Weapon>,
        (world, scene): (&World, &mut Scene),
        physics: &mut Physics,
    ) {
        if self.carry.as_ref().is_some_and(|grab| grab.entity == id) {
            self.carry_shutdown(weapons, physics, scene, world, false);
        }
        if self.physcannon.held == Some(id) {
            self.physcannon_release(physics, scene, world, false);
        }
    }
}

#[cfg(test)]
mod tests;
