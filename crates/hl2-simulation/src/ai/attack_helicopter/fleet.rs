//! The helicopters of a map with what they fly by: its path_tracks and the volumes to avoid.

use super::super::base_helicopter::{avoid_boxes, avoid_spheres, brush_boxes};
use super::super::base_helicopter::{AvoidBox, AvoidSphere};
use super::super::track_pather::Paths;
use super::damage::Blow;
use super::Helicopter;
use crate::entities::NpcDamage;
use glam::Vec3;
use modkit_core::animation::Rig;
use modkit_core::World;
use std::collections::BTreeMap;

/// A bomb that leaves a bay (`projectiles::chopper_bomb` flies it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub chopper: usize,
    pub from: Vec3,
    pub velocity: Vec3,
    pub mega: bool,
    pub contact: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Fleet {
    pub machines: BTreeMap<usize, Helicopter>,
    pub paths: Paths,
    pub spheres: Vec<AvoidSphere>,
    pub boxes: Vec<AvoidBox>,
    /// Where they drop nothing (npc_heli_nobomb).
    pub no_bomb: Vec<(Vec3, Vec3)>,
    /// What the map told them since their last tick: (helicopter, input, parameter).
    pub inputs: Vec<(usize, String, String)>,
    /// The bombs of this tick, for the projectiles.
    pub dropped: Vec<Drop>,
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
        if self.machines.is_empty() && !found.is_empty() {
            self.paths = Paths::new(world);
            self.spheres = avoid_spheres(world);
            self.boxes = avoid_boxes(world);
            let boxes = brush_boxes(world, "npc_heli_nobomb").into_iter();
            self.no_bomb = boxes.map(|(_, bounds)| bounds).collect();
        }
        self.known = all.len();
        let any = !found.is_empty();
        self.machines.extend(found);
        any
    }

    /// What the map told one of them, in order.
    pub fn take_inputs(&mut self, id: usize) -> Vec<(String, String)> {
        let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.inputs)
            .into_iter()
            .partition(|(to, ..)| *to == id);
        self.inputs = others;
        let mine = mine.into_iter();
        mine.map(|(_, input, parameter)| (input, parameter))
            .collect()
    }

    /// Whether a shooter's bullets pass the player by now.
    pub fn spares_player(&self, shooter: usize) -> bool {
        let machine = self.machines.get(&shooter);
        machine.is_some_and(Helicopter::spares_player)
    }

    /// Whether a helicopter takes nothing of a hit (`Helicopter::refuses`).
    pub fn refuses(&self, id: usize, by: Blow) -> bool {
        let machine = self.machines.get(&id);
        machine.is_some_and(|machine| machine.refuses(id, by))
    }

    pub fn struck(&mut self, report: &NpcDamage) {
        if let Some(machine) = self.machines.get_mut(&report.victim) {
            machine.struck(report);
        }
    }

    /// A shooter's bullet hit the player.
    pub fn struck_player(&mut self, shooter: usize) {
        if let Some(machine) = self.machines.get_mut(&shooter) {
            machine.struck_player();
        }
    }

    /// Writes a helicopter's gun and rudder over its model's normalized pose parameters.
    pub fn pose(&self, id: usize, rig: &Rig, params: &mut [f32]) {
        let Some(machine) = self.machines.get(&id) else {
            return;
        };
        for (name, value) in ["weapon_pitch", "weapon_yaw", "rudder"]
            .into_iter()
            .zip(machine.pose())
        {
            if let Some(i) = rig.pose_parameter(name) {
                params[i] = rig.pose_parameters[i].normalize(value);
            }
        }
    }

    /// What `pose` depends on.
    pub fn pose_values(&self, id: usize) -> [f32; 3] {
        self.machines.get(&id).map_or([0.; 3], Helicopter::pose)
    }
}
