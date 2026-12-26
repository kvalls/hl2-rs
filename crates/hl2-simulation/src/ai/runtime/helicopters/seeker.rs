//! UpdateEnemy of what hunts beside the schedule actors, a hunter-chopper or an APC's gunner: the
//! best of those it hates and sees within its reach, else the one it had.

use crate::ai::relationships::Class;
use crate::ai::runtime::{center_z, eye_z, AiRuntime, Disposition, PlayerState, PLAYER};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

/// Who looks for an enemy, and how.
pub(in crate::ai::runtime) struct Seeker<'a> {
    pub id: usize,
    pub from: Vec3,
    pub reach: f32,
    /// The enemy it has not forgotten.
    pub remembers: Option<usize>,
    /// Whether it sees somebody with their eyes there.
    pub sees: &'a dyn Fn(usize, Vec3) -> bool,
}

/// Whom it finds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ai::runtime) struct Found {
    pub entity: usize,
    pub visible: bool,
}

impl AiRuntime {
    pub(in crate::ai::runtime) fn seek_enemy(
        &self,
        seeker: &Seeker,
        world: &World,
        scene: &Scene,
        player: PlayerState,
    ) -> Option<Found> {
        let precriminal = scene.globals.is_on("gordon_precriminal");
        let id = seeker.id;
        let class = self.npc_class(world, id, precriminal);
        let mut best: Option<(i32, f32, Found)> = None;
        let mut note = |priority: i32, entity: usize, center: Vec3, eyes: Vec3| {
            let far = center.distance(seeker.from);
            if !best.is_none_or(|(p, f, _)| priority > p || priority == p && far < f) {
                return;
            }
            let visible = far < seeker.reach && (seeker.sees)(entity, eyes);
            if visible || seeker.remembers == Some(entity) {
                best = Some((priority, far, Found { entity, visible }));
            }
        };
        let hates = match self.relationship_overrides.get(&(id, PLAYER)) {
            Some(disposition) => *disposition == Disposition::HT,
            None => self.hates(class, Class::Player),
        };
        if hates && !player.noclip && !player.dead {
            let priority = self.priority(class, Class::Player);
            note(priority, PLAYER, player.center(), player.eye());
        }
        for (other, e) in world.entities.iter().enumerate() {
            let state = &scene.states[other];
            if other == id
                || !crate::npc_makers::is_npc_class(e.class())
                || state.dead()
                || !state.visible
                || self.npc_disposition(world, id, other, precriminal) != Disposition::HT
            {
                continue;
            }
            let priority = self.priority(class, self.npc_class(world, other, precriminal));
            let at = |height: f32| state.origin + Vec3::Z * height;
            note(
                priority,
                other,
                at(center_z(world, other)),
                at(eye_z(world, other)),
            );
        }
        best.map(|(_, _, found)| found)
    }
}
