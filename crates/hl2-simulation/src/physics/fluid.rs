//! VPhysics fluid controllers: buoyancy, water drag and the entry damping of
//! CCollisionEvent::FluidStartTouch (Source SDK `game/server/physics.cpp`).
//!
//! Every fluid in the installed HL2 maps (121 `fluid` blocks of the world's PHYSCOLLIDE
//! text over 79 maps) uses surfaceprop `water`, damping 0.01 and no current, so the map's
//! water brushes and the `water` density (1000 kg/m^3, `scripts/surfaceproperties.txt`)
//! describe them all. The controller's own float model is not traced; it stands in as:
//! - buoyancy: the water's weight over the submerged hull volume (Archimedes), the hull
//!   volume spread over a 3 x 3 x 3 grid of the body's own box so that each cell pushes
//!   at its submerged centre and a tilted body rights itself;
//! - drag: the fluid's own, not the air drag controller's: a small share of the full
//!   `density x speed^2 / 2` over the body's wet skin, so light props keep moving in water
//!   and shoot up to its surface. The density is the water's times the body's buoyancy
//!   ratio (mass over hull volume times material density), as for the lift.
use super::{body_bounds, Physics, SCALE};
use crate::drag::{angular_query, linear_query, DragGeometry, DEFAULT_COEFFICIENT};
use glam::{Mat3, Vec3};
use rapier3d::parry::bounding_volume::Aabb;
use rapier3d::prelude::{ColliderSet, RigidBody, RigidBodyHandle};

/// The `water` surfaceprop's density (kg/m^3).
pub const WATER_DENSITY: f32 = 1000.;
/// Drag along the leading skin and against the projected area (the maps' `damping` 0.01).
const SKIN_DRAG: f32 = 0.05;
const PRESSURE_DRAG: f32 = 0.01;
/// The skin's mean arm for spin drag, of the half diagonal (exact for a cube).
const SKIN_ARM: f32 = 0.62;
/// Cells per axis of the buoyancy grid.
const GRID: usize = 3;

/// Per-body fluid tracking and material densities on [`Physics`].
#[derive(Clone, Debug, Default)]
pub struct FluidState {
    pub(super) bodies: std::collections::HashSet<RigidBodyHandle>,
    pub(super) densities: std::collections::HashMap<RigidBodyHandle, f32>,
}

impl FluidState {
    pub(super) fn remove_body(&mut self, handle: RigidBodyHandle) {
        self.bodies.remove(&handle);
        self.densities.remove(&handle);
    }
}

/// A body touching water this step: its water surface (game units) and shape.
#[derive(Clone, Copy, Debug)]
pub struct Immersed {
    pub body: RigidBodyHandle,
    pub surface: f32,
    pub shape: BodyShape,
}

/// What water needs of a body's collision model, worked out once per body.
#[derive(Clone, Copy, Debug)]
pub struct BodyShape {
    /// The colliders' bounds in the body's frame (metres).
    pub local: Aabb,
    /// The colliders' volume (m^3).
    pub volume: f32,
    /// That volume over the hull's own: the share of the water's density the body meets.
    pub ratio: f32,
    /// The drag geometry water acts on: the hull's own projected areas. Brush solids
    /// store zero drag fractions (no air drag), but water still meets their faces.
    pub geometry: Option<DragGeometry>,
}

impl BodyShape {
    /// Computes the body's bounds, drag geometry, and effective displaced volume (from
    /// `mass / density` when the surfaceprop provides a positive density, else the raw
    /// collider hull volume for unauthored test bodies).
    pub fn of(body: &RigidBody, colliders: &ColliderSet, density: Option<f32>) -> Option<Self> {
        let hull_volume: f32 = body
            .colliders()
            .iter()
            .filter_map(|c| colliders.get(*c))
            .map(|c| c.shape().mass_properties(1.).mass())
            .sum();
        let mass = body.mass();
        let volume = match density {
            Some(d) if d > 0. && mass > 0. => mass / d,
            _ => hull_volume,
        };
        Some(Self {
            local: body_bounds::local_bounds(body, colliders)?,
            volume,
            ratio: if hull_volume > 0. {
                volume / hull_volume
            } else {
                1.
            },
            geometry: super::drag_geometry(body, colliders),
        })
    }
}

impl Physics {
    /// Records a body's surfaceprop density (kg/m^3) for retail Archimedes buoyancy.
    pub fn record_body_density(
        &mut self,
        body: RigidBodyHandle,
        material: Option<&modkit_core::SurfaceMaterial>,
    ) {
        if let Some(density) = material.map(|m| m.density).filter(|&d| d > 0.) {
            self.fluids.densities.insert(body, density);
        }
    }

    /// Returns a body's recorded surfaceprop density (kg/m^3), if known.
    pub fn body_density(&self, body: RigidBodyHandle) -> Option<f32> {
        self.fluids.densities.get(&body).copied()
    }

