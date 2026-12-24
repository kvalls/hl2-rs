//! The local player moved by map entities before its own move: a point_teleport, and a
//! func_tracktrain it stands on or that moved into it (SDK CPhysicsPushedEntities: a player on
//! a pusher, or one CPushBlockerEnum::IntersectsPushers finds inside the pusher's new pose,
//! moves with it, and FinishRotPushedEntity turns its view by the pusher's yaw). The scene
//! also learns whether the player is off the ground (UTIL_ScreenShake skips such a player).
//! Then that move itself, unless a barnacle or a ladder has the player.

use super::Simulation;
use crate::gameplay::Gameplay;
use glam::Vec3;
use modkit_core::movement::{HULL_MINS, Input, TICK};

/// Moves the player for one tick; returns the feet after what carried them (a train or lift) and
/// before their own move, the ladder's or the tongue's that holds them.
pub(super) fn step(
    sim: &mut Simulation,
    mut input: Input,
    mut game: Option<&mut Gameplay>,
) -> Vec3 {
    let feet = sim.player.feet;
    if let Some(game) = game.as_deref_mut() {
        apply(sim, game);
    }
    let carried = sim.player.feet;
    sim.physics.carry_player_shadow(carried - feet);
    if let Some(game) = game {
        let (player, physics) = (&mut sim.player, &sim.physics);
        if let Some(by) = game.ai.barnacle_hold() {
            game.scene.trains.player_ladders.cancel();
            player.carried(by, physics, TICK);
            return carried;
        }
        if (game.scene).climb_ladder(player, physics, &input, sim.pitch) {
            return carried;
        }
        input.leash = game.scene.leash(player.feet);
    }
    sim.player.step(input, &sim.physics, TICK);
    carried
}

fn apply(sim: &mut Simulation, game: &mut Gameplay) {
    game.scene.shakes.player_airborne = !sim.player.grounded;
    if let Some(teleport) = game.scene.trains.teleport.take() {
        // CBasePlayer::Teleport with angles snaps the view; the velocity stays.
        game.scene.trains.player_ladders.cancel();
        sim.player.feet = teleport.feet;
        sim.eye = sim.player.eye();
        if let Some(angles) = teleport.angles {
            sim.pitch = (-angles.x).to_radians().clamp(-1.53, 1.53);
            sim.yaw = angles.y.to_radians();
        }
    }
    if sim.player.dead {
        return;
    }
    let time = game.scene.time;
    let pushes = game.scene.trains.pushes.iter().filter(|p| p.time == time);
    let (mins, maxs) = (HULL_MINS, sim.player.hull_maxs());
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
