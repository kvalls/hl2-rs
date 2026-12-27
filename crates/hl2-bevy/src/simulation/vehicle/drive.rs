//! The airboat: the player's keys, his tick in it, and who hears it come.

use glam::Vec3;
use hl2_simulation::{
    ai::senses::sound,
    footsteps,
    vehicles::{
        airboat::Keys,
        ride::{Passenger, Ride},
    },
};
use modkit_core::movement::Input;

use super::{super::commentary, Seat, Simulation};
use crate::gameplay::Gameplay;

/// The movement keys, for the driver's step of this tick.
pub(in crate::simulation) fn keys(sim: &Simulation, game: &mut Gameplay) {
    let held = |key: bool| key && !sim.frozen() && !sim.player.dead;
    game.scene.vehicles.keys = Keys {
        forward: held(sim.input.forward > 0.),
        back: held(sim.input.forward < 0.),
        left: held(sim.input.side < 0.),
        right: held(sim.input.side > 0.),
        fire: held(game.attack_held()),
    };
}

/// NPCs hear him drive and get out of the way of what comes at them (`ProcessMovement`,
/// `CreateDangerSounds`). A sound lasts longer than the ticks between two of them.
fn warn(sim: &Simulation, game: &mut Gameplay) {
    if !sim.host_tick.is_multiple_of(6) {
        return;
    }
    let (now, vehicles) = (game.scene.time, &game.scene.vehicles);
    if vehicles.driven().is_some_and(|(_, v)| v.throttle() > 0.) {
        let feet = sim.player.feet;
        game.ai.insert_sound(sound::PLAYER, feet, 3500., 0.1, now);
    }
    if let Some((spot, radius)) = vehicles.danger(&sim.physics) {
        game.ai.insert_sound(sound::DANGER, spot, radius, 0.25, now);
    }
}

impl Simulation {
    /// The player's tick in an airboat; false while he is in none and moves himself.
    pub(super) fn drive(&mut self, game: &mut Gameplay) -> bool {
        let sim = self;
        // Where the last tick left the view: the player's own turn is the change since.
        let before = sim.vehicle.take();
        let (yaw, pitch) = before.map_or((sim.yaw, sim.pitch), |seat| seat.facing);
        let passenger = Passenger {
            eye: sim.eye,
            angles: Vec3::new(-pitch.to_degrees(), yaw.to_degrees(), 0.),
            turned: (
                (pitch - sim.pitch).to_degrees(),
                (sim.yaw - yaw).to_degrees(),
            ),
            dead: sim.player.dead,
        };
        let world = game.world.clone();
        let Some(ride) = game.scene.ride(&world, &mut sim.physics, passenger) else {
            return false;
        };
        let player = &mut sim.player;
        (player.grounded, player.crouched, player.landed) = (false, false, None);
        player.water = 0;
        let (Ride::Seated { angles, .. } | Ride::Left { angles, .. }) = ride;
        sim.yaw = angles.y.to_radians();
        sim.pitch = (-angles.x).to_radians().clamp(-1.55, 1.55);
        match ride {
            Ride::Left { feet, .. } => {
                (player.feet, player.eye_height) = (feet, 64.);
                player.velocity = Vec3::ZERO;
                sim.eye = player.eye();
            }
            Ride::Seated { feet, eye, .. } => {
                (player.feet, player.eye_height) = (feet, eye.z - feet.z);
                sim.eye = eye;
                // NPCs lead him by the speed of what he sits in (GetSmoothedVelocity).
                let driven = game.scene.vehicles.driven().map(|(id, _)| id);
                let motion = driven.and_then(|id| sim.physics.vehicle_motion(id));
                player.velocity = motion.map_or(Vec3::ZERO, |(motion, _)| motion.velocity);
                sim.vehicle = Some(Seat {
                    view: None,
                    fov: None,
                    facing: (sim.yaw, sim.pitch),
                });
                warn(sim, game);
            }
        }
        game.show_vehicle_shots(&sim.physics);
        sim.physics.remove_player_shadow();
        // Hits hurt him here too, but neither they nor the map's triggers move him.
        game.player_impulse = Vec3::ZERO;
        game.scene.trains.teleport = None;
        game.scene.trains.player_ladders.cancel();
        game.before_move(Input::default(), &sim.player, &sim.physics, false);
        let still = footsteps::State {
            velocity: Vec3::ZERO,
            grounded: false,
            crouched: false,
            on_ladder: false,
            water: 0,
            noclip: true,
        };
        let feet = sim.player.feet;
        commentary::finish_ground_step(sim, game, still, feet);
        true
    }
}
