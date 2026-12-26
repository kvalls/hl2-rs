//! Where water and slime are now: the map's own liquid brushes, and the volumes that move with a
//! `func_water_analog` (Source SDK `func_movelinear.cpp`, FSOLID_VOLUME_CONTENTS). Such a volume is
//! solid to nobody, and what floats rises with it.

use crate::entities::triggers::brush_model_of;
use glam::Vec3;
use modkit_core::{Liquid, Liquids, World};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Waters {
    map: Liquids,
    /// By entity: its volume around its origin, and where that is.
    moving: BTreeMap<usize, (Liquids, Vec3)>,
}

impl Waters {
    pub(super) fn new(world: &World) -> Self {
        let volume = |(id, entity): (usize, &modkit_core::Entity)| {
            let model =
                (entity.class() == "func_water_analog").then(|| brush_model_of(world, entity));
            let volume = Liquids::new(&model.flatten()?.brushes);
            (!volume.is_empty()).then(|| (id, (volume, entity.origin())))
        };
        Self {
            map: Liquids::new(&world.water_brushes),
            moving: (world.entities.iter().enumerate())
                .filter_map(volume)
                .collect(),
        }
    }

    pub(super) fn at(&self, point: Vec3) -> Option<Liquid> {
        let moving =
            || (self.moving.values()).find_map(|(volume, origin)| volume.at(point - *origin));
        self.map.at(point).or_else(moving)
    }

    /// Where a line from outside first gets into a liquid, as a part of the line.
    pub(super) fn enter(&self, start: Vec3, end: Vec3) -> Option<f32> {
        let moving = self.moving.values();
        moving
            .map(|(volume, origin)| volume.enter(start - *origin, end - *origin))
            .chain([self.map.enter(start, end)])
            .filter_map(|hit| Some(hit?.0))
            .min_by(f32::total_cmp)
    }

    /// How far a point is under the surface, straight up; 0 outside.
    pub(super) fn depth(&self, point: Vec3) -> f32 {
        let moving = self.moving.values();
        moving
            .map(|(volume, origin)| volume.depth(point - *origin))
            .fold(self.map.depth(point), f32::max)
    }

    /// The entity is at `origin` now; one that was removed takes its water with it.
    /// True when its water moved.
    pub(super) fn put(&mut self, id: usize, origin: Vec3, there: bool) -> bool {
        if !there {
            return self.moving.remove(&id).is_some();
        }
        let Some((_, at)) = self.moving.get_mut(&id) else {
            return false;
        };
        std::mem::replace(at, origin) != origin
    }

    /// The height of the moving water's surface over a point in it.
    fn moving_surface(&self, point: Vec3) -> Option<f32> {
        let depths = (self.moving.values()).map(|(volume, at)| volume.depth(point - *at));
        let depth = depths.fold(0., f32::max);
        (depth > 0.).then_some(point.z + depth)
    }
}

impl super::Physics {
    /// Whether a line from `start` to `end` is in water or slime anywhere.
    pub(crate) fn meets_liquid(&self, start: Vec3, end: Vec3) -> bool {
        self.waters.at(start).is_some() || self.waters.enter(start, end).is_some()
    }

    /// The height of a func_water_analog's surface over a point in it, for its fluid controller.
    pub(crate) fn moving_surface(&self, point: Vec3) -> Option<f32> {
        self.waters.moving_surface(point)
    }

    pub(crate) fn has_moving_water(&self) -> bool {
        !self.waters.moving.is_empty()
    }

