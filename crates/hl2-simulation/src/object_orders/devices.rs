//! What the map tells its physics devices (constraints, motors, thrusters, sensors) and hears of
//! them after they carried out its orders.

use crate::entities::Scene;
use crate::physics::{constraints, drives, sensors, Physics};
use crate::sounds::SoundRequest;
use modkit_core::World;

/// An input of a device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Constraint(constraints::Input),
    Drive(drives::Input),
    Sensor(sensors::Input),
}

impl Physics {
    pub(super) fn device_input(&mut self, world: &World, id: usize, input: Input, now: f64) {
        match input {
            Input::Constraint(input) => self.constraint_input(world, id, input),
            Input::Drive(input) => self.drive_input(world, id, input),
            Input::Sensor(input) => self.sensor_input(id, input, now),
        }
    }
}

impl Scene {
    /// CPhysConstraint::OnBreak (`breaksound`, the output OnBreak, and the constraint is gone), the
    /// outputs of the sensors, and the devices whose entities came or went.
    pub(super) fn hear_devices(&mut self, world: &World, physics: &mut Physics) {
        for (id, at) in physics.take_broken() {
            let sound = (world.entities.get(id)).and_then(|e| e.get("breaksound"));
            if let Some(sound) = sound.map(str::trim).filter(|s| !s.is_empty()) {
                self.sounds.push(SoundRequest {
                    origin: Some(at),
                    ..sound.into()
                });
            }
            self.fire(id, "OnBreak", id);
            if let Some(state) = self.states.get_mut(id) {
                state.killed = true;
            }
        }
        for reading in physics.sense(self.time) {
            match reading.value {
                Some(value) => self.fire_value(reading.id, reading.output, value, reading.id),
                None => self.fire(reading.id, reading.output, reading.id),
            }
        }
        let gone = |id: usize| self.states.get(id).is_none_or(|state| state.killed);
        physics.follow_devices(world, gone, |id| self.template_pending(id));
    }
}
