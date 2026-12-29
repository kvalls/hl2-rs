//! Steering and contact for npc_launcher missiles.
use super::{Homing, Projectile, ProjectileKind};
use crate::{entities::Scene, physics::Physics, sounds::channels};
use glam::Vec3;
use modkit_core::World;

/// One path-missile tick (CGrenadePathfollower::AimThink at our tick rate):
/// steer at the fly speed toward the current corner (300-unit advance
/// tolerance); past the last corner the missile falls under gravity.
fn steer_path(projectile: &mut Projectile, dt: f32) {
    while projectile
        .path
        .first()
        .is_some_and(|c| projectile.position.distance(*c) < crate::launchers::PATH_TOLERANCE)
    {
        projectile.path.remove(0);
    }
    if let Some(corner) = projectile.path.first().copied() {
        let to = corner - projectile.position;
        if let Some(dir) = to.try_normalize() {
            projectile.velocity = dir * projectile.fly_speed.max(1.);
        }
    } else {
        projectile.velocity.z -= 600. * dt;
    }
}

/// The 1 s fly-sound re-emission both missile kinds share (next_think gate).
fn fly_sound_tick(projectile: &mut Projectile, scene: &mut Scene) {
    if scene.time >= projectile.next_think {
        projectile.next_think = scene.time + 1.0;
        if let Some(sound) = &projectile.fly_sound {
            scene.sounds.push(crate::sounds::SoundRequest {
                origin: Some(projectile.position),
                channel: channels::raw(sound, channels::BODY),
                emitter: Some(crate::sounds::projectile_emitter(projectile.id)),
                ..sound.clone().into()
            });
        }
    }
}

/// The player hull is outside the projectile query groups. Resolve the
/// earliest touch, including a missile that crosses the hull in one tick.
pub(super) fn tick(
    projectile: &mut Projectile,
    world: &World,
    scene: &mut Scene,
    physics: &Physics,
    (feet, ducked): (Vec3, bool),
    dt: f32,
) -> Option<Vec3> {
    fly_sound_tick(projectile, scene);
    if projectile.kind == ProjectileKind::PathMissile {
        steer_path(projectile, dt);
    } else {
        steer_homer(projectile, world, scene, physics, feet, ducked, dt);
    }
    projectile.angles = crate::weapon_crossbow::velocity_angles(projectile.velocity);
    let start = projectile.position;
    let end = start + projectile.velocity * dt;
    // Both missile types use a point hull. Stop the player test at the
    // first solid so a target behind a wall cannot receive the touch.
    let hit = physics.launcher_trace(start, end);
    let limit = start.lerp(end, hit.fraction);
    if !scene.player_dead && !scene.player_noclip {
        let trace = modkit_core::trace_box(
            start,
            limit,
            Vec3::ZERO,
            Vec3::ZERO,
            super::detonation::player_bounds(feet, ducked),
        );
        let fraction = if trace.start_solid {
            0.
        } else {
            trace.fraction
        };
        if fraction < 1. {
            projectile.position = start.lerp(limit, fraction);
            return Some(if trace.start_solid {
                -projectile.velocity.normalize_or_zero()
            } else {
                trace.normal
            });
        }
    }
    projectile.position = limit;
    (hit.fraction < 1.).then_some(hit.normal)
}

/// The homing strength/speed envelope at missile age `age` (SDK AimThink
/// delay/ramp-up/sustain/ramp-down phases).
fn homing_envelope(h: &Homing, age: f32) -> (f32, f32) {
    let ramp_up_start = h.delay;
    let sustain_start = ramp_up_start + h.ramp_up;
    let ramp_down_start = sustain_start + h.duration;
    let end = ramp_down_start + h.ramp_down;
    if age < ramp_up_start {
        (0., 0.)
    } else if age < sustain_start {
        let strength = h.strength * (age - ramp_up_start) / h.ramp_up.max(1e-4);
        (strength, strength * h.speed)
    } else if age < ramp_down_start {
        (h.strength, h.speed)
    } else if age < end {
        (
            h.strength * (1. - (age - ramp_down_start) / h.ramp_down.max(1e-4)),
            h.speed,
        )
    } else {
        (0., 0.)
    }
}

/// One homer tick (CGrenadeHomer::AimThink at our tick rate): envelope
/// steering toward the target eye (with the 50-unit obstacle bounce),
/// spin impulse and gravity before the shared sweep.
fn steer_homer(
    projectile: &mut Projectile,
    world: &World,
    scene: &mut Scene,
    physics: &Physics,
    player_feet: Vec3,
    player_ducked: bool,
    dt: f32,
) {
    if let Some(h) = projectile.homing {
        if let Some(target) = projectile.target {
            let target_pos = if target == usize::MAX {
                player_feet + Vec3::Z * if player_ducked { 28. } else { 64. }
            } else {
                match scene.states.get(target) {
                    Some(state) => {
                        state.origin
                            + Vec3::Z * crate::ai_hull::eye_height(world.entities[target].class())
                    }
                    None => projectile.position,
                }
            };
            let to_target = target_pos - projectile.position;
            let dist = to_target.length();
            let mut dir = to_target.normalize_or_zero();
            // Primitive obstacle avoidance beyond 200 units (AimThink).
            if dist > 200. {
                if let Some(travel) = projectile.velocity.try_normalize() {
                    if let Some(hit) = physics.bullet_ray(projectile.position, travel, 50., &[]) {
                        let dot = travel.dot(hit.normal);
                        let mut bounce = -dot * hit.normal;
                        bounce.z = 0.;
                        if let Some(b) = bounce.try_normalize() {
                            dir = (dir + b).normalize_or_zero();
                        }
                    }
                }
            }
            let age = (scene.time - h.launched_at).max(0.) as f32;
            let (strength, target_speed) = homing_envelope(&h, age);
            if strength > 0. {
                let cur_dir = projectile.velocity.normalize_or_zero();
                let cur_speed = projectile.velocity.length();
                let blended = (dir * strength + cur_dir * (1. - strength)).normalize_or_zero();
                projectile.velocity = blended * target_speed.max(cur_speed);
            }
        }
        if h.spin_magnitude > 0. {
            let phase = h.spin_speed * scene.time as f32 + h.spin_offset;
            projectile.velocity.x += h.spin_magnitude * phase.sin();
            projectile.velocity.y += h.spin_magnitude * phase.cos();
            projectile.velocity.z -= h.spin_magnitude * phase.cos();
        }
    }
    projectile.velocity.z -= projectile.gravity * 600. * dt;
}
