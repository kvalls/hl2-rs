//! The inputs of a mounted gun.

use super::{wake, Call, FuncTank, ACTIVE, AIM_AT_POSITION};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

impl FuncTank {
    /// TankActivate and TankDeactivate.
    fn switch(&mut self, on: bool, now: f64) {
        if on {
            self.flags |= ACTIVE;
            self.next_think = wake(now, 0.1);
            self.fired = Some(now);
        } else {
            self.flags &= !ACTIVE;
            self.fired = None;
            self.mount.stop();
        }
    }

    /// The gun aims at an entity again, or at nothing.
    fn drop_position(&mut self) {
        self.flags &= !AIM_AT_POSITION;
        self.target = None;
    }
}

impl Scene {
    /// Runs an input on the gun `id`; false for one it does not take.
    pub(crate) fn tank_input(
        &mut self,
        world: &World,
        id: usize,
        input: &str,
        parameter: &str,
    ) -> bool {
        let now = self.time;
        let Some(mut tank) = self.tanks.all.remove(&id) else {
            return false;
        };
        let parameter = parameter.trim();
        let value = parameter.parse::<f32>().unwrap_or(0.);
        let mut known = true;
        match input {
            "activate" | "deactivate" => tank.switch(input == "activate", now),
            "setfirerate" => tank.fire_rate = value,
            "setdamage" => tank.damage = value.trunc(),
            "setmaxrange" => tank.range.1 = value,
            "settargetentityname" | "settargetentity" => {
                tank.drop_position();
                tank.target_name = parameter.to_owned();
                tank.target = tank.find_target(world, self, id);
            }
            "cleartargetentity" => {
                tank.drop_position();
                tank.target_name.clear();
            }
            "settargetposition" | "settargetdir" => {
                let to = modkit_core::parse_vec3(parameter).unwrap_or(Vec3::ZERO);
                // Along a direction it is the barrel's length squared away.
                tank.target_position = if input == "settargetdir" {
                    self.states[id].origin + to * tank.mount.barrel.length_squared()
                } else {
                    to
                };
                tank.target = None;
                tank.flags |= AIM_AT_POSITION;
            }
            "findnpctomantank" => {
                if tank.takes_npcs() && tank.crew.gunner.is_none() {
                    let call = Call::Named(parameter.to_owned());
                    self.tanks.out.calls.push((id, call));
                }
            }
            "stopfindingnpcs" => tank.crew.wants_npcs = false,
            "startfindingnpcs" => tank.crew.wants_npcs = true,
            "forcenpcoff" => self.force_npc_off(id, &mut tank),
            _ => known = false,
        }
        self.tanks.all.insert(id, tank);
        known
    }

    /// InputForceNPCOff: whoever is on his way turns back, and a gunner leaves.
    fn force_npc_off(&mut self, id: usize, tank: &mut FuncTank) {
        let Some(npc) = tank.crew.npc() else {
            return;
        };
        if tank.crew.manned {
            tank.stop_control(id, self);
        } else {
            tank.give_up(self.time);
        }
        self.tanks.out.dismissed.push(npc);
    }
}
