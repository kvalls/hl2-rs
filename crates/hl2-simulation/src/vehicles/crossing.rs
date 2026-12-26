//! A vehicle that takes the player into the next map. Source moves the entity itself over; here
//! the next map's own airboat takes its place, which each of the canals' maps has for a new
//! game started there.

use glam::Vec3;

use super::{airboat, airboat::gun::Gun, seat::Seat, Vehicles};
use super::{airboat::looks, airboat::looks::Looks, airboat::Boat, airboat::Motion, ride::Riding};
use crate::{entities::Scene, physics::Physics};
use modkit_core::World;

/// The vehicle as it left the last map, at its place in the next one.
pub struct Crossing {
    motion: Motion,
    seat: Seat,
    boat: Boat,
    looks: Looks,
    gun: Gun,
    riding: Riding,
}

impl Scene {
    /// The vehicle the player is in, moved by what lies between the two maps' landmarks.
    pub fn vehicle_crossing(&self, physics: &Physics, shift: Vec3) -> Option<Crossing> {
        let riding = self.vehicles.ride?;
        let vehicle = self.vehicles.all.get(&riding.vehicle)?;
        let (mut motion, _) = physics.vehicle_motion(riding.vehicle)?;
        motion.origin += shift;
        motion.center += shift;
        Some(Crossing {
            motion,
            seat: vehicle.seat.clone(),
            boat: vehicle.boat.clone(),
            looks: vehicle.looks,
            gun: vehicle.gun.clone(),
            riding,
        })
    }

    /// Lets the crossing arrive on the player's first tick.
    pub fn bring_vehicle(&mut self, crossing: Option<Crossing>) {
        self.vehicles.arriving = crossing;
    }

    /// Puts the player's vehicle in the place of the map's own. A map without one leaves him on
    /// his feet.
    pub(super) fn arrive(
        &mut self,
        world: &World,
        physics: &mut Physics,
        vehicles: &mut Vehicles,
        crossing: Crossing,
    ) {
        let Some((&id, vehicle)) = vehicles.all.iter_mut().next() else {
            return;
        };
        self.bring_template_child(id);
        let motion = crossing.motion;
        physics.set_entity(id, motion.origin, motion.rotation, true);
        vehicle.ready = physics.set_up_vehicle(id, &vehicle.script.params.body, airboat::GRAVITY);
        physics.place_vehicle(id, &motion);
        let state = &mut self.states[id];
        (state.origin, state.rotation) = (motion.origin, motion.rotation);
        (vehicle.seat, vehicle.boat) = (crossing.seat, crossing.boat);
        (vehicle.looks, vehicle.gun) = (crossing.looks, crossing.gun);
        vehicle.spared_until = self.time + super::crash::SPARED;
        self.set_bodygroup(world, id, looks::GUN, i32::from(vehicle.gun.mounted));
        let (propeller, blur) = vehicle.looks.propeller();
        self.set_bodygroup(world, id, looks::PROPELLER, i32::from(propeller));
        self.set_bodygroup(world, id, looks::BLUR, i32::from(blur));
        vehicles.ride = Some(crossing.riding.across(id));
    }
}
