//! Shapes and masses of compiled VPhysics solids.

use super::{vector, SCALE};
use glam::Vec3;
use modkit_core::ConvexPiece;
use rapier3d::prelude::{MassProperties, Pose, SharedShape};

/// A hull that is a prism of at least 10 equal-radius sides about the model z axis (the
/// frag's w_grenade.phy: 12 sides, radius 1.808) as a smooth Rapier cylinder plus its
/// local offset/rotation onto the model z axis. Keeping the cylinder un-compounded lets
/// Rapier 0.36's CCD sweep it (a compound whose children have no ToiProxy skips CCD).
pub(super) fn prism_cylinder(vertices: &[Vec3]) -> Option<(Pose, SharedShape)> {
    let rim: Vec<_> = vertices
        .iter()
        .filter(|v| v.truncate().length() > 0.5)
        .collect();
    if rim.len() < 20 {
        return None;
    }
    let radius = rim.iter().map(|v| v.truncate().length()).sum::<f32>() / rim.len() as f32;
    if rim
        .iter()
        .any(|v| (v.truncate().length() - radius).abs() > 0.02 * radius)
    {
        return None;
    }
    let (low, high) = rim
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v.z), h.max(v.z)));
    if high - low < radius {
        return None;
    }
    // Rapier cylinders run along their local y; turn that onto the model z axis.
    Some((
        Pose::new(
            Vec3::new(0., 0., (low + high) * 0.5 * SCALE),
            Vec3::new(std::f32::consts::FRAC_PI_2, 0., 0.),
        ),
        SharedShape::cylinder((high - low) * 0.5 * SCALE, radius * SCALE),
    ))
}

/// A solid's collider shapes with their local poses: each compiled piece as a
/// prism cylinder or hull, or the bounds cuboid when there are no usable pieces.
pub(super) fn solid_shapes(
    pieces: Option<&[ConvexPiece]>,
    half_extents: Vec3,
) -> Vec<(Pose, SharedShape)> {
    pieces
        .and_then(|pieces| {
            pieces
                .iter()
                .map(|piece| {
                    prism_cylinder(&piece.vertices)
                        .or_else(|| piece_shape(piece).map(|s| (Pose::IDENTITY, s)))
                })
                .collect::<Option<Vec<_>>>()
        })
        .filter(|shapes| !shapes.is_empty())
        .unwrap_or_else(|| {
            vec![(
                Pose::IDENTITY,
                SharedShape::cuboid(
                    half_extents.x * SCALE,
                    half_extents.y * SCALE,
                    half_extents.z * SCALE,
                ),
            )]
        })
}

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
