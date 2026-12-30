//! Loose bodies that touch somebody's hull. The solver leaves resting contacts overlapping by up to
//! 0.04 units and removes more over some steps, where retail's keep a gap: taken as solid, a suitcase
//! leaning on somebody, or a box he walks along, would hold him.
use super::Physics;
use glam::Vec3;
use rapier3d::prelude::Collider;

/// How deep a loose body may press into a hull that only touches it.
const TOUCH: f32 = 0.25;

/// A hull smaller by a touch on every side, as far as it is that thick: what lies in this lies in
/// the hull.
pub(crate) fn core(mins: Vec3, maxs: Vec3) -> (Vec3, Vec3) {
    let inset = ((maxs - mins) * 0.5).min(Vec3::splat(TOUCH));
    (mins + inset, maxs - inset)
}

impl Physics {
    /// Whether a contact can push the collider's body away.
    pub(crate) fn is_loose(&self, collider: &Collider) -> bool {
        collider
            .parent()
            .is_some_and(|body| self.bodies[body].is_dynamic())
    }
}
