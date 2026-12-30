//! Per-body drag controller steps (`drag.rs` holds the retail bases and queries).
use glam::Vec3;
use modkit_core::PhysicsSolid;
use rapier3d::prelude::{ColliderSet, Pose, RigidBody, RigidBodyHandle};

/// What a body's solid says about its drag.
#[derive(Clone, Copy, Debug)]
pub(super) struct SolidDrag {
    fractions: Option<Vec3>,
    coefficient: Option<f32>,
}

impl super::Physics {
    pub(super) fn note_drag(&mut self, body: RigidBodyHandle, solid: &PhysicsSolid) {
        let drag = SolidDrag {
            fractions: solid.drag_fractions,
            coefficient: solid.drag,
        };
        if drag.fractions.is_some() || drag.coefficient.is_some() {
            self.solid_drag.insert(body, drag);
        }
    }
}

/// `drag_geometry` with what the body's solid says.
pub(super) fn own_drag_geometry(
    body: &RigidBody,
    colliders: &ColliderSet,
    solid: Option<&SolidDrag>,
) -> Option<crate::drag::DragGeometry> {
    let mut own = drag_geometry(body, colliders)?;
    if let Some(fractions) = solid.and_then(|s| s.fractions) {
        own = own.with_fractions(fractions);
    }
    if let Some(coefficient) = solid.and_then(|s| s.coefficient) {
        own.coefficient = coefficient;
    }
    Some(own)
}

/// Body-local hull points (metres) of a body's colliders for its drag geometry.
pub(super) fn drag_geometry(
    body: &RigidBody,
    colliders: &ColliderSet,
) -> Option<crate::drag::DragGeometry> {
    let mut points = Vec::new();
    for handle in body.colliders() {
        let Some(collider) = colliders.get(*handle) else {
            continue;
        };
        let local = collider
            .position_wrt_parent()
            .copied()
            .unwrap_or_else(Pose::identity);
        let shape = collider.shape();
        let mut add = |p: Vec3| {
            let q = local * p;
            points.push(Vec3::new(q.x, q.y, q.z));
        };
        if let Some(hull) = shape.as_convex_polyhedron() {
            hull.points().iter().copied().for_each(&mut add);
        } else {
            let aabb = shape.compute_local_aabb();
            for i in 0..8 {
                add(Vec3::new(
                    if i & 1 == 0 { aabb.mins.x } else { aabb.maxs.x },
                    if i & 2 == 0 { aabb.mins.y } else { aabb.maxs.y },
                    if i & 4 == 0 { aabb.mins.z } else { aabb.maxs.z },
                ));
            }
        }
    }
    crate::drag::DragGeometry::from_points(&points)
}
/// One drag-controller step on a body (retail 10012ec0 order: linear, then angular).
pub(super) fn apply_drag(
    body: &mut RigidBody,
    geometry: &crate::drag::DragGeometry,
    density: f32,
    dt: f32,
    angular: bool,
) {
    use crate::drag::{angular_query, linear_query, step_factor};
    let props = body.mass_properties().local_mprops;
    let inertia = props.inv_principal_inertia.powf(0.5);
    let inv_inertia = Vec3::new(
        inertia.x * inertia.x,
        inertia.y * inertia.y,
        inertia.z * inertia.z,
    );
    let rotation = *body.rotation();
    let v = body.linvel();
    let local = rotation.inverse() * v;
    let factor = step_factor(
        linear_query(
            geometry.linear_basis(props.inv_mass),
            Vec3::new(local.x, local.y, local.z),
            geometry.coefficient,
        ),
        -0.5,
        density,
        dt,
    );
    if factor < 0. {
        body.set_linvel(v + v * factor, false);
    }
    if !angular {
        return;
    }
    let w = body.angvel();
    let local = rotation.inverse() * w;
    let factor = step_factor(
        angular_query(
            geometry.angular_basis(inv_inertia),
            Vec3::new(local.x, local.y, local.z),
            geometry.coefficient,
        ),
        -1.,
        density,
        dt,
    );
    if factor < 0. {
        body.set_angvel(w + w * factor, false);
    }
}
