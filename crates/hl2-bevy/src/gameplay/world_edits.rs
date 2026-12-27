//! Edits to the map's own geometry while it runs (an editor taking a brush out): the world
//! changes in place, physics drops the removed brushes at once, and the host refreshes the
//! draws and indexes of the changed surfaces next frame. Nothing reloads, so every entity keeps
//! its state.

use super::Gameplay;
use hl2_simulation::physics::Physics;
use modkit_core::World;
use std::sync::Arc;

/// What a live edit changed in the map's geometry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldChange {
    /// Map brushes taken out (emptied in place: brush indices never move).
    pub removed_brushes: Vec<usize>,
    /// Map brushes whose side materials changed.
    pub painted_brushes: Vec<usize>,
    /// Map surfaces whose triangles changed, ones appended to the map's included.
    pub surfaces: Vec<usize>,
}

impl Gameplay {
    /// Applies `edit` to the live map: the world changes in place (copied first if another
    /// holder shares it), removed brushes stop colliding now and painted ones take their new
    /// materials' friction, the impact surface index follows, and the changed surfaces'
    /// draws and shadow receivers follow next frame.
    pub fn edit_world<E>(
        &mut self,
        physics: &mut Physics,
        edit: impl FnOnce(&mut World) -> Result<WorldChange, E>,
    ) -> Result<WorldChange, E> {
        if Arc::strong_count(&self.world) > 1 {
            self.world_copies += 1;
        }
        let change = edit(Arc::make_mut(&mut self.world))?;
        for &brush in &change.removed_brushes {
            physics.remove_world_brush(brush);
        }
        for &brush in &change.painted_brushes {
            physics.repaint_world_brush(&self.world, brush);
        }
        if !change.surfaces.is_empty() {
            self.impacts.surfaces_changed(&self.world, &change.surfaces);
            self.surface_edits.extend(&change.surfaces);
            // A face can reflect from now on, and is drawn with the sample near it.
            crate::assets::envmap_select::place_probes(Arc::make_mut(&mut self.world));
        }
        Ok(change)
    }

    /// The materials of the edited surfaces and brushes whose draws the host has not refreshed.
    pub(crate) fn edited_materials(&self) -> impl Iterator<Item = &str> {
        let world = self.surface_edits.iter();
        let world = world.filter_map(|&s| self.world.surfaces.get(s));
        let brushes = self.brush_reshapes.iter();
        let brushes = brushes.filter_map(|&id| crate::rendering::brush_model(&self.world, id));
        let surfaces = world.chain(brushes.flat_map(|m| &m.surfaces));
        surfaces.map(|s| s.material.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{Gameplay, WorldChange};
    use glam::Vec3;
    use hl2_simulation::physics::Physics;
    use modkit_core::{Brush, World};

    /// A live edit changes the shared world in place, stops the removed brush colliding at
    /// once and queues the changed surfaces for the host; a refused edit changes nothing.
    #[test]
    fn a_live_world_edit_removes_collision_now_and_queues_its_surfaces() {
        let wall = Brush::cuboid(Vec3::new(50., -64., -64.), Vec3::new(60., 64., 64.), 1);
        let mut game = Gameplay::synthetic(World {
            brushes: vec![wall],
            ..Default::default()
        });
        let mut physics = Physics::new(&game.world);
        let ray = |p: &Physics| p.projectile_ray(Vec3::ZERO, Vec3::X * 200., &[]);
        assert!(ray(&physics).is_some());
        let refused = game.edit_world(&mut physics, |_| Err::<WorldChange, _>("no brush"));
        assert_eq!(refused, Err("no brush"));
        assert!(game.surface_edits.is_empty());
        let change = game.edit_world(&mut physics, |world| {
            world.brushes[0] = Brush {
                planes: Vec::new(),
                contents: 0,
            };
            Ok::<_, ()>(WorldChange {
                removed_brushes: vec![0],
                surfaces: vec![4, 7],
                ..Default::default()
            })
        });
        assert_eq!(change.unwrap().removed_brushes, [0]);
        physics.refresh_queries();
        assert!(ray(&physics).is_none());
        assert_eq!(game.surface_edits, [4, 7]);
        assert!(game.world.brushes[0].planes.is_empty());
        assert_eq!(game.world_copies, 0, "edited in place");
    }
}
