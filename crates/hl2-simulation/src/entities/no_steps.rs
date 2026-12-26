//! trigger_playermovement (SDK triggers.cpp CTriggerPlayerMovement): inside it the player climbs no
//! steps by walking against them, and does not stand up by himself (m_bAllowAutoMovement).

use super::{number, Scene, PLAYER};
use modkit_core::World;

/// SF_TRIGGER_MOVE_AUTODISABLE, and SF_TRIGGER_ONLY_PLAYER_ALLY_NPCS, which old maps have instead.
const NO_AUTO_MOVEMENT: u32 = 0x80 | 0x10;

impl Scene {
    /// The trigger's touch: whether the player is in it.
    pub(super) fn trigger_playermovement(&mut self, world: &World, id: usize) {
        let flags = number(self.ent(world, id), "spawnflags", 0.) as u32;
        let inside = self.states[id].touchers.contains(&PLAYER);
        if inside && flags & NO_AUTO_MOVEMENT != 0 {
            self.parts.no_steps.insert(id);
        } else {
            self.parts.no_steps.remove(&id);
        }
    }
    /// Whether the player walks up steps where he is.
    pub fn player_steps_up(&self) -> bool {
        let holds = |id: &usize| self.states.get(*id).is_some_and(|s| !s.killed);
        !self.parts.no_steps.iter().any(holds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use modkit_core::{Brush, BrushModel, Entity};

    #[test]
    fn the_player_climbs_no_steps_inside_the_trigger() {
        let trigger = [
            ("classname", "trigger_playermovement"),
            ("targetname", "plank"),
            ("model", "*1"),
            ("spawnflags", "129"),
        ];
        let world = World {
            entities: vec![Entity {
                properties: trigger.map(|(k, v)| (k.into(), v.into())).into(),
            }],
            brush_models: vec![BrushModel {
                id: 1,
                brushes: vec![Brush::cuboid(Vec3::splat(-100.), Vec3::splat(100.), 0)],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let steps_at = |scene: &mut Scene, feet: Vec3| {
            scene.tick(&world, feet, 0.015);
            scene.player_steps_up()
        };
        assert!(!steps_at(&mut scene, Vec3::ZERO));
        assert!(steps_at(&mut scene, Vec3::X * 500.));
        assert!(!steps_at(&mut scene, Vec3::ZERO));
        scene.send_named("plank", "Kill", "", 0.);
        assert!(steps_at(&mut scene, Vec3::ZERO));
    }
}