    /// Water that rises lifts what sleeps in it, and what floats sinks with it.
    pub(super) fn wake_in_moving_water(&mut self) {
        for handle in self.dynamic.values() {
            let body = self.bodies.get_mut(*handle).filter(|b| b.is_sleeping());
            if let Some(body) = body {
                let boxes = body.colliders().iter();
                let bottom = boxes
                    .filter_map(|c| Some(self.colliders.get(*c)?.compute_aabb().mins.z))
                    .fold(body.translation().z, f32::min);
                let at = body.translation().with_z(bottom) / super::SCALE;
                if self.waters.moving_surface(at).is_some() {
                    body.wake_up(true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::entities::Scene;
    use crate::physics::Physics;
    use glam::{Quat, Vec3};
    use modkit_core::{movement::CollisionWorld, Brush, BrushModel, Entity, Liquid, Plane, World};

    /// A pool of 200 by 200 units, 40 deep, that rises by 420 at 20 a second.
    fn pool() -> World {
        let half = Vec3::new(100., 100., 20.);
        let planes = (Vec3::AXES.into_iter())
            .flat_map(|axis| [axis, -axis])
            .map(|normal| Plane {
                normal,
                distance: half.dot(normal.abs()),
            })
            .collect();
        let keys = [
            ("classname", "func_water_analog"),
            ("targetname", "water"),
            ("model", "*1"),
            ("origin", "0 0 -20"),
            ("movedir", "-90 0 0"),
            ("movedistance", "420"),
            ("speed", "20"),
        ];
        World {
            entities: vec![Entity {
                properties: (keys.iter())
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            }],
            brush_models: vec![BrushModel {
                id: 1,
                surfaces: Vec::new(),
                brushes: vec![Brush {
                    planes,
                    contents: 0x20,
                }],
                mins: -half,
                maxs: half,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn opened_water_rises_and_swimmers_are_in_it_where_it_is_now() {
        let world = pool();
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        let mut run = |scene: &mut Scene, seconds: f32| {
            for _ in 0..(seconds / 0.015).round() as usize {
                scene.tick(&world, Vec3::ZERO, 0.015);
            }
            let state = &scene.states[0];
            physics.set_entity(0, state.origin, state.rotation, state.collides());
            [-10., 90., 390.].map(|z| physics.liquid(Vec3::new(50., 50., z)))
        };
        let water = Some(Liquid::Water);
        assert_eq!(run(&mut scene, 1.), [water, None, None]);
        scene.send_named("water", "Open", "", 0.);
        // 100 units in five seconds, all of it (and no more) after 21.
        assert_eq!(run(&mut scene, 5.), [None, water, None]);
        assert_eq!(run(&mut scene, 20.), [None, None, water]);
        assert!((scene.states[0].origin.z - 400.).abs() < 1e-3);
        // Nobody stands on it, and a killed one is gone.
        assert!(physics.colliders.is_empty());
        physics.set_entity(0, Vec3::ZERO, Quat::IDENTITY, false);
        assert_eq!(physics.liquid(Vec3::ZERO), None);
    }

    /// A box of 20 units and 20 kg in the pool, asleep, its middle at the surface.
    fn sleeping_box(physics: &mut Physics, density: f32) -> rapier3d::prelude::RigidBodyHandle {
        use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
        let body = physics.bodies.insert(RigidBodyBuilder::dynamic());
        let half = 10. * crate::physics::SCALE;
        let collider = ColliderBuilder::cuboid(half, half, half).mass(20.);
        let bodies = &mut physics.bodies;
        (physics.colliders).insert_with_parent(collider, body, bodies);
        physics.dynamic.insert(1, body);
        physics.fluids.densities.insert(body, density);
        physics.tick(0.015);
        physics.bodies[body].sleep();
        body
    }

    #[test]
    fn what_sleeps_on_moving_water_goes_with_it_as_deep_as_its_material() {
        for density in [250., 500., 800.] {
            let world = pool();
            let mut scene = Scene::new(&world);
            let mut physics = Physics::new(&world);
            let body = sleeping_box(&mut physics, density);
            let mut run = |scene: &mut Scene, input: &str| {
                scene.send_named("water", input, "", 0.);
                for _ in 0..2500 {
                    scene.tick(&world, Vec3::ZERO, 0.015);
                    let state = &scene.states[0];
                    physics.set_entity(0, state.origin, state.rotation, state.collides());
                    physics.apply_fluids(&scene.env_splashes.fluid.immersed, 0.015);
                    physics.tick(0.015);
                    scene.fluid_splashes(&mut physics);
                }
                let at = physics.bodies[body].center_of_mass().z / crate::physics::SCALE;
                physics.bodies[body].sleep();
                at
            };
            // Its middle is this much over the surface, which goes from 0 to 420 and back.
            let over = 10. - 20. * density / 1000.;
            let (high, low) = (run(&mut scene, "Open"), run(&mut scene, "Close"));
            assert!((high - 420. - over).abs() < 2., "{density}: {high}");
            assert!((low - over).abs() < 2., "{density}: {low}");
        }
    }

    /// Source SDK `vehicle_airboat.cpp`, `SetBuoyancyRatio( 0 )`.
    #[test]
    fn water_does_not_carry_the_hull_of_a_vehicle() {
        let sinks = |vehicle: bool| {
            let world = pool();
            let mut scene = Scene::new(&world);
            let mut physics = Physics::new(&world);
            let body = sleeping_box(&mut physics, 500.);
            physics.bodies[body].wake_up(true);
            let script = source_assets::vehicle_script::VehicleBody::default();
            assert!(!vehicle || physics.set_up_vehicle(1, &script, 600.));
            for _ in 0..60 {
                physics.apply_fluids(&scene.env_splashes.fluid.immersed, 0.015);
                physics.tick(0.015);
                scene.fluid_splashes(&mut physics);
            }
            physics.bodies[body].center_of_mass().z / crate::physics::SCALE
        };
        assert!(sinks(false) > -10.);
        assert!(sinks(true) < -200.);
    }
}
