//! The club swing's trace (CBaseHLBludgeonWeapon::Swing).
use super::{Physics, Scene};
use glam::Vec3;
use modkit_core::World;

const REACH: f32 = 75.;

/// A club hit still operates an ammo crate when the water effect replaces
/// the usual impact. Resolve crate use at the existing impact dispatch point.
#[derive(Clone, Copy, Debug)]
pub struct ClubImpact {
    wet: bool,
}

impl ClubImpact {
    pub(super) fn new(scene: &mut Scene, start: Vec3, end: Vec3) -> Self {
        let wet = scene.crowbar_splash(start, end);
        if !wet {
            scene
                .ragdoll_impacts
                .push(crate::ragdolls::Impact::Shot { start, end });
        }
        Self { wet }
    }

    /// Return whether to emit the ordinary impact sound, particles and decal.
    pub fn surface_impact(self, world: &World, scene: &mut Scene, entity: usize) -> bool {
        if scene.is_ammo_crate(entity) {
            scene.sounds.push(crate::player_use::SOUNDS[0].into());
            scene.use_ammo_crate(world, entity);
        }
        !self.wet
    }
}

pub(super) fn melee_trace(
    physics: &Physics,
    scene: &mut Scene,
    eye: Vec3,
    forward: Vec3,
) -> Option<crate::physics::RayHit> {
    // CBaseHLBludgeonWeapon::Swing first tries the full-range ray (and its
    // TraceAttackToTriggers), then a +/-16 hull shortened by its diagonal radius. The
    // target-origin dot rejects side/back hits.
    let first = physics.impact_ray(eye, forward, REACH);
    let end = first.map_or(eye + forward * REACH, |h| h.position);
    scene.attack_breakable_surfs((eye, end), crate::player_damage::DMG_CLUB, usize::MAX);
    let hit = first.or_else(|| hull_hit(physics, scene, eye, forward));
    if hit.is_none() {
        // A miss still checks water along the full swing, beyond the shortened hull.
        scene.crowbar_splash(eye, end);
    }
    hit
}

fn hull_hit(
    physics: &Physics,
    scene: &Scene,
    eye: Vec3,
    forward: Vec3,
) -> Option<crate::physics::RayHit> {
    let hit = physics.impact_hull(eye, forward, REACH - 1.732 * 16., Vec3::splat(16.))?;
    let target = physics
        .entity_pose(hit.entity)
        .map(|(origin, _)| origin)
        .or_else(|| scene.states.get(hit.entity).map(|state| state.origin))
        .unwrap_or(Vec3::ZERO);
    if (target - eye).normalize_or_zero().dot(forward) < 0.70721 {
        return None;
    }
    let extended = (hit.position - eye) * 2.;
    if let Some(ray) = physics.impact_ray(eye, extended.normalize_or_zero(), extended.length()) {
        return Some(ray);
    }
    // ChooseIntersectionPointAndActivity tries the eight hull corners and keeps the closest ray.
    let mut closest = None;
    let mut distance = f32::INFINITY;
    for x in [-16., 16.] {
        for y in [-16., 16.] {
            for z in [-16., 16.] {
                let delta = extended + Vec3::new(x, y, z);
                if let Some(ray) =
                    physics.impact_ray(eye, delta.normalize_or_zero(), delta.length())
                {
                    let length = eye.distance_squared(ray.position);
                    if length < distance {
                        closest = Some(ray);
                        distance = length;
                    }
                }
            }
        }
    }
    closest.or(Some(hit))
}

#[cfg(test)]
mod tests;
