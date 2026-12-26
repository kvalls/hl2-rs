//! Shapes and masses of compiled VPhysics solids.

use super::{vector, SCALE};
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

/// The sides of what stands for a round body.
const ROUND_SIDES: usize = 32;
/// One compiled piece of a body made at runtime. Props collide as their files say, like the map's
/// own: retail's barrels slide ahead of the player so (a round one creeps).
pub(super) fn runtime_piece(piece: &ConvexPiece, prop: bool) -> Option<SharedShape> {
    let round = (!prop).then(|| round_prism(&piece.vertices)).flatten();
    round.or_else(|| piece_shape(piece))
}
/// A hull that is a prism of at least 10 equal-radius sides about the model z axis (the
/// frag's w_grenade.phy: 12 sides, radius 1.808) with more sides. Native IVP rolls such a hull
/// along the floor with little loss (lob/roll samples: ~150 u/s held for most of a second); with
/// its own 12 it loses energy on every edge impact. No Rapier cylinder: its contacts with large
/// brushes lean by up to 9 degrees, and inside a compound the sweep of fast bodies leaves it out
/// (hard throws flew through walls).
fn round_prism(vertices: &[Vec3]) -> Option<SharedShape> {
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
    let rim = |k: usize| {
        let turn = k as f32 * std::f32::consts::TAU / ROUND_SIDES as f32;
        [low, high].map(|z| Vec3::new(radius * turn.cos(), radius * turn.sin(), z) * SCALE)
    };
    SharedShape::convex_hull(&(0..ROUND_SIDES).flat_map(rim).collect::<Vec<_>>())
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
