//! Triggers of the Citadel for what floats in its fields: trigger_vphysics_motion changes how
//! the objects inside it move, trigger_physics_trap dissolves them (Source SDK
//! `game/server/triggers.cpp` CTriggerVPhysicsMotion, `game/server/hl2/hl2_triggers.cpp`
//! CTriggerPhysicsTrap). Not modeled: added air density (three triggers of the installed maps
//! have it), the trail of sprites, ragdolls, and the slower steps of a player inside.

use crate::entities::{number, Scene, PLAYER};
use crate::npc_makers::is_npc_class;
use crate::object_orders::Order;
use crate::physics::is_projectile_entity;
use crate::player_damage::DamageInfo;
use crate::projectiles::{Attacker, Damage, DamageTarget};
use glam::Vec3;
use modkit_core::{Entity, World};

/// What a trigger_vphysics_motion does to the motion of an object in one step. No installed map
/// changes these in play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// The acceleration it adds: the difference to the normal gravity, and its own force.
    pull: Vec3,
    force: Vec3,
    /// The speed it brings an object down to, by at most `limit_step` in a step; 0 is none.
    limit: f32,
    limit_step: f32,
    scale: f32,
    angular_limit: f32,
    angular_scale: f32,
}

/// More than any health and armor.
const DEADLY: f32 = 10_000.;
/// sv_gravity.
const GRAVITY: f32 = 600.;

impl Motion {
    fn of(e: &Entity) -> Self {
        let angles = e
            .get("SetLinearForceAngles")
            .and_then(modkit_core::parse_vec3)
            .unwrap_or_default();
        let force = number(e, "SetLinearForce", 0.);
        Self {
            pull: Vec3::NEG_Z * (number(e, "SetGravityScale", 1.) - 1.) * GRAVITY,
            force: crate::physics::angles(angles) * Vec3::X * force,
            limit: number(e, "SetVelocityLimit", 0.),
            limit_step: number(e, "SetVelocityLimitDelta", 0.),
            scale: number(e, "SetVelocityScale", 1.),
            angular_limit: number(e, "SetAngVelocityLimit", 0.),
            angular_scale: number(e, "SetAngVelocityScale", 1.),
        }
    }

    /// CTriggerVPhysicsMotion::Simulate: what a step adds to an object's velocity and to its
    /// angular velocity in degrees. The gravity is left as it is for what the player holds.
    pub fn change(&self, velocity: Vec3, angular: Vec3, held: bool, dt: f32) -> (Vec3, Vec3) {
        let pull = if held { Vec3::ZERO } else { self.pull };
        let mut added = (pull + self.force) * dt;
        let velocity = velocity + added;
        let speed = velocity.length();
        if self.limit > 0. && speed > self.limit {
            let mut change = self.limit - speed;
            if self.limit_step != 0. {
                change = change.max(-self.limit_step);
            }
            added += velocity.normalize_or_zero() * change;
        }
        // The scales are rates: what is above or below 1 is gained or lost in a second.
        added += velocity * (self.scale - 1.) * dt;
        let mut turned = angular * (self.angular_scale - 1.) * dt;
        let spin = angular.length();
        if self.angular_limit > 0. && spin > self.angular_limit {
            turned += angular * (self.angular_limit / spin - 1.);
        }
        (added, turned)
    }
}

impl Scene {
    /// Every tick, for the objects inside. One that comes to rest is left alone; one that has
    /// just come in, or on which the field was just turned on, is woken.
    pub(in crate::entities) fn trigger_motion(
        &mut self,
        world: &World,
        id: usize,
        entered: &[usize],
    ) {
        if self.states[id].touchers.is_empty() {
            return;
        }
        let motion = Motion::of(self.ent(world, id));
        for &other in &self.states[id].touchers {
            if other != PLAYER && !is_npc_class(self.ent(world, other).class()) {
                let wake = entered.contains(&other);
                let order = Order::Motion { motion, wake };
                self.trains.object_orders.push((other, order));
            }
        }
    }

    /// CTriggerPhysicsTrap::Touch: what is animated and passes the filters dissolves, and the
    /// player dies. The
    /// gravity gun would be charged up instead; that one is not made yet, so it is left alone.
    pub(in crate::entities) fn trigger_physics_trap(&mut self, world: &World, entered: &[usize]) {
        for &other in entered {
            if other == PLAYER {
                // CEntityDissolve::Create does not dissolve the player but kills them at once,
                // whatever their armor and the skill.
                let death = DamageInfo::self_generic(DEADLY, self.player_feet);
                self.player_damage.push(death);
                continue;
            }
            if is_projectile_entity(other) {
                let order = crate::combine_balls::Order::Dissolve;
                self.combine_balls.orders.push((other, order));
                continue;
            }
            let class = self.ent(world, other).class();
            if is_npc_class(class) {
                let origin = self.states[other].origin;
                self.entity_damage.push(Damage {
                    target: DamageTarget::Entity(other),
                    amount: 0.,
                    kind: crate::player_damage::DMG_DISSOLVE,
                    dissolve: true,
                    direction: Vec3::ZERO,
                    origin,
                    attacker: Attacker::None,
                });
            } else if class != "weapon_physcannon" && !class.starts_with("func_") {
                self.remove_entity(other);
            }
        }
    }
}

#[cfg(test)]
mod tests;
