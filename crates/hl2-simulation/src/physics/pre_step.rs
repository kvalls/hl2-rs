//! What is done to every moving body before the solver's step: hard sweeps and foresight for what
//! moves fast, drag, and a note of how it was for what is told about the step afterwards. And what
//! is done right after it.

use super::drag_step::{apply_drag, own_drag_geometry};
use super::tumble::Tumbling;
use super::{body_thickness, Physics, MAX_VELOCITY, SCALE};
use glam::{Quat, Vec3};
use rapier3d::prelude::{Collider, RigidBodyHandle};
use std::collections::HashMap;

/// Rapier looks this far ahead (m) for the contacts of any body.
const FORESEEN: f32 = 0.5 * SCALE;

/// A body as the step begins.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PreStep {
    /// Velocity (m/s) and spin (rad/s).
    pub velocity: Vec3,
    pub spin: Vec3,
    /// The center of mass (m).
    pub center: Vec3,
    pub rotation: Quat,
}

impl Physics {
    /// Readies the bodies for a step of `dt` seconds. VPhysics' drag controller runs here
    /// (drag.rs: retail per-object bases, native air density).
    pub(super) fn before_step(&mut self, dt: f32) -> HashMap<RigidBodyHandle, PreStep> {
        self.world_sides.impacts.begin(dt);
        self.note_touched();
        let untouched = &mut self.world_sides.untouched;
        untouched.note_moved(&self.changed_entity_colliders);
        let mut before = HashMap::new();
        for (handle, body) in self.bodies.iter_mut() {
            if !body.is_dynamic() || body.is_sleeping() || !body.is_enabled() {
                continue;
            }
            // Something woke it since the last step.
            if untouched.remove(handle) {
                body.set_gravity_scale(1., false);
            }
            let travel = body.linvel().length() * dt;
            if let Some(thickness) = self.ccd_gated.get_mut(&handle) {
                if *thickness <= 0. {
                    *thickness = body_thickness(body, &self.colliders);
                }
                let fast = travel > *thickness;
                if body.is_ccd_enabled() != fast {
                    body.enable_ccd(fast);
                }
            }
            // The contacts of an impact have to be known in the step in which it happens.
            if travel > FORESEEN && body.soft_ccd_prediction() == 0. {
                let own = body
                    .colliders()
                    .first()
                    .and_then(|c| self.colliders.get(*c));
                let ragdoll = self.world_sides.ragdoll_bodies.contains_key(&handle);
                if own.map_or(0., Collider::contact_skin) > 0. && !ragdoll {
                    body.set_soft_ccd_prediction(MAX_VELOCITY * SCALE * dt);
                }
            }
            if self.air_density > 0. && !self.drag_disabled.contains(&handle) {
                let colliders = &self.colliders;
                let solid = self.solid_drag.get(&handle);
                let known = self.drag_geometry.entry(handle);
                let geometry = known.or_insert_with(|| own_drag_geometry(body, colliders, solid));
                if let Some(geometry) = *geometry {
                    let angular = !self.angular_drag_disabled.contains(&handle);
                    apply_drag(body, &geometry, self.air_density, dt, angular);
                }
            }
            let start = PreStep {
                velocity: body.linvel(),
                spin: body.angvel(),
                center: body.center_of_mass(),
                rotation: *body.rotation(),
            };
            before.insert(handle, start);
        }
        self.rub(dt);
        before
    }

    /// What Rapier's step leaves to do: free rotation, the devices and the limits.
    pub(super) fn finish_step(&mut self, tumbling: Tumbling, dt: f32) {
        self.time += f64::from(dt);
        self.tumble(tumbling, dt);
        self.rest_devices();
        self.limit_speeds();
    }
}
