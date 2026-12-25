//! `func_breakable_surf` (Source SDK `game/server/func_breakablesurf.cpp` CBreakableSurface) as far as
//! the player's way needs it: a window is solid until something breaks it, and then he can pass.
//! In Source its panes go one by one after that. @OrbitalMan's PR #5 has them (`breakable_surf.rs`,
//! with their drawing); until it is merged this stands in and takes the whole window at once. What
//! is thrown against a window does not break it here.

use super::Scene;
use crate::player_damage::{DMG_BLAST, DMG_BULLET, DMG_CLUB, DMG_CRUSH, DMG_SLASH};
use crate::sounds::SoundRequest;
use modkit_core::{Entity, World};

/// SHATTERSURFACE_TILE, which neither blasts nor blades break.
fn is_tile(window: &Entity) -> bool {
    window.get("surfacetype").is_some_and(|v| v.trim() == "1")
}

impl Scene {
    /// TraceAttack and OnTakeDamage: whether `id` is a window.
    pub(crate) fn hit_window(
        &mut self,
        world: &World,
        id: usize,
        kind: u32,
        activator: usize,
    ) -> bool {
        let entity = &world.entities[id];
        if entity.class() != "func_breakable_surf" {
            return false;
        }
        let traced = kind & (DMG_BULLET | DMG_CLUB) != 0;
        let glass_only = kind & (DMG_BLAST | DMG_SLASH) != 0;
        if traced || kind == DMG_CRUSH || glass_only && !is_tile(entity) {
            self.break_window(world, id, activator);
        }
        true
    }

    /// The Shatter input breaks the whole window first, like Break.
    pub(super) fn window_input(
        &mut self,
        world: &World,
        id: usize,
        input: &str,
        activator: usize,
    ) -> bool {
        let breaks = matches!(input, "break" | "shatter");
        if breaks {
            self.break_window(world, id, activator);
        }
        breaks
    }

    /// Die: the break sound of what it is made of, OnBreak, and nothing solid is left.
    fn break_window(&mut self, world: &World, id: usize, activator: usize) {
        let tile = is_tile(&world.entities[id]);
        let material = (world.surface_materials).get(if tile { "tile" } else { "glass" });
        if let Some(sound) = material.and_then(|material| material.break_sound.clone()) {
            self.sounds.push(SoundRequest {
                origin: Some(self.brush_center(world, id)),
                ..sound.into()
            });
        }
        self.fire(id, "OnBreak", activator);
        self.remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use modkit_core::{Brush, BrushModel};

    fn window(surface: &str) -> World {
        let (mins, maxs) = (Vec3::new(98., -32., 0.), Vec3::new(102., 32., 96.));
        let keys = [
            ("classname", "func_breakable_surf"),
            ("model", "*1"),
            ("surfacetype", surface),
            ("OnBreak", "!self,FireUser1,,100,-1"),
        ];
        World {
            entities: vec![Entity {
                properties: keys.map(|(k, v)| (k.into(), v.into())).into(),
            }],
            brush_models: vec![BrushModel {
                id: 1,
                brushes: vec![Brush::cuboid(mins, maxs, 1)],
                mins,
                maxs,
                surfaces: Vec::new(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_window_stops_everything_until_it_breaks() {
        let world = window("0");
        assert!(crate::brush_solidity::solid(&world.entities[0]));
        assert!(crate::brush_solidity::takes_damage(&world.entities[0]));
        for (kind, glass, tile) in [
            (DMG_BULLET, true, true),
            (DMG_CLUB, true, true),
            (DMG_CRUSH, true, true),
            (DMG_BLAST, true, false),
            (DMG_SLASH, true, false),
            (0, false, false),
        ] {
            for (surface, breaks) in [("0", glass), ("1", tile)] {
                let world = window(surface);
                let mut scene = Scene::new(&world);
                assert!(scene.states[0].collides());
                assert!(scene.hit_window(&world, 0, kind, 7));
                assert_eq!(scene.states[0].collides(), !breaks, "{kind} {surface}");
                assert_eq!(scene.diagnostics.outputs_fired, u64::from(breaks));
            }
        }
    }
}
