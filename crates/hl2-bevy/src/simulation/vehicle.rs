//! The player in a vehicle of the map: his own move stops, his eye is the seat's and his mouse
//! turns the view within the vehicle's limits (Source SDK CBasePlayer::GetInVehicle, VehicleMove
//! and GetVehicleView). A scene's seat carries him along; his movement keys drive an airboat.
mod drive;

use super::Simulation;
use crate::gameplay::Gameplay;
use glam::{Vec2, Vec3};
use hl2_simulation::{
    entities::vehicles::{Passenger, Ride},
    view_control::View,
};

pub(super) use drive::keys;

#[derive(Default)]
pub(crate) struct Seat {
    /// A scene's seat has a view of its own, which may lean.
    pub(super) view: Option<View>,
    /// The vehicle's own field of view, when it is wider than the player's.
    pub(super) fov: Option<f32>,
    /// `yaw` and `pitch` as this tick left them: the player's own turn is the change since.
    facing: (f32, f32),
}

/// What he sees from a scene's seat. It does not hold him as a camera does: he looks round and
/// gets out (`Simulation::held`); `Simulation::frozen` keeps his keys from moving him.
pub(super) fn scene_view(eye: Vec3, angles: Vec3) -> View {
    View {
        origin: eye,
        pitch: angles.x,
        yaw: angles.y,
        roll: angles.z,
        freeze_player: false,
    }
}

impl Simulation {
    /// The player's tick in a vehicle; false while he is in none and moves himself.
    pub(super) fn ride_vehicle(&mut self, game: &mut Gameplay) -> bool {
        if game.scene.vehicles.takes_player() {
            return self.drive(game);
        }
        let before = self.vehicle.take();
        let (yaw, pitch) = (before.as_ref()).map_or((self.yaw, self.pitch), |seat| seat.facing);
        let turned = Vec2::new(pitch - self.pitch, self.yaw - yaw).map(f32::to_degrees);
        let roll = before
            .as_ref()
            .and_then(|seat| seat.view)
            .map_or(0., |view| view.roll);
        let passenger = Passenger {
            eye: self.eye,
            angles: Vec3::new(-pitch.to_degrees(), yaw.to_degrees(), roll),
            turned,
            default_fov: self.fov,
            dead: self.player.dead,
        };
        let Some(ride) = (game.scene).ride_seat(&game.world, &self.physics, passenger) else {
            return false;
        };
        self.player.velocity = Vec3::ZERO;
        self.player.grounded = false;
        self.player.landed = None;
        let (Ride::Seated { angles, .. } | Ride::Left { angles, .. }) = ride;
        self.yaw = angles.y.to_radians();
        self.pitch = (-angles.x).to_radians().clamp(-1.55, 1.55);
        match ride {
            Ride::Left { feet, .. } => {
                self.player.feet = feet;
                self.eye = self.player.eye();
            }
            Ride::Seated { eye, angles, fov } => {
                if before.is_none() {
                    self.settle_in(game);
                }
                self.set_eye(eye);
                self.vehicle = Some(Seat {
                    view: Some(scene_view(eye, angles)),
                    fov,
                    facing: (self.yaw, self.pitch),
                });
            }
        }
        self.player.water = 0;
        game.body_rests(&self.player);
        // Hits hurt him here too, but neither they nor the map's triggers move him.
        game.player_impulse = Vec3::ZERO;
        game.scene.trains.teleport = None;
        super::commentary::player_hurt(self, game);
        true
    }

    /// He stands up, lets go of a ladder and drops what he carries.
    fn settle_in(&mut self, game: &mut Gameplay) {
        self.player.crouched = false;
        self.player.eye_height = 64.;
        game.scene.trains.player_ladders.cancel();
        let Gameplay {
            inventory,
            weapons,
            world,
            scene,
            ..
        } = game;
        inventory.force_drop(weapons, world, scene, &mut self.physics);
    }
}
