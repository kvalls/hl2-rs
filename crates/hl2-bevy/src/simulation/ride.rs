//! The local player moved by map entities before its own move: a point_teleport, and a
//! func_tracktrain it stands on or that moved into it (SDK CPhysicsPushedEntities: a player on
//! a pusher or on what hangs on it, or one CPushBlockerEnum::IntersectsPushers finds inside its
//! new pose, moves with it, and FinishRotPushedEntity turns its view by the pusher's yaw), or a door
//! that pushed it aside. The scene
//! also learns whether the player is off the ground (UTIL_ScreenShake skips such a player).
//! Then that move itself, unless a barnacle or a ladder has the player.

use super::Simulation;
use crate::gameplay::Gameplay;
use glam::Vec3;
use modkit_core::movement::{HULL_MINS, Input, TICK};

/// What trigger_push pushed this tick.
pub(super) fn move_bodies(sim: &mut Simulation, game: &mut Gameplay) {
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

/// Moves the player for one tick; returns the feet after what carried them (a train or lift) and
/// before their own move, the ladder's or the tongue's that holds them.
pub(super) fn step(
    sim: &mut Simulation,
    mut input: Input,
    mut game: Option<&mut Gameplay>,
) -> Vec3 {
    let _span = hl2_simulation::profile_span!("player_move");
    let feet = sim.player.feet;
    let depth = sim.player.water;
    input.pitch = sim.pitch;
    if let Some(game) = game.as_deref_mut() {
        apply(sim, game);
        // A script's keys are a person's as soon as there is a suit to decide.
        let keys = !sim.scripted() || sim.route.is_some() || game.inventory.suit;
        input = game.before_move(input, &sim.player, &sim.physics, keys);
        game.scene.player_mods.mask(&mut input);
    }
    let carried = sim.player.feet;
    sim.physics.carry_player_shadow(carried - feet);
    let before = sim.player.velocity;
    own_move(sim, input, game.as_deref_mut());
    if let Some(game) = game {
        game.after_move(depth, before, &sim.player);
    }
    carried
}

fn own_move(sim: &mut Simulation, mut input: Input, game: Option<&mut Gameplay>) {
    let mut dt = TICK;
    if let Some(game) = game {
        // player_speedmod: CGameMovement scales the frame time by the lagged movement value.
        dt *= game.scene.player_mods.time_scale();
        let (player, physics) = (&mut sim.player, &sim.physics);
        if let Some(by) = game.ai.barnacle_hold() {
            game.scene.trains.player_ladders.cancel();
            player.carried(by, physics, dt);
            return;
        }
        if (game.scene).climb_ladder(player, physics, &input, sim.pitch) {
            return;
        }
        input.leash = game.scene.leash(player.feet);
    }
    sim.player.step(input, &sim.physics, dt);
}

fn apply(sim: &mut Simulation, game: &mut Gameplay) {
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
    let (mins, maxs) = (HULL_MINS, sim.player.hull_maxs());
    for push in pushes {
        let ground = sim
            .physics
            .ground_ray(sim.player.feet + Vec3::Z * 2., Vec3::NEG_Z, 8.)
            .filter(|_| sim.player.grounded);
        let feet = sim.player.feet;
        let standing = ground.is_some_and(|hit| hit.entity == push.entity)
            || sim.player.grounded
                && (game.scene).stands_on(&sim.physics, (None, feet, maxs.x), push.entity);
        let taken = || {
            let physics = &sim.physics;
            physics.hull_overlaps_entity(feet, mins, maxs, push.entity)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// d1_trainstation_05: rings that are not solid turn around whoever rides the lift, which
    /// presses on with a point of damage a tick where something stops it.
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_teleporter_lift_takes_the_player_up_unhurt() {
        let root = source_assets::install::discover().unwrap();
        let mut map = crate::assets::load(&root, "hl2", "d1_trainstation_05").unwrap();
        let eye = Vec3::new(-7186.7, -1167.3, 71.);
        let mut sim = Simulation::new(&Default::default(), eye, 0., 0., false, vec![]);
        sim.physics = map.physics.take().unwrap();
        sim.transition = false;
        let game = &mut map.gameplay;
        (0..60).for_each(|_| sim.step(Some(game), None));
        let start = sim.player.feet.z;
        (game.scene).send_named("kleiner_teleport_lift_1", "Close", "", 0.);
        (0..190).for_each(|_| sim.step(Some(game), None));
        assert!(sim.player.feet.z > start + 80., "{}", sim.player.feet);
        assert_eq!(game.inventory.health, 100.);
    }
}
