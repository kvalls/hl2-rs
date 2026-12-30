//! The map's physics devices together: constraints, springs, drives and sensors are made with the
//! map, work around each step and go with their entities.

use super::Physics;
use glam::Vec3;
use modkit_core::World;

impl Physics {
    pub(super) fn add_devices(&mut self, world: &World) {
        self.add_constraints(world);
        self.add_springs(world);
        self.add_drives(world);
        self.add_sensors(world);
        self.keep_families_apart(world);
    }

    /// What they do to their objects before the solver runs.
    pub(super) fn work_devices(&mut self, gravity: Vec3, dt: f32) {
        self.pull_springs(dt);
        self.drive_objects(dt);
        self.pull_pulleys(gravity, dt);
        self.break_kicked();
    }

    /// What is left to do for them after the step.
    pub(super) fn rest_devices(&mut self) {
        self.rest_untouched();
        self.join_late();
        self.rest_pulleys();
        self.break_overloaded();
    }

    /// A device whose entity is gone lets go without a word. One that a point_template keeps
    /// (`pending`) is made when it spawns, from how its objects stand then.
    pub(crate) fn follow_devices(
        &mut self,
        world: &World,
        gone: impl Fn(usize) -> bool,
        pending: impl Fn(usize) -> bool,
    ) {
        let made = self.constraint_ids().chain(self.drive_ids());
        let made = made.chain(self.sensor_ids());
        let removed: Vec<usize> = made.filter(|id| gone(*id)).collect();
        for id in removed {
            self.remove_constraint(id);
            self.remove_drive(id);
            self.remove_sensor(id);
            if pending(id) {
                self.joints.waiting.insert(id);
            }
        }
        let waiting = self.joints.waiting.iter().copied();
        let spawned: Vec<usize> = waiting.filter(|id| !gone(*id)).collect();
        for id in spawned {
            self.joints.waiting.remove(&id);
            self.add_constraint(world, id);
            self.add_drive(world, id);
            self.add_sensor(world, id);
        }
        self.free_movers(gone);
    }
}
