//! What the map hears of its physics constraints after they carried out its orders.

use crate::entities::Scene;
use crate::physics::Physics;
use crate::sounds::SoundRequest;
use modkit_core::World;

impl Scene {
    /// CPhysConstraint::OnBreak: `breaksound`, the output OnBreak, and the constraint is gone. One
    /// that the map removes (Kill) lets go without a word, and one of a template is made when its
    /// template spawns it.
    pub(super) fn hear_constraints(&mut self, world: &World, physics: &mut Physics) {
        for (id, at) in physics.take_broken() {
            let sound = (world.entities.get(id)).and_then(|e| e.get("breaksound"));
            if let Some(sound) = sound.map(str::trim).filter(|s| !s.is_empty()) {
                self.sounds.push(SoundRequest {
                    origin: Some(at),
                    ..sound.into()
                });
            }
            self.fire(id, "OnBreak", id);
            if let Some(state) = self.states.get_mut(id) {
                state.killed = true;
            }
        }
        for id in physics.constraint_ids() {
            let gone = self.states.get(id).is_none_or(|state| state.killed);
            if !gone {
                physics.spawn_constraint(world, id);
            } else if self.template_pending(id) {
                physics.await_constraint(id);
            } else {
                physics.remove_constraint(id);
            }
        }
    }
}
