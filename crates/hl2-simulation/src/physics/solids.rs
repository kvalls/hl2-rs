//! Shapes and masses of compiled VPhysics solids.

use super::{vector, SCALE};
use glam::Vec3;
use modkit_core::{ConvexPiece, Entity, PhysicsSolid};
use rapier3d::prelude::{MassProperties, SharedShape};

/// One compiled convex piece's hull; None for a degenerate piece.
pub(super) fn piece_shape(piece: &ConvexPiece) -> Option<SharedShape> {
    let vertices = &piece.vertices;
    if vertices.len() < 4 || !vertices.iter().all(|point| point.is_finite()) {
        return None;
    }
    SharedShape::convex_hull(&vertices.iter().map(|p| vector(*p)).collect::<Vec<_>>())
}

/// A map entity's solid as `CPhysicsProp::CreateVPhysics` hands it to VPhysics: mass x massScale
/// (when > 0), inertia x inertiaScale (when > 0, at least 0.5), then its `overridescript`.
pub(super) fn authored_solid(solid: &PhysicsSolid, entity: Option<&Entity>) -> PhysicsSolid {
    let mut solid = solid.clone();
    let text = |key: &str| entity.and_then(|e| e.get(key));
    let scale = |key: &str| {
        let scale = text(key).and_then(|v| v.trim().parse::<f32>().ok());
        scale.filter(|s| s.is_finite() && *s > 0.)
    };
    if let Some(scale) = scale("massScale") {
        solid.mass *= scale;
    }
    if let Some(scale) = scale("inertiaScale") {
        solid.inertia = (solid.inertia * scale).max(0.5);
    }
    if let Some(script) = text("overridescript") {
        source_assets::phy::override_solid(&mut solid, script);
    }
    // VPhysics rejects non-positive masses; keep the body simulable.
    solid.mass = solid.mass.max(0.001);
    solid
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
/// ones derived from the hull it simulates. Those are smaller than the hull's own, a crate's by
/// 1.41, so that everything turns more easily than it should.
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

fn authored_mass_properties(shapes: &[SharedShape], mass: f32, inertia: f32) -> MassProperties {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_scales_a_props_solid_and_its_override_has_the_last_word() {
        let file = PhysicsSolid {
            mass: 40.,
            inertia: 2.,
            ..Default::default()
        };
        let entity = |properties: &[(&str, &str)]| Entity {
            properties: (properties.iter())
                .map(|(key, value)| ((*key).into(), (*value).into()))
                .collect(),
        };
        assert_eq!(authored_solid(&file, None), file);
        let scaled = entity(&[("massScale", "20"), ("inertiaScale", "0.1")]);
        let solid = authored_solid(&file, Some(&scaled));
        assert_eq!(
            (solid.mass, solid.inertia, solid.rotdamping),
            (800., 0.5, 0.1)
        );
        // As on the swings of d1_trainstation_02 and the crates of the citadel.
        let swing = entity(&[("massScale", "20"), ("overridescript", "rotdamping,3.5")]);
        let solid = authored_solid(&file, Some(&swing));
        assert_eq!(
            (solid.mass, solid.inertia, solid.rotdamping),
            (800., 2., 3.5)
        );
        let heavy = entity(&[("massScale", "20"), ("overridescript", "mass,500")]);
        assert_eq!(authored_solid(&file, Some(&heavy)).mass, 500.);
    }
}
