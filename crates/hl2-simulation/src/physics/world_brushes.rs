//! The map's world brushes as fixed colliders, built at load and removed one by one when an
//! editor takes a brush out of the live map.

use super::{brush_shape, brush_sides, world_material, Physics, MASK_SOLID};
use modkit_core::World;
use rapier3d::prelude::{ActiveHooks, ColliderBuilder, ColliderHandle};

impl Physics {
    /// One fixed collider per world brush with a shape. World brushes use the "default"
    /// surfaceprop (friction/elasticity) when the table is loaded; brushes with other side
    /// materials also get per-contact side materials through WorldSideMaterials.
    pub(super) fn add_world_brush_colliders(&mut self, world: &World) {
        let world_material = world_material(world);
        for (index, brush) in world.brushes.iter().enumerate() {
            let Some(shape) = brush_shape(brush) else {
                self.skipped += 1;
                continue;
            };
            let sides = brush_sides(world, index, brush);
            let mut builder = world_material(ColliderBuilder::new(shape));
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
            self.world_brush_colliders.resize(index, None);
            self.world_brush_colliders.push(Some(collider));
            if clip {
                self.world_sides.clip_brushes.insert(collider);
            }
            if let Some(sides) = sides {
                self.world_sides.sides.insert(collider, sides);
            }
            self.world_brush_contents.insert(collider, brush.contents);
            self.npc_collider_contents.insert(collider, brush.contents);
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

    /// Removes a fixed collider and every table that names it.
    pub(super) fn forget_fixed_collider(&mut self, c: ColliderHandle) {
        self.colliders.remove(
            c,
            &mut self.islands,
            &mut self.bodies,
            &mut self.soft,
            false,
        );
        self.world_sides.clip_brushes.remove(&c);
        self.world_sides.sides.remove(&c);
        self.world_brush_contents.remove(&c);
        self.entity_player_clips.retain(|&p| p != c);
        self.npc_collider_contents.remove(&c);
        self.collider_materials.remove(&c);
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
