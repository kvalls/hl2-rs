//! The local player moved by map entities before its own move: a point_teleport, and a
//! func_tracktrain it stands on or that moved into it (SDK CPhysicsPushedEntities: a player on
//! a pusher or on what hangs on it, or one CPushBlockerEnum::IntersectsPushers finds inside its new pose,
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
    let depth = sim.player.water;
    input.pitch = sim.pitch;
    if let Some(game) = game.as_deref_mut() {
        apply(sim, game);
        let keys = !sim.scripted() || sim.route.is_some();
        input = game.before_move(input, &sim.player, &sim.physics, keys);
    }
    let carried = sim.player.feet;
    sim.physics.carry_player_shadow(carried - feet);
    own_move(sim, input, game.as_deref_mut());
    if let Some(game) = game {
        (game.body.wet).after_move(depth, &sim.player, &mut game.scene.sounds);
    }
    carried
}

fn own_move(sim: &mut Simulation, mut input: Input, game: Option<&mut Gameplay>) {
    if let Some(game) = game {
        let (player, physics) = (&mut sim.player, &sim.physics);
        if let Some(by) = game.ai.barnacle_hold() {
            game.scene.trains.player_ladders.cancel();
            player.carried(by, physics, TICK);
            return;
        }
        if (game.scene).climb_ladder(player, physics, &input, sim.pitch) {
            return;
        }
        input.leash = game.scene.leash(player.feet);
    }
    sim.player.step(input, &sim.physics, TICK);
}

/// What this tick's trigger_pushes do; on a ladder only those that take the player off it.
fn push_player(sim: &mut Simulation, game: &mut Gameplay) {
    let trains = &mut game.scene.trains;
    let push = trains.player_push;
    let holds = trains.player_ladders.climbing() && !push.ladder;
    let base = if holds { Vec3::ZERO } else { push.base };
    if base != Vec3::ZERO {
        trains.player_ladders.cancel();
    }
    sim.player.velocity += push.impulse;
    sim.player.grounded &= push.impulse.z <= 0.;
    sim.player.set_base_velocity(base, TICK);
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
    push_player(sim, game);
    let time = game.scene.time;
    let trains = &game.scene.trains;
    let pushes = (trains.pushes.iter().map(|push| (push, true)))
        .chain(trains.lifts.iter().map(|push| (push, false)))
        .filter(|(push, _)| push.time == time);
    let (mins, maxs) = (HULL_MINS, sim.player.hull_maxs());
    for (push, train) in pushes {
        let ground = sim
            .physics
            .ground_ray(sim.player.feet + Vec3::Z * 2., Vec3::NEG_Z, 8.)
            .filter(|_| sim.player.grounded);
        let feet = sim.player.feet;
        let standing = ground.is_some_and(|hit| hit.entity == push.entity)
            || sim.player.grounded
                && (game.scene).stands_on(&sim.physics, (None, feet, maxs.x), push.entity);
        // Only a train takes along whom it runs into: a door that comes down on somebody is
        // another matter.
        let taken = || {
            train
                && sim
                    .physics
                    .hull_overlaps_entity(feet, mins, maxs, push.entity)
        };
        if !standing && !taken() {
            continue;
        }
        let (feet, yaw) = push.carry(sim.player.feet);
        sim.player.feet = feet;
        sim.eye = sim.player.eye();
        sim.yaw += yaw.to_radians();
    }
}
