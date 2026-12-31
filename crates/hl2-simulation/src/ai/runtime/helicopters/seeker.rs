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
        // Only a visible candidate can rule out a lower-ranked sighting.
        let mut best: Option<(i32, f32, Found)> = None;
        let mut fallback = None;
        let mut note = |priority: i32, entity: usize, center: Vec3, eyes: Vec3| {
            let far = center.distance(seeker.from);
            if !best.is_none_or(|(p, f, _)| priority > p || priority == p && far < f) {
                return;
            }
            let visible = far < seeker.reach && (seeker.sees)(entity, eyes);
            let found = Found { entity, visible };
            if visible {
                best = Some((priority, far, found));
            } else if seeker.remembers == Some(entity) {
                fallback = Some(found);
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
        best.map(|(_, _, found)| found).or(fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::entity;
    use super::{AiRuntime, PlayerState, Scene, Seeker, Vec3, World};

    #[test]
    fn a_nearer_memory_is_only_a_fallback_in_either_visit_order() {
        let world = World {
            entities: vec![
                entity(&[("classname", "npc_helicopter")]),
                entity(&[("classname", "npc_antlion")]),
                entity(&[("classname", "npc_antlion")]),
            ],
            ..Default::default()
        };
        let ai = AiRuntime::new(&world, None);
        let player = PlayerState {
            noclip: true,
            ..Default::default()
        };
        for (near, far) in [(1, 2), (2, 1)] {
            let mut scene = Scene::new(&world);
            scene.states[near].origin = Vec3::X * 100.;
            scene.states[far].origin = Vec3::X * 300.;
            let find = |scene: &Scene, sees: &dyn Fn(usize, Vec3) -> bool| {
                let seeker = Seeker {
                    id: 0,
                    from: Vec3::ZERO,
                    reach: 1000.,
                    remembers: Some(near),
                    sees,
                };
                ai.seek_enemy(&seeker, &world, scene, player)
                    .map(|found| (found.entity, found.visible))
            };
            assert_eq!(find(&scene, &|id, _| id == far), Some((far, true)));
            assert_eq!(find(&scene, &|_, _| true), Some((near, true)));
            assert_eq!(find(&scene, &|_, _| false), Some((near, false)));
            scene.states[near].visible = false;
            assert_eq!(find(&scene, &|_, _| false), None);
        }
    }
}
