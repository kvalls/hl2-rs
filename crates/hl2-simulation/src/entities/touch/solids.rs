//! Solid brush entities and props that are neither NPCs nor VPhysics objects. They touch only
//! triggers that take everything (SF_TRIGGER_ALLOW_ALL, 0x40): where they stand when the trigger
//! becomes active, then each time they move (SDK physics_main.cpp FinishPushers:
//! PhysicsTouchTriggers for a mover and everything parented to it). d1_trainstation_04's
//! elevator takes its lighting origin from such a trigger; trams and vehicles set off others.
use super::{is_vphysics_class, Scene};
use crate::{brush_solidity, entities::triggers::brush_model_of, npc_makers::is_npc_class};
use glam::{Mat3, Vec3};
use modkit_core::{Entity, World};

fn is_solid(e: &Entity) -> bool {
    let class = e.class();
    let prop = class.starts_with("prop_") && e.get("solid").map(str::trim) != Some("0");
    (prop || brush_solidity::solid(e)) && !is_vphysics_class(class) && !is_npc_class(class)
}

impl Scene {
    /// Fills `list` with the solids, only those that moved since the last trigger pass when
    /// asked. A mover comes before what rides on it (natively d1_trainstation_04's train is the
    /// activator, not the elevator model it carries).
    pub(super) fn list_solids(&self, world: &World, moved: bool, list: &mut Vec<usize>) {
        list.clear();
        list.extend(
            (0..self.states.len())
                .filter(|&n| !(moved && self.resting(n)) && is_solid(self.ent(world, n))),
        );
        list.sort_by_key(|&n| self.carriers(n));
    }

    /// How many entities carry this one, one on the other (a loop of parents ends at eight).
    fn carriers(&self, mut n: usize) -> usize {
        let mut count = 0;
        while let Some(parent) = self.states[n].parent.as_ref().filter(|_| count < 8) {
            n = parent.entity;
            count += 1;
        }
        count
    }

    /// Whether the box around solid `n` meets the trigger's brushes (ClipRayToCollideable).
    pub(super) fn solid_touches(&self, world: &World, trigger: usize, n: usize) -> bool {
        self.solid_box(world, n)
            .is_some_and(|(center, half)| self.touches(world, trigger, center, half))
    }

    /// Whether the box around VPhysics object `n` meets the trigger's brushes: natively a crate
    /// that stands in d1_trainstation_01's thin trigger under the window counts, though its
    /// middle is above it.
    pub(super) fn object_touches(&self, world: &World, trigger: usize, n: usize) -> bool {
        let own = self.touch_candidates.boxes.get(&n).copied().flatten();
        let small = (self.states[n].origin, Vec3::splat(2.));
        let (center, half) = own.map_or(small, |own| self.posed(n, own));
        self.touches(world, trigger, center, half)
    }

    /// The box around a solid where it stands: center and half size.
    fn solid_box(&self, world: &World, n: usize) -> Option<(Vec3, Vec3)> {
        own_box(world, n, self.ent(world, n)).map(|own| self.posed(n, own))
    }

    /// The box in the world around an entity's own box (center and half size in its frame).
    fn posed(&self, n: usize, (center, half): (Vec3, Vec3)) -> (Vec3, Vec3) {
        let state = &self.states[n];
        let axes = Mat3::from_quat(state.rotation);
        let reach = axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y;
        (
            state.origin + axes * center,
            reach + axes.z_axis.abs() * half.z,
        )
    }
}

/// The box around an entity's brushes or collision model in its own frame.
pub(crate) fn own_box(world: &World, n: usize, e: &Entity) -> Option<(Vec3, Vec3)> {
    let (mins, maxs) = if let Some(model) = brush_model_of(world, e) {
        (model.mins, model.maxs)
    } else {
        let instance = world.model_instances.iter().find(|i| i.entity == Some(n))?;
        let pieces = world.model_collision.get(&instance.asset_key())?;
        pieces
            .iter()
            .flat_map(|piece| &piece.vertices)
            .fold((Vec3::MAX, Vec3::MIN), |(a, b), &v| (a.min(v), b.max(v)))
    };
    let thing = mins.cmple(maxs).all();
    thing.then(|| ((mins + maxs) / 2., (maxs - mins) / 2.))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(keys: &[(&str, &str)]) -> Entity {
        let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
        Entity {
            properties: keys.iter().map(own).collect(),
        }
    }

    fn block(id: usize, half: Vec3) -> modkit_core::BrushModel {
        let planes = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|n| {
            [n, -n].map(|normal| modkit_core::Plane {
                normal,
                distance: normal.abs().dot(half),
            })
        });
        modkit_core::BrushModel {
            id,
            surfaces: Vec::new(),
            brushes: vec![modkit_core::Brush {
                planes: planes.collect(),
                contents: 1,
            }],
            mins: -half,
            maxs: half,
        }
    }

    #[test]
    fn a_crate_touches_a_thin_trigger_under_its_middle() {
        // As under the window of d1_trainstation_01: the trigger is 6 high, the crate 40.
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "func_physbox"),
                    ("model", "*1"),
                    ("origin", "0 0 100"),
                ]),
                entity(&[
                    ("classname", "trigger_once"),
                    ("model", "*2"),
                    ("origin", "8 0 83"),
                    ("spawnflags", "8"),
                    ("OnTrigger", "!self,FireUser1,,0,-1"),
                ]),
            ],
            brush_models: vec![
                block(1, Vec3::splat(20.)),
                block(2, Vec3::new(13., 19., 3.)),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        scene.states[0].origin.z = 110.;
        scene.tick(&world, Vec3::splat(-500.), 0.015);
        assert!(!scene.states[1].killed, "the crate is held above it");
        scene.states[0].origin.z = 100.;
        scene.tick(&world, Vec3::splat(-500.), 0.015);
        assert!(scene.states[1].killed, "it stands in it");
    }

    #[test]
    fn a_mover_that_its_alpha_hides_still_sets_off_a_trigger() {
        // ep1_citadel_00: the debris that breaks the ledge falls with an alpha of 0.
        let mut mover = vec![
            ("classname", "func_movelinear"),
            ("model", "*1"),
            ("origin", "0 0 100"),
            ("rendermode", "2"),
            ("renderamt", "0"),
        ];
        let trigger = entity(&[
            ("classname", "trigger_once"),
            ("model", "*2"),
            ("spawnflags", "64"),
            ("OnTrigger", "!self,FireUser1,,0,-1"),
        ]);
        let falls = |mover: &[(&str, &str)]| {
            let world = World {
                entities: vec![entity(mover), trigger.clone()],
                brush_models: vec![block(1, Vec3::splat(20.)), block(2, Vec3::splat(10.))],
                ..Default::default()
            };
            let mut scene = Scene::new(&world);
            scene.tick(&world, Vec3::splat(-500.), 0.015);
            assert!(!scene.states[1].killed, "it is still above");
            scene.states[0].origin.z = 0.;
            scene.tick(&world, Vec3::splat(-500.), 0.015);
            scene.states[1].killed
        };
        assert!(falls(&mover));
        mover[0].1 = "func_brush";
        mover.push(("StartDisabled", "1"));
        assert!(!falls(&mover), "a disabled brush is not there");
    }
}
