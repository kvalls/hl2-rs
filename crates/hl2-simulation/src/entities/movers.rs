//! Doors and linear movers advancing each tick: the delayed close and the travel toward the
//! target fraction.

use super::{door_sounds::DoorSound, Scene, State};
use glam::{Quat, Vec3};
use modkit_core::World;

/// Classes whose pose advances every tick: doors, linear movers and trains.
pub(super) fn moves(class: &str) -> bool {
    matches!(
        class,
        "func_door"
            | "func_door_rotating"
            | "prop_door_rotating"
            | "func_movelinear"
            | "func_water_analog"
            | "func_tracktrain"
            | "func_rotating"
    ) || super::buttons::is_button(class)
}

/// Doors, buttons and linear movers whose travel is an offset from their closed pose: a parented one
/// travels in its parent's frame (SDK CBaseDoor::Spawn keeps local origins).
pub(super) fn travels(class: &str) -> bool {
    matches!(
        class,
        "func_door" | "func_door_rotating" | "func_movelinear" | "func_water_analog"
    ) || super::buttons::is_button(class)
}

/// Puts a mover where its share of the way says, about the pose it was authored in.
pub(super) fn take_pose(s: &mut State) {
    s.origin = s.base_origin + s.translation * s.fraction;
    s.rotation = s.base_rotation * Quat::from_axis_angle(s.axis, s.angle * s.fraction);
}

impl Scene {
    /// func_trains move; corners they reach fire OnPass (path_corner InPass).
    pub(super) fn advance_func_trains(&mut self, world: &World) {
        let mut passed = Vec::new();
        let states = &mut self.states;
        self.func_trains.advance(
            world,
            self.time,
            |id, origin| states[id].origin = origin,
            &mut passed,
        );
        for corner in passed {
            self.fire(corner, "OnPass", usize::MAX);
        }
    }

    /// A func_rotating's state, spawned from its keyvalues on first use.
    pub(super) fn rotating_state(
        &mut self,
        world: &World,
        id: usize,
    ) -> &mut crate::rotating::Rotating {
        let time = self.time;
        self.trains.rotating.entry(id).or_insert_with(|| {
            let e = &world.entities[id];
            let number = |key: &str| super::number(e, key, 0.);
            let angles = modkit_core::parse_vec3(e.get("angles").unwrap_or("0 0 0"));
            crate::rotating::Rotating::spawn(
                number("spawnflags") as u32,
                number("maxspeed"),
                number("fanfriction"),
                angles.unwrap_or_default(),
                time,
            )
        })
    }

    /// One tick of a `func_door`, `func_door_rotating`, `prop_door_rotating` or
    /// `func_movelinear`: a door that waited long enough closes, the pose follows the target.
    pub(super) fn advance_mover(&mut self, world: &World, id: usize, dt: f32) {
        if world.entities[id].class() == "func_tracktrain" {
            return self.advance_train(world, id, dt);
        }
        if self.held_back(world, id) {
            return;
        }
        match world.entities[id].class() {
            "func_rotating" => {
                let time = self.time;
                let rotating = self.rotating_state(world, id);
                rotating.advance(time, dt);
                let angles = rotating.angles;
                self.states[id].rotation = crate::physics::angles(angles);
                return;
            }
            class if super::buttons::is_button(class) => {
                return self.advance_button(world, id, dt);
            }
            _ => {}
        }
        self.start_used_door(world, id);
        if self.states[id].return_at.is_some_and(|t| t <= self.time) {
            self.send(id, "Close", "");
            self.states[id].return_at = None;
        }
        // CBaseDoor::DoorHitTop: an SF_DOOR_NO_AUTO_RETURN (32) door stays open until told.
        let e = &world.entities[id];
        let flags = super::number(e, "spawnflags", 0.) as u32;
        let no_auto_return = e.class().starts_with("func_door") && flags & 32 != 0;
        let s = &mut self.states[id];
        if let Some(next) = super::pushers::next_fraction(s, dt) {
            s.fraction = next;
            take_pose(s);
            if (s.target - s.fraction).abs() < 0.00001 {
                let open = s.target > 0.;
                // CFuncMoveLinear::MoveDone: a place on the way (SetPosition) is neither end.
                if e.class() == "func_movelinear" && s.target > 0. && s.target < 1. {
                    return;
                }
                if open && s.wait >= 0. && !no_auto_return {
                    let margin = match e.class() {
                        "prop_door_rotating" => super::pushers::door_use::RETURN_MARGIN,
                        _ => 0.,
                    };
                    s.return_at = Some(self.time + s.wait + margin);
                }
                self.diagnostics.door_completions += 1;
                self.door_sound(world, id, DoorSound::Arrives { open });
                self.fire(
                    id,
                    if open { "OnFullyOpen" } else { "OnFullyClosed" },
                    usize::MAX,
                );
            }
        }
    }

    /// Puts a brush entity at a new pose (each part kept when `None`) as if it had been
    /// authored there: a door's closed pose and travel turn and move with it, and a parented
    /// entity keeps following its parent from the new place. Classes that drive their own
    /// pose along a path or a spin are refused.
    pub fn place_entity(
        &mut self,
        world: &World,
        id: usize,
        origin: Option<Vec3>,
        rotation: Option<Quat>,
    ) -> Result<(), String> {
        let class = world.entities[id].class();
        if matches!(class, "func_tracktrain" | "func_train" | "func_rotating") {
            return Err(format!("entity {id}: a {class} drives its own pose"));
        }
        let s = &mut self.states[id];
        s.origin = origin.unwrap_or(s.origin);
        s.rotation = rotation.unwrap_or(s.rotation);
        let turn = Quat::from_axis_angle(s.axis, s.angle * s.fraction);
        let base_rotation = s.rotation * turn.inverse();
        s.translation = base_rotation * (s.base_rotation.inverse() * s.translation);
        s.base_rotation = base_rotation;
        s.base_origin = s.origin - s.translation * s.fraction;
        if let Some(parent) = s.parent.clone() {
            self.set_parent(world, id, parent.entity, parent.attachment, true);
        }
        Ok(())
    }
}
