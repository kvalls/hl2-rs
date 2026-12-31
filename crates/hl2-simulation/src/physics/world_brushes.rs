//! The map's world brushes as fixed colliders, built at load and removed one by one when an
//! editor takes a brush out of the live map.

use super::{brush_shape, brush_sides, world_material, Physics, MASK_SOLID};
use modkit_core::{BrushSet, World};
use rapier3d::prelude::{ActiveHooks, ColliderBuilder, ColliderHandle};

impl Physics {
    /// One fixed collider per world brush with a shape. World brushes use the "default"
    /// surfaceprop (friction/elasticity) when the table is loaded; brushes with other side
    /// materials also get per-contact side materials through WorldSideMaterials.
    pub(super) fn add_world_brush_colliders(&mut self, world: &World) {
        let material = world_material(world);
        for index in 0..world.brushes.len() {
            if self.add_world_brush(world, index, &material).is_none() {
                self.skipped += 1;
            }
        }
    }

    fn add_world_brush(
        &mut self,
        world: &World,
        index: usize,
        material: impl Fn(ColliderBuilder) -> ColliderBuilder,
    ) -> Option<ColliderHandle> {
        let brush = &world.brushes[index];
        let shape = brush_shape(brush)?;
        let sides = brush_sides(world, index, brush);
        let mut builder = material(ColliderBuilder::new(shape));
        if sides.is_some() {
            builder = builder.active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
        }
        // Clip-only brushes: no contacts with physics objects (see clip_brushes).
        let clip = brush.contents & MASK_SOLID == 0;
        if clip {
            let hooks = builder.active_hooks | ActiveHooks::FILTER_CONTACT_PAIRS;
            builder = builder.active_hooks(hooks);
        }
        let collider = self.colliders.insert(builder);
        if self.world_brush_colliders.len() <= index {
            self.world_brush_colliders.resize(index + 1, None);
        }
        self.world_brush_colliders[index] = Some(collider);
        if clip {
            self.world_sides.clip_brushes.insert(collider);
        }
        if let Some(sides) = sides {
            self.world_sides.sides.insert(collider, sides);
        }
        self.world_brush_contents.insert(collider, brush.contents);
        self.npc_collider_contents.insert(collider, brush.contents);
        Some(collider)
    }

    /// Takes over the map brushes of a changed `world`: those at `changed` (new, reshaped or
    /// emptied) get the colliders a load of that world gives them, and `set`, built from its
    /// brushes, becomes the player's. Bodies asleep against a changed brush wake. Queries see
    /// the new colliders after the next `refresh_entity_queries`.
    pub fn replace_world_brushes(&mut self, world: &World, changed: &[usize], set: BrushSet) {
        let material = world_material(world);
        let mut touched = Vec::new();
        for &index in changed {
            let old = self.world_brush_colliders.get_mut(index);
            if let Some(old) = old.and_then(Option::take) {
                touched.extend(self.colliders.get(old).map(|c| c.compute_aabb()));
                self.forget_fixed_collider(old);
            }
            if index < world.brushes.len() {
                let new = self.add_world_brush(world, index, &material);
                self.changed_entity_colliders.extend(new);
                let new = new.and_then(|c| self.colliders.get(c));
                touched.extend(new.map(|c| c.compute_aabb()));
            }
        }
        self.player_world_brushes = set;
        self.wake_bodies_at(&touched);
    }

    /// Wakes the sleeping bodies that touch one of `boxes`: a fixed collider that comes or
    /// goes does not wake them by itself.
    pub(super) fn wake_bodies_at(&mut self, boxes: &[rapier3d::parry::bounding_volume::Aabb]) {
        use rapier3d::parry::bounding_volume::BoundingVolume;
        let near = super::SCALE * 2.;
        let boxes: Vec<_> = boxes.iter().map(|b| b.loosened(near)).collect();
        for handle in self.dynamic.values() {
            let Some(body) = self.bodies.get_mut(*handle).filter(|b| b.is_sleeping()) else {
                continue;
            };
            let mut own = body
                .colliders()
                .iter()
                .filter_map(|&c| self.colliders.get(c));
            if own.any(|c| boxes.iter().any(|b| b.intersects(&c.compute_aabb()))) {
                body.wake_up(true);
            }
        }
    }

    /// Takes map brush `index` out of the live map: its collider and its entry in the
    /// player's brush set, as a map loaded without the brush would have none. Queries skip
    /// it at once; the next step drops its contacts. False when it had no collider.
    pub fn remove_world_brush(&mut self, index: usize) -> bool {
        self.player_world_brushes.remove(index);
        let collider = self
            .world_brush_colliders
            .get_mut(index)
            .and_then(Option::take);
        collider.map(|c| self.forget_fixed_collider(c)).is_some()
    }

    /// Gives map brush `index` the friction and elasticity of its side materials after an
    /// editor painted it, as a load with those materials would.
    pub fn repaint_world_brush(&mut self, world: &World, index: usize) {
        let collider = self.world_brush_colliders.get(index).copied().flatten();
        let Some((c, brush)) = collider.zip(world.brushes.get(index)) else {
            return;
        };
        let sides = brush_sides(world, index, brush);
        if let Some(collider) = self.colliders.get_mut(c) {
            let mut hooks = collider.active_hooks();
            hooks.set(ActiveHooks::MODIFY_SOLVER_CONTACTS, sides.is_some());
            collider.set_active_hooks(hooks);
        }
        match sides {
            Some(sides) => drop(self.world_sides.sides.insert(c, sides)),
            None => drop(self.world_sides.sides.remove(&c)),
        }
    }

