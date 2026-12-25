//! The helicopters of a map with what they fly by: its path_tracks and the volumes to avoid.

use super::super::base_helicopter::{avoid_spheres, AvoidSphere};
use super::super::track_pather::Paths;
use super::Helicopter;
use modkit_core::animation::Rig;
use modkit_core::World;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Fleet {
    pub machines: BTreeMap<usize, Helicopter>,
    pub paths: Paths,
    pub spheres: Vec<AvoidSphere>,
    /// How many of the world's entities it has looked at: more come at runtime.
    known: usize,
}

impl Fleet {
    /// Takes in the world's helicopters it does not know yet; true when there were any.
    pub fn scan(&mut self, world: &World) -> bool {
        let all = &world.entities;
        if self.known >= all.len() {
            return false;
        }
        let new = all.iter().enumerate().skip(self.known);
        let found: Vec<_> = new
            .filter_map(|(id, e)| Some((id, Helicopter::for_entity(id, e)?)))
            .collect();
        if self.known == 0 && !found.is_empty() || self.machines.is_empty() && !found.is_empty() {
            self.paths = Paths::new(world);
            self.spheres = avoid_spheres(world);
        }
        self.known = all.len();
        let any = !found.is_empty();
        self.machines.extend(found);
        any
    }

    /// Writes a helicopter's rudder over its model's normalized pose parameters.
    pub fn pose(&self, id: usize, rig: &Rig, params: &mut [f32]) {
        let Some(machine) = self.machines.get(&id) else {
            return;
        };
        if let Some(i) = rig.pose_parameter("rudder") {
            params[i] = rig.pose_parameters[i].normalize(machine.rudder());
        }
    }

    /// What `pose` depends on.
    pub fn pose_value(&self, id: usize) -> Option<f32> {
        self.machines.get(&id).map(Helicopter::rudder)
    }
}
