//! Shapes and masses of compiled VPhysics solids.

use super::vector;
use glam::Vec3;
use modkit_core::ConvexPiece;
use rapier3d::prelude::{MassProperties, SharedShape};

/// One compiled convex piece's hull; None for a degenerate piece.
pub(super) fn piece_shape(piece: &ConvexPiece) -> Option<SharedShape> {
    let vertices = &piece.vertices;
    if vertices.len() < 4 || !vertices.iter().all(|point| point.is_finite()) {
        return None;
    }
    SharedShape::convex_hull(&vertices.iter().map(|p| vector(*p)).collect::<Vec<_>>())
}

/// A solid's mass properties. VPhysics takes the mass center and the inertia per kilogram
/// precomputed in the collision model (`compact`, the IVP compact surface's) rather than
/// ones derived from the hull it simulates.
pub(super) fn solid_masses(
    compact: Option<(Vec3, Vec3)>,
    shapes: &[SharedShape],
    mass: f32,
    inertia: f32,
) -> MassProperties {
    match compact {
        Some((center, unit)) if unit.is_finite() && unit.min_element() > 0. => {
            MassProperties::new(vector(center), mass, unit * mass * inertia)
        }
        _ => authored_mass_properties(shapes, mass, inertia),
    }
}

pub(super) fn authored_mass_properties(
    shapes: &[SharedShape],
    mass: f32,
    inertia: f32,
) -> MassProperties {
    let unit = shapes
        .iter()
        .map(|s| s.mass_properties(1.))
        .fold(MassProperties::default(), |sum, m| sum + m);
    let composite = if unit.mass() > 1e-9 {
        let mut scaled = unit;
        scaled.set_mass(mass, true);
        scaled
    } else {
        MassProperties::new(Vec3::ZERO, mass, Vec3::splat(mass * 0.01))
    };
    MassProperties::with_principal_inertia_frame(
        composite.local_com,
        mass,
        composite.principal_inertia() * inertia,
        composite.principal_inertia_local_frame,
    )
}