    /// Drop the collider and the per-shape records shared by model and brush pieces.
    pub(super) fn remove_collider(&mut self, c: ColliderHandle, wake_up: bool) {
        self.colliders.remove(
            c,
            &mut self.islands,
            &mut self.bodies,
            &mut self.soft,
            wake_up,
        );
        self.npc_collider_contents.remove(&c);
        self.collider_materials.remove(&c);
    }

    /// Removes a fixed collider and every table that names it.
    pub(super) fn forget_fixed_collider(&mut self, c: ColliderHandle) {
        self.remove_collider(c, false);
        self.world_sides.clip_brushes.remove(&c);
        self.hidden.passed.remove(&c);
        self.world_sides.sides.remove(&c);
        self.world_brush_contents.remove(&c);
        self.entity_player_clips.retain(|&p| p != c);
    }
}

#[cfg(test)]
mod tests {
    use super::Physics;
    use glam::Vec3;
    use modkit_core::{movement::CollisionWorld, Brush, World};

    /// A removed world brush stops neither bullets nor the player; the brushes around it
    /// keep their colliders, and a brush without a collider reports so.
    #[test]
    fn a_removed_world_brush_stops_nothing() {
        let world = World {
            brushes: vec![
                Brush::cuboid(Vec3::new(50., -64., -64.), Vec3::new(60., 64., 64.), 1),
                Brush {
                    planes: Vec::new(),
                    contents: 1,
                },
                Brush::cuboid(Vec3::new(150., -64., -64.), Vec3::new(160., 64., 64.), 1),
            ],
            ..Default::default()
        };
        let mut physics = Physics::new(&world);
        let (start, end) = (Vec3::ZERO, Vec3::X * 200.);
        let hull = (Vec3::splat(-16.), Vec3::splat(16.));
        let bullet = |p: &Physics| p.projectile_ray(start, end, &[]).map(|h| h.position.x);
        let walk = |p: &Physics| p.trace_hull(start, end, hull.0, hull.1).fraction * 200.;
        assert!((bullet(&physics).unwrap() - 50.).abs() < 0.5);
        assert!((walk(&physics) - 34.).abs() < 0.5);
        assert!(physics.remove_world_brush(0));
        physics.refresh_queries();
        assert!(
            (bullet(&physics).unwrap() - 150.).abs() < 0.5,
            "the next wall"
        );
        assert!((walk(&physics) - 134.).abs() < 0.5);
        assert!(!physics.remove_world_brush(1), "no shape, no collider");
        assert!(!physics.remove_world_brush(0), "already gone");
        assert!(!physics.remove_world_brush(7));
    }

    /// Brushes taken over from a changed world: a moved, an emptied and a new one collide as
    /// in a map loaded with them, for bullets and the player, and a crate asleep on the floor
    /// that went falls.
    #[test]
    fn replaced_world_brushes_collide_as_a_load_gives_them() {
        let wall = |x: f32| Brush::cuboid(Vec3::new(x, -64., -64.), Vec3::new(x + 8., 64., 64.), 1);
        let mut world = World {
            brushes: vec![wall(50.), wall(150.)],
            ..Default::default()
        };
        let mut physics = Physics::new(&world);
        world.brushes[0] = wall(90.);
        world.brushes[1].planes.clear();
        world.brushes.push(wall(250.));
        let set = modkit_core::BrushSet::new(world.brushes.clone());
        physics.replace_world_brushes(&world, &[0, 1, 2], set);
        physics.refresh_entity_queries();
        let fresh = Physics::new(&world);
        let hull = (Vec3::splat(-16.), Vec3::splat(16.));
        for (from, to) in [(0., 400.), (110., 400.), (400., 0.)] {
            let (start, end) = (Vec3::X * from, Vec3::X * to);
            let bullet = |p: &Physics| p.projectile_ray(start, end, &[]).map(|h| h.position.x);
            let walk = |p: &Physics| p.trace_hull(start, end, hull.0, hull.1).fraction;
            assert!(bullet(&fresh).is_some());
            assert_eq!(bullet(&physics), bullet(&fresh), "from {from}");
            assert_eq!(walk(&physics), walk(&fresh), "from {from}");
        }
        assert_eq!(physics.world_brush_colliders.iter().flatten().count(), 2);
    }

    /// A painted brush has the side materials a load with them gives it, both ways.
    #[test]
    fn a_painted_world_brush_takes_its_new_friction() {
        let mut world = World {
            brushes: vec![Brush::cuboid(Vec3::ZERO, Vec3::splat(64.), 1)],
            brush_side_materials: vec![vec!["wall".into(); 6]],
            ..Default::default()
        };
        for (name, friction) in [("default", 0.8), ("ice", 0.1)] {
            let material = modkit_core::SurfaceMaterial {
                friction,
                ..Default::default()
            };
            world.surface_materials.insert(name.into(), material);
        }
        let props = &mut world.material_surfaceprops;
        props.insert("glacier".into(), "ice".into());
        let sides = |p: &Physics| {
            let sides = p.world_sides.sides.values().next();
            sides.map(|s| s.iter().map(|m| m.friction).collect::<Vec<_>>())
        };
        let mut physics = Physics::new(&world);
        assert_eq!(sides(&physics), None);
        world.brush_side_materials[0][4] = "glacier".into();
        physics.repaint_world_brush(&world, 0);
        assert_eq!(sides(&physics), sides(&Physics::new(&world)));
        assert_eq!(sides(&physics).unwrap()[4], 0.1);
        world.brush_side_materials[0][4] = "wall".into();
        physics.repaint_world_brush(&world, 0);
        assert_eq!(sides(&physics), None);
        physics.repaint_world_brush(&world, 7);
    }
}
