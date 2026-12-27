//! The ragdoll pieces of props that broke this tick.
use super::Gameplay;
use glam::Vec3;
use hl2_simulation::{ai::spawn, gibs::render_key, physics::Physics};

impl Gameplay {
    pub(super) fn spawn_ragdoll_gibs(&mut self, physics: &mut Physics) {
        for gib in std::mem::take(&mut self.gibs.ragdolls) {
            // A skin that no prop started the map with falls back to the first one.
            let template = [gib.skin, 0].into_iter().find_map(|skin| {
                let label = spawn::gib_label(&render_key(&gib.model, skin));
                spawn::templates(&self.world, &label).first().copied()
            });
            let id = template.and_then(|template| {
                self.create_from_template(template, Vec3::ZERO, 0., &[], physics)
                    .ok()
            });
            let world = &self.world;
            let scene = &mut self.scene;
            let ragdolls = &mut self.ragdolls;
            if id.is_some_and(|id| ragdolls.spawn_prop_gib(world, scene, physics, id, &gib)) {
                continue;
            }
            self.gibs.skip(&gib.model);
            if let Some(id) = id {
                scene.states[id].killed = true;
                scene.states[id].visible = false;
            }
        }
    }
}
