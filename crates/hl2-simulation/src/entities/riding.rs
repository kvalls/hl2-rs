//! Who stands on a moving func_tracktrain or lift, or on something that hangs on one, goes with
//! it (SDK CPhysicsPushedEntities: the pusher is its whole hierarchy); those parented to one move
//! with their parent. The host moves the player.

use super::Scene;
use crate::npc::Controller;
use crate::npc_probe::{Hull, NpcCollisionWorld, Query, NPC_BRUSH_ONLY_MASK};
use crate::physics::{angles, Physics};
use glam::{Quat, Vec3};
use modkit_core::World;

/// How far above and below its feet an NPC's ground is looked for: the train has moved already.
const REACH: (f32, f32) = (4., 6.);

impl Scene {
    /// What an entity hangs on in the end; itself without a parent (GetRootMoveParent).
    pub fn root_of(&self, mut entity: usize) -> usize {
        for _ in 0..16 {
            match self.states.get(entity).and_then(|s| s.parent.as_ref()) {
                Some(parent) => entity = parent.entity,
                None => break,
            }
        }
        entity
    }

    /// Whether an entity is `root` or hangs on it, by however many parents.
    pub fn hangs_on(&self, mut entity: usize, root: usize) -> bool {
        // Sixteen: an end for parents in a ring.
        for _ in 0..16 {
            if entity == root {
                return true;
            }
            match self.states.get(entity).and_then(|s| s.parent.as_ref()) {
                Some(parent) => entity = parent.entity,
                None => return false,
            }
        }
        false
    }

    /// Whether somebody (himself, his feet, half his width) stands on a pusher or on what hangs
    /// on it.
    pub fn stands_on(
        &self,
        physics: &Physics,
        who: (Option<usize>, Vec3, f32),
        pusher: usize,
    ) -> bool {
        ground(physics, who).is_some_and(|ground| self.hangs_on(ground, pusher))
    }

    pub(crate) fn carry_npcs(
        &mut self,
        world: &World,
        physics: &Physics,
        controller: &mut Controller,
    ) {
        let now = self.time;
        for push in (self.trains.pushes.iter())
            .filter(|push| push.time == now)
            .copied()
            .collect::<Vec<_>>()
        {
            let parts: Vec<_> = (0..self.states.len())
                .filter(|&id| self.hangs_on(id, push.entity))
                .filter_map(|id| physics.entity_world_bounds(id))
                .collect();
            let Some((low, high)) =
                (parts.into_iter()).reduce(|(low, high), part| (low.min(part.0), high.max(part.1)))
            else {
                continue;
            };
            let reach = Vec3::splat(24.);
            for (id, entity) in world.entities.iter().enumerate() {
                let state = &self.states[id];
                let feet = state.origin;
                let near = feet.cmpge(low - reach).all() && feet.cmple(high + reach).all();
                if !near || !entity.is_actor() {
                    continue;
                }
                if state.killed || !state.visible || state.parent.is_some() {
                    continue;
                }
                if !self.stands_on(physics, (Some(id), feet, 13.), push.entity) {
                    continue;
                }
                let (feet, yaw) = push.carry(feet);
                let state = &mut self.states[id];
                controller.carried(id, feet - state.origin);
                state.origin = feet;
                if yaw != 0. {
                    let turned: Quat = angles(Vec3::new(0., yaw, 0.)) * state.rotation;
                    state.rotation = turned;
                }
            }
        }
    }
}

/// The entity somebody stands on: himself, his feet and half his width.
fn ground(physics: &Physics, (id, feet, half): (Option<usize>, Vec3, f32)) -> Option<usize> {
    let (above, below) = REACH;
    let hull = Hull {
        mins: Vec3::new(-half, -half, 0.),
        maxs: Vec3::new(half, half, 8.),
    };
    let query = Query {
        contents_mask: NPC_BRUSH_ONLY_MASK,
        excluded_entities: id.as_slice(),
        ..Default::default()
    };
    let (from, to) = (feet + Vec3::Z * above, feet - Vec3::Z * below);
    physics.npc_trace_hull(from, to, hull, query).entity
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trains::Push;
    use modkit_core::{BrushModel, Entity};

    #[test]
    fn who_stands_on_a_train_goes_with_it() {
        let own = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let floor = |half: f32, top: f32| {
            let plane = |normal: Vec3, distance: f32| modkit_core::Plane { normal, distance };
            modkit_core::Brush {
                contents: 1,
                planes: vec![
                    plane(Vec3::X, half),
                    plane(Vec3::NEG_X, half),
                    plane(Vec3::Y, half),
                    plane(Vec3::NEG_Y, half),
                    plane(Vec3::Z, top),
                    plane(Vec3::NEG_Z, 8. - top),
                ],
            }
        };
        let world = World {
            entities: vec![
                own(&[("classname", "func_tracktrain"), ("model", "*1")]),
                own(&[("classname", "npc_alyx"), ("origin", "20 0 0")]),
                own(&[("classname", "npc_alyx"), ("origin", "400 0 0")]),
            ],
            brush_models: vec![BrushModel {
                id: 1,
                mins: Vec3::new(-64., -64., -8.),
                maxs: Vec3::new(64., 64., 0.),
                brushes: vec![floor(64., 0.)],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        let mut controller = Controller::new(None, Default::default());
        scene.trains.pushes = vec![Push {
            entity: 0,
            time: scene.time,
            from: (Vec3::ZERO, Quat::IDENTITY),
            to: (Vec3::Z * -4., Quat::IDENTITY),
        }];
        scene.carry_npcs(&world, &physics, &mut controller);
        assert_eq!(scene.states[1].origin, Vec3::new(20., 0., -4.));
        assert_eq!(scene.states[2].origin, Vec3::new(400., 0., 0.));

        // The floor hangs on another entity, which is the one that moves.
        let on = (None, Vec3::new(20., 0., 0.), 16.);
        assert!(!scene.stands_on(&physics, on, 2));
        scene.set_parent(&world, 0, 2, None, true);
        assert!(scene.stands_on(&physics, on, 2) && scene.hangs_on(0, 2));
    }
}
