//! The player's hull against shapes without planes of their own: round props, meshes.

use super::{vector, Physics, PLAYER_GROUPS, SCALE};
use glam::Vec3;
use rapier3d::parry::query::{cast_shapes, ShapeCastOptions};
use rapier3d::prelude::{Collider, ColliderHandle, Cuboid, Pose, QueryFilter};

/// A sweep that ends no more than this nearer to a surface slides along it (units).
const GRAZE: f32 = 0.001;

/// The share of the sweep before a hit and the surface's normal there.
type Hit = (f32, Vec3);

fn slides(delta: Vec3, (fraction, normal): Hit) -> bool {
    fraction < 1e-4 && normal.dot(delta) > -GRAZE
}

fn nearer(a: Option<Hit>, b: Option<Hit>) -> Option<Hit> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
        _ => a.or(b),
    }
}

/// The hull against each part of a grouped shape, without the parts it slides along.
fn sweep_parts(
    (from, hull, delta): (&Pose, &Cuboid, Vec3),
    collider: &Collider,
    options: ShapeCastOptions,
) -> Option<Hit> {
    let parts = collider.shape().as_compound()?;
    let hits = parts.shapes().iter().filter_map(|(offset, part)| {
        let at = *collider.position() * *offset;
        let (moving, still) = (vector(delta), vector(Vec3::ZERO));
        let hit = cast_shapes(from, moving, hull, &at, still, &**part, options).ok()??;
        let normal = -Vec3::new(hit.normal1.x, hit.normal1.y, hit.normal1.z);
        let hit = (hit.time_of_impact.clamp(0., 1.), normal);
        (!slides(delta, hit)).then_some(hit)
    });
    hits.fold(None, |best, hit| nearer(best, Some(hit)))
}

impl Physics {
    /// How far the hull gets of `delta`, and the normal of what stops it. What it only
    /// slides along does not count: the cast reports a body that it starts beside for any
    /// rounding of a direction along its side, and a player against a barrel had no ground.
    pub(super) fn sweep_round(
        &self,
        from: &Pose,
        hull: &Cuboid,
        delta: Vec3,
        seen: &dyn Fn(ColliderHandle, &Collider) -> bool,
    ) -> Option<Hit> {
        let options = ShapeCastOptions {
            max_time_of_impact: 1.,
            target_distance: 0.03125 * SCALE,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let (mut beside, mut best) = (Vec::new(), None);
        loop {
            let open =
                |handle: ColliderHandle, c: &Collider| seen(handle, c) && !beside.contains(&handle);
            let filter = QueryFilter::default()
                .groups(PLAYER_GROUPS)
                .exclude_sensors()
                .predicate(&open);
            let Some((handle, hit)) =
                self.queries(filter)
                    .cast_shape(from, vector(delta), hull, options)
            else {
                return best;
            };
            let normal = Vec3::new(hit.normal1.x, hit.normal1.y, hit.normal1.z);
            let hit = (hit.time_of_impact.clamp(0., 1.), normal);
            let collider = &self.colliders[handle];
            let grouped = collider.shape().as_compound().is_some();
            if !slides(delta, hit) || !(grouped || collider.shape().is_convex()) {
                return nearer(best, Some(hit));
            }
            best = nearer(best, sweep_parts((from, hull, delta), collider, options));
            beside.push(handle);
        }
    }
}