    /// Buoyancy and water drag for the bodies that touched water after the last step;
    /// runs before the next one. Sleeping and Gravity-Gun-held bodies are skipped.
    pub fn apply_fluids(&mut self, immersed: &[Immersed], dt: f32) {
        self.fluids.bodies.clear();
        let g = 600. * SCALE;
        for item in immersed {
            let Some(body) = self.bodies.get(item.body) else {
                continue;
            };
            if !body.is_dynamic() {
                continue;
            }
            self.fluids.bodies.insert(item.body);
            if body.is_sleeping()
                || body.gravity_scale() <= 0.
                || self.drag_disabled.contains(&item.body)
            {
                continue;
            }
            let local = item.shape.local;
            let surface = item.surface * SCALE;
            let pose = *body.position();
            let rotation = Mat3::from_quat(pose.rotation);
            let size = (local.maxs - local.mins) / GRID as f32;
            // Half the world height of one cell.
            let half_z = (rotation.row(2).abs() * size).element_sum() * 0.5;
            let cell_volume = item.shape.volume / (GRID * GRID * GRID) as f32;
            let mut submerged = 0.;
            let mut pushes = [(Vec3::ZERO, 0.); GRID * GRID * GRID];
            for (i, push) in pushes.iter_mut().enumerate() {
                let index = Vec3::new(
                    (i % GRID) as f32,
                    (i / GRID % GRID) as f32,
                    (i / (GRID * GRID)) as f32,
                );
                let centre = pose * (local.mins + size * (index + 0.5));
                let bottom = centre.z - half_z;
                let fraction = ((surface - bottom) / (2. * half_z).max(1e-4)).clamp(0., 1.);
                submerged += fraction;
                let at = Vec3::new(centre.x, centre.y, bottom + fraction * half_z);
                *push = (at, WATER_DENSITY * cell_volume * fraction * g * dt);
            }
            let Some(body) = self.bodies.get_mut(item.body) else {
                continue;
            };
            for (at, impulse) in pushes.into_iter().filter(|(_, i)| *i > 0.) {
                body.apply_impulse_at_point(Vec3::Z * impulse, at, false);
            }
            let submerged = submerged / pushes.len() as f32;
            if let (Some(geometry), true) = (item.shape.geometry, submerged > 0.) {
                let angular = !self.angular_drag_disabled.contains(&item.body);
                let density = WATER_DENSITY * item.shape.ratio * submerged;
                water_drag(body, &geometry, density, dt, angular);
            }
        }
    }

    /// FluidStartTouch's damping toward the surface: the linear velocity loses
    /// `0.5 x dot(v^, down) x CalculateLinearDrag(down) x density x dt` of itself, the
    /// angular velocity `0.25 x CalculateAngularDrag(w) x density x dt` (w in degrees per
    /// second as the SDK passes it), each at most all of it.
    pub fn fluid_entry_damping(&mut self, handle: RigidBodyHandle, dt: f32) {
        let Some(Some(geometry)) = self.drag_geometry.get(&handle).copied() else {
            return;
        };
        let Some(body) = self.bodies.get_mut(handle) else {
            return;
        };
        let props = body.mass_properties().local_mprops;
        let inv_inertia = props.inv_principal_inertia;
        let to_local = body.rotation().inverse();
        let drag_scale = WATER_DENSITY * dt;
        let v = body.linvel();
        let down = to_local * Vec3::NEG_Z;
        let query = linear_query(
            geometry.linear_basis(props.inv_mass),
            down,
            DEFAULT_COEFFICIENT,
        );
        let linear = 0.5 * v.normalize_or_zero().dot(Vec3::NEG_Z) * query * drag_scale;
        body.set_linvel(v * (1. - linear.clamp(0., 1.)), false);
        let w = body.angvel();
        let degrees = to_local * (w * 180. / std::f32::consts::PI);
        let query = angular_query(
            geometry.angular_basis(inv_inertia),
            degrees,
            DEFAULT_COEFFICIENT,
        );
        let angular = (0.25 * query * drag_scale).clamp(0., 1.);
        body.set_angvel(w * (1. - angular), false);
    }
}

/// Water drag on a body whose `density` is the fluid's share it meets (submerged part times
/// buoyancy ratio): half of `density x speed^2` over the body's leading skin, which for a convex
/// body is half its surface, and over its projected area. A turning body meets it at the skin's
/// distance from the centre. Taken implicitly, so a step slows a body and never turns it back.
fn water_drag(body: &mut RigidBody, geometry: &DragGeometry, density: f32, dt: f32, angular: bool) {
    let props = body.mass_properties().local_mprops;
    let faces = geometry.faces();
    let skin = SKIN_DRAG * faces.element_sum();
    let to_local = body.rotation().inverse();
    let v = body.linvel();
    let speed = v.length();
    let facing = (to_local * v).abs().dot(faces);
    let factor = 0.5 * density * (skin * speed + PRESSURE_DRAG * facing) * dt * props.inv_mass;
    body.set_linvel(v / (1. + factor), false);
    if !angular {
        return;
    }
    // Spin about the body's principal axes.
    let to_world = *body.rotation() * props.principal_inertia_local_frame;
    let w = to_world.inverse() * body.angvel();
    let arm = geometry.extents.length() * 0.5 * SKIN_ARM;
    let torque = 0.5 * density * skin * arm.powi(3) * w.length() * dt;
    let slowed = w / (Vec3::ONE + torque * props.inv_principal_inertia);
    body.set_angvel(to_world * slowed, false);
}

#[cfg(test)]
mod tests;
