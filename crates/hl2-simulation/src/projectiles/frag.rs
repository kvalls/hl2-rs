//! How a thrown frag moves (grenade_frag.cpp, npc_grenade_frag): as a rigid body, or as a swept
//! box where its solid is not loaded.

use super::Projectile;
use crate::physics::{Physics, ProjectileHull};
use glam::Vec3;

/// VPhysics contact with the world (surfaceprops grenade x default/concrete/tile).
const FRAG_FRICTION: f32 = 0.9 * 0.8;
/// GRENADE_COEFFICIENT_OF_RESTITUTION, only for characters (entity ray in VPhysicsUpdate).
const GRENADE_RESTITUTION: f32 = 0.2;
const FRAG_ELASTICITY: f32 = 0.01 * 0.2;
/// Normal speeds below this are resting/rolling contact rather than impacts
/// (gravity adds 9 u/s per tick); fitted with the native samples.
const FRAG_RESTING_SPEED: f32 = 60.;
/// Constant rolling/sliding deceleration on the ground, fitted to native (u/s^2).
const FRAG_ROLL_DECELERATION: f32 = 190.;
/// Effective VPhysics air drag of the thrown frag: dv/dt = -c |v| v (per unit).
/// The drag code is in vphysics.dll (not the SDK) and w_grenade.phy sets damping 0;
/// c is fitted to native HDR captures (2026-10-10: 8 ent_text samples of one throw,
/// RMS 3.7 units; an independent throw at another pitch/yaw predicted within 3 units).
const FRAG_AIR_DRAG: f32 = 6.4e-4;

