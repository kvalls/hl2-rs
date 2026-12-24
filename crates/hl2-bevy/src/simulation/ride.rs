//! The local player moved by map entities before its own move: a point_teleport, and a
//! func_tracktrain it stands on or that moved into it (SDK CPhysicsPushedEntities: a player on
//! a pusher, or one CPushBlockerEnum::IntersectsPushers finds inside the pusher's new pose,
//! moves with it, and FinishRotPushedEntity turns its view by the pusher's yaw), or a door
//! that pushed it aside. The scene
//! also learns whether the player is off the ground (UTIL_ScreenShake skips such a player).

use super::Simulation;
use crate::gameplay::Gameplay;
use glam::Vec3;

/// The physics props that trigger_teleport and trigger_push moved this tick.
pub(super) fn move_bodies(sim: &mut Simulation, game: &mut Gameplay) {
    for bt in game.scene.trains.body_teleports.drain(..) {
        sim.physics.teleport_body(
            bt.id,
            bt.origin,
            bt.angles.map(hl2_simulation::physics::angles),
        );
    }
    for bp in game.scene.trains.body_impulses.drain(..) {
        let dv = if bp.impulse {
            bp.velocity
        } else {
            let mass = sim.physics.entity_mass(bp.id).unwrap_or(100.).max(1.);
            bp.velocity * (100. * modkit_core::movement::TICK / mass)
        };
        sim.physics.add_entity_velocity(bp.id, dv, Vec3::ZERO);
    }
}

pub(super) fn apply(sim: &mut Simulation, game: &mut Gameplay) {
    game.scene.shakes.player_airborne = !sim.player.grounded;
    sim.player.base_velocity = Vec3::ZERO;
    if let Some(g) = game.scene.trains.player_gravity.take() {
        sim.player.gravity_scale = g;
    }
    move_bodies(sim, game);
    let teleport = game.scene.trains.teleport.take();
    let teleported = teleport.is_some();
    if let Some(teleport) = teleport {
        game.scene.trains.player_ladders.cancel();
        sim.player.grounded = false;
        // CBasePlayer::Teleport with angles snaps the view; the velocity stays.
        sim.player.feet = teleport.feet;
        sim.eye = sim.player.eye();
        sim.physics.remove_player_shadow();
        if let Some(angles) = teleport.angles {
            sim.pitch = (-angles.x).to_radians().clamp(-1.53, 1.53);
            sim.yaw = angles.y.to_radians();
        }
    }
    let pushed = game.scene.pushers.player.take();
    if sim.player.dead {
        return;
    }
    if let Some(push) = pushed.filter(|_| !teleported) {
        sim.player.feet += push.moved;
        sim.eye = sim.player.eye();
        sim.yaw += push.yaw.to_radians();
    }
    let push_impulse = game.scene.trains.player_push_impulse;
    if push_impulse != Vec3::ZERO {
        sim.player.velocity += push_impulse;
        if push_impulse.z > 0. {
            sim.player.grounded = false;
        }
    }
    let push_base = game.scene.trains.player_push_base;
    if push_base != Vec3::ZERO {
        let on_ladder = game.scene.trains.player_ladders.climbing();
        if !on_ladder || game.scene.trains.player_push_ladder {
            if on_ladder {
                game.scene.trains.player_ladders.cancel();
            }
            if push_base.z > 0. && sim.player.grounded {
                sim.player.grounded = false;
                sim.player.feet.z += 1.;
            }
            sim.player.base_velocity = push_base;
        }
    }
    let time = game.scene.time;
    let pushes = game.scene.trains.pushes.iter().filter(|p| p.time == time);
    let height = if sim.player.crouched { 36. } else { 72. };
    let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., height));
    for push in pushes {
        let ground = sim
            .physics
            .ground_ray(sim.player.feet + Vec3::Z * 2., Vec3::NEG_Z, 8.)
            .filter(|_| sim.player.grounded);
        let standing = ground.is_some_and(|hit| hit.entity == push.entity);
        if !standing
            && !sim
                .physics
                .hull_overlaps_entity(sim.player.feet, mins, maxs, push.entity)
        {
            continue;
        }
        let (feet, yaw) = push.carry(sim.player.feet);
        sim.player.feet = feet;
        sim.eye = sim.player.eye();
        sim.yaw += yaw.to_radians();
    }
}
