//! Whom a scene's actor names stand for. A scene may start in the tick that creates its actor
//! (d1_trainstation_05's Alyx comes from a template maker as lcs_alyxgreet04 starts), so every
//! event looks its actor up again while there is none, or once the one found has died (SDK
//! sceneentity.cpp CSceneEntity::FindNamedActor).
use super::super::{glob, resolve_target_slot, scene_actor_class, Scene};
use modkit_core::World;
use source_assets::scenes::{ChoreoScene, Event};

impl Scene {
    /// The actor of an event about to start, kept for the scene's later events; none when
    /// nothing alive has its name, and the event does not run.
    pub(super) fn find_event_actor(
        &self,
        world: &World,
        scene: usize,
        data: &ChoreoScene,
        event: &Event,
        actors: &mut [Option<usize>],
    ) {
        let Some(actor) = event.actor else { return };
        if actors[actor].is_none_or(|kept| self.states[kept].dead()) {
            // `!activator` stays whoever started the scene.
            let started_by = actors[actor].unwrap_or(usize::MAX);
            actors[actor] = self.scene_actor(world, scene, &data.actors[actor].name, started_by);
        }
    }

    /// Every actor-class entity a scene actor name can resolve to, including killed and
    /// template-pending ones (`!activator` is unknown before playback and resolves to none).
    pub(super) fn scene_actor_candidates(
        &self,
        world: &World,
        scene: usize,
        name: &str,
    ) -> Vec<usize> {
        let name = resolve_target_slot(world, scene, name).to_lowercase();
        world
            .entities
            .iter()
            .enumerate()
            .filter(|(_, entity)| {
                scene_actor_class(entity.class())
                    && entity
                        .get("targetname")
                        .is_some_and(|target| glob(&name, &target.to_lowercase()))
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// The first entity the actor name stands for.
    pub(in crate::entities) fn scene_actor(
        &self,
        world: &World,
        scene: usize,
        name: &str,
        activator: usize,
    ) -> Option<usize> {
        let name = resolve_target_slot(world, scene, name);
        if name.eq_ignore_ascii_case("!activator") {
            return (activator < self.states.len()).then_some(activator);
        }
        world
            .entities
            .iter()
            .enumerate()
            .find(|(id, entity)| {
                !self.states[*id].killed
                    && scene_actor_class(entity.class())
                    && entity
                        .get("targetname")
                        .is_some_and(|target| glob(&name.to_lowercase(), &target.to_lowercase()))
            })
            .map(|(id, _)| id)
    }
}