/// Frag grenade motion. Native uses a VPhysics object (w_grenade.phy, surfaceprop
/// "grenade": friction 0.9, elasticity 0.01). CGrenadeFrag::VPhysicsUpdate's 0.2
/// restitution reflection only applies to entities its collision group skips; world
/// contacts are VPhysics: practically no bounce, and an impact removes tangential speed
/// by the Coulomb impulse friction x |normal speed| (0.9 x the 0.8 of default, concrete,
/// tile and metal). Resting/rolling contact slows by a constant deceleration and air
/// drag. The impact and rolling values match native ent_text samples (2026-10-10:
/// lob landing 350 -> ~170 u/s, roll curb drop ~530 -> 335 u/s, street roll decay).
/// The body is a swept 4-unit box under sv_gravity 600.
/// Returns the strongest impact (normal) speed of this tick, 0 without an impact.
pub(super) fn frag_motion(
    projectile: &mut Projectile,
    physics: &Physics,
    dt: f32,
    npc: &dyn Fn(usize) -> bool,
) -> f32 {
    let speed = projectile.velocity.length();
    projectile.velocity *= (1. - FRAG_AIR_DRAG * speed * dt).max(0.);
    projectile.velocity.z -= 600. * dt;
    let mut remaining = dt;
    let mut rolling = false;
    let mut impact = 0f32;
    for _ in 0..4 {
        let end = projectile.position + projectile.velocity * remaining;
        let Some(hit) = physics.projectile_sweep(
            projectile.position,
            end,
            ProjectileHull::Box(Vec3::splat(4.)),
            &[],
        ) else {
            projectile.position = end;
            break;
        };
        let normal = hit.normal.normalize_or_zero();
        projectile.position = hit.position + normal * 0.03125;
        let into = projectile.velocity.dot(normal);
        if npc(hit.entity) {
            // COLLISION_GROUP_WEAPON passes through characters in VPhysics, so
            // VPhysicsUpdate's ray reflects off them: keep 0.2, reverse half the spin.
            // (Its 0.1 DMG_CRUSH "bonk" for NPC reactions belongs to step 14.)
            if into < 0. {
                projectile.velocity =
                    (projectile.velocity - 2. * into * normal) * GRENADE_RESTITUTION;
                projectile.angular_velocity *= -0.5;
            }
        } else if into < 0. {
            let tangent = projectile.velocity - into * normal;
            let tangent_speed = tangent.length();
            if -into < FRAG_RESTING_SPEED {
                // Resting contact: keep the tangential motion so gravity can carry the
                // body off edges and slopes; floors add the rolling resistance.
                rolling |= normal.z > 0.7;
                projectile.velocity = tangent;
            } else {
                impact = impact.max(-into);
                let friction = (FRAG_FRICTION * -into).min(tangent_speed);
                projectile.velocity = tangent * (1. - friction / tangent_speed.max(1e-6))
                    - into * normal * FRAG_ELASTICITY;
            }
        }
        remaining *= 1. - hit.fraction.clamp(0., 1.);
        if remaining <= 1e-6 {
            break;
        }
    }
    if rolling {
        let speed = projectile.velocity.length();
        projectile.velocity *= (1. - FRAG_ROLL_DECELERATION * dt / speed.max(1e-6)).max(0.);
    }
    if rolling || (impact > 0. && projectile.grounded) {
        projectile.grounded = true;
    } else if projectile.velocity.z.abs() > 60. {
        projectile.grounded = false;
    }
    if projectile.grounded {
        frag_roll(projectile, dt);
    } else {
        projectile.angles += projectile.angular_velocity * dt;
    }
    impact
}
/// w_grenade.phy's radius about its long (model z) axis, units.
const FRAG_ROLL_RADIUS: f32 = 1.8;
/// On a floor the swept frag lies on its side, long axis horizontal and across its
/// motion, and rolls about that axis by distance / radius (native frags roll along their
/// own axis after landing; the swept box has no rotational dynamics, so the free spin
/// is dropped here instead of turning the model about its origin into the floor).
fn frag_roll(projectile: &mut Projectile, dt: f32) {
    use glam::Quat;
    let current = crate::physics::angles(projectile.angles);
    let horizontal = Vec3::new(projectile.velocity.x, projectile.velocity.y, 0.);
    let speed = horizontal.length();
    // The roll axis: across the motion, else the current long axis laid flat.
    let mut axis = if speed > 1. {
        Vec3::new(-horizontal.y, horizontal.x, 0.) / speed
    } else {
        let long = current * Vec3::Z;
        Vec3::new(long.x, long.y, 0.).normalize_or(Vec3::Y)
    };
    let long = current * Vec3::Z;
    if long.dot(axis) < 0. {
        axis = -axis;
    }
    // Swing the long axis onto the roll axis by the shortest rotation, keeping the
    // grenade's own roll, then roll about it.
    let lay = Quat::from_rotation_arc(long.normalize_or(Vec3::Z), axis);
    let roll = Quat::from_axis_angle(axis, speed * dt / FRAG_ROLL_RADIUS);
    projectile.angles = super::quat_angles((roll * lay * current).normalize());
    projectile.angular_velocity = Vec3::ZERO;
}
/// CGrenadeFrag::VPhysicsUpdate on the rigid body: read back the body's motion, then
/// ray-cast this tick's travel against characters (the entities COLLISION_GROUP_WEAPON
/// skips) and reflect at GRENADE_COEFFICIENT_OF_RESTITUTION with -0.5 spin. Not done:
/// the startsolid "bounce backwards" case and the 0.1 DMG_CRUSH bonk (step 14).
pub(super) fn frag_vphysics_update(
    projectile: &mut Projectile,
    body: rapier3d::prelude::RigidBodyHandle,
    physics: &mut Physics,
    dt: f32,
    npc: &dyn Fn(usize) -> bool,
) {
    let Some(state) = physics.body_state(body) else {
        return;
    };
    projectile.position = state.position;
    projectile.velocity = state.velocity;
    projectile.angles = super::quat_angles(state.rotation);
    projectile.angular_velocity = state.local_angular_degrees;
    let end = state.position + state.velocity * dt;
    if let Some(hit) = physics.projectile_ray(state.position, end, &[]) {
        if npc(hit.entity) {
            let v = state.velocity;
            let reflected = (v - 2. * hit.normal * v.dot(hit.normal)) * GRENADE_RESTITUTION;
            let spin = state.local_angular_degrees * -0.5;
            physics.set_body_velocity(body, reflected, spin);
            projectile.velocity = reflected;
            projectile.angular_velocity = spin;
        }
    }
}
