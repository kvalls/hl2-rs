//! Scenes that characters play by themselves: a talker rule's answer with its voice, face and
//! gestures (SDK sceneentity.cpp InstancedScriptedScene and CInstancedSceneEntity). Such a scene
//! runs under its speaker's own id, which no map scene has, and is gone when it ends or he dies.
use super::super::{Choreography, Playback, Scene};
use modkit_core::World;
use source_assets::scenes::{ChoreoScene, Event, EventType};
use std::sync::Arc;

/// A remark that a running scene's actors are asked for: one of them makes it, if the talker
/// rules have one for him and his part leaves the time.
#[derive(Clone, Debug)]
pub(crate) struct Interjection {
    pub scene: usize,
    pub concept: String,
    pub actors: Vec<usize>,
}

impl Scene {
    /// `speaker` plays the scene of the file `path`, instead of the one he may be playing.
    pub(crate) fn play_spoken(
        &mut self,
        world: &World,
        speaker: usize,
        path: &str,
        data: Arc<ChoreoScene>,
    ) {
        self.cancel_choreography(speaker);
        let mut scene = Choreography::new(data);
        scene.spoken = Some(path.to_owned());
        self.choreography.insert(speaker, scene);
        self.start_choreography(world, speaker, usize::MAX);
    }

    /// CInstancedSceneEntity::FindNamedActor: the speaker for the only actor of his scene and
    /// for "!self".
    pub(super) fn spoken_actor(scene: usize, data: &Choreography, name: &str) -> Option<usize> {
        let his = data.data.actors.len() == 1 || name.eq_ignore_ascii_case("!self");
        (data.spoken.is_some() && his).then_some(scene)
    }

    /// The scenes that run with `actor` in them.
    fn running_with(&self, actor: usize) -> impl Iterator<Item = (&Choreography, &Playback)> {
        self.choreography.values().filter_map(move |scene| {
            let play = scene.playback.as_ref()?;
            let runs = play.pause.is_none() && play.actors.contains(&Some(actor));
            runs.then_some((scene, play))
        })
    }

    /// IsRunningScriptedSceneAndNotPaused: he does not start to talk by himself.
    pub(crate) fn in_running_scene(&self, actor: usize) -> bool {
        self.running_with(actor).next().is_some()
    }

    /// IsRunningScriptedSceneWithSpeechAndNotPaused: a line of a running scene is still to come,
    /// and he does not answer the player.
    pub(crate) fn scene_words_due(&self, actor: usize) -> bool {
        self.running_with(actor).any(|(scene, play)| {
            scene.data.events.iter().any(|event| {
                event.kind == EventType::Speak && play.elapsed < f64::from(event.start)
            })
        })
    }

    /// A line of a running scene is being spoken by `actor`.
    pub(crate) fn speaks_in_scene(&self, actor: usize) -> bool {
        self.running_with(actor).any(|(scene, play)| {
            scene.data.events.iter().any(|event| {
                event.kind == EventType::Speak
                    && event.covers(play.elapsed)
                    && event.actor.is_some_and(|a| play.actors[a] == Some(actor))
            })
        })
    }

    /// CSceneEntity::InputInterjectResponse: the AI finds who has something to say.
    pub(in crate::entities) fn ask_for_interjection(&mut self, scene: usize, concept: &str) {
        let running = self.choreography.get(&scene);
        let Some(play) = running.and_then(|s| s.playback.as_ref()) else {
            return;
        };
        let mut actors: Vec<usize> = play.actors.iter().flatten().copied().collect();
        actors.retain(|&actor| !self.states[actor].dead());
        self.scene_actors.interjection = Some(Interjection {
            scene,
            concept: concept.trim().to_owned(),
            actors,
        });
    }

    pub(crate) fn take_interjection(&mut self) -> Option<Interjection> {
        self.scene_actors.interjection.take()
    }

    /// A PERMIT_RESPONSES event begins.
    pub(super) fn permit_answers(&mut self, actor: Option<usize>, event: &Event) {
        if let Some(actor) = actor {
            let seconds = event.end.unwrap_or(event.start) - event.start;
            let until = self.time + f64::from(seconds);
            self.scene_actors.answers_until.insert(actor, until);
        }
    }

    /// CBaseFlex::PermitResponse: his part leaves time for an answer of so many seconds.
    pub(crate) fn permits_answer(&self, actor: usize, seconds: f64) -> bool {
        let until = self.scene_actors.answers_until.get(&actor);
        until.is_some_and(|until| self.time + seconds <= *until)
    }

    /// The file of the scene `actor` plays by himself.
    pub fn spoken_scene(&self, actor: usize) -> Option<&str> {
        let scene = self.choreography.get(&actor)?;
        scene.playback.as_ref()?;
        scene.spoken.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use modkit_core::Entity;
    use source_assets::scenes::Actor;

    /// `actor` says one line at 0.3 s of a second.
    fn line(actor: &str) -> Arc<ChoreoScene> {
        let mut scene = ChoreoScene::of_gesture("npc_citizen.ow01");
        scene.actors.push(Actor {
            name: actor.to_owned(),
            channels: Vec::new(),
        });
        let event = &mut scene.events[0];
        (event.kind, event.actor) = (EventType::Speak, Some(0));
        (event.start, event.end) = (0.3, Some(1.));
        Arc::new(scene)
    }

    #[test]
    fn a_scene_of_his_own_plays_at_its_speaker_and_is_gone_with_its_end() {
        let man = |name: &str, x: &str| Entity {
            properties: [
                ("classname", "npc_citizen"),
                ("targetname", name),
                ("origin", x),
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .into(),
        };
        let world = World {
            entities: vec![man("citizen", "0 0 0"), man("other", "500 0 0")],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let run = |scene: &mut Scene, ticks: usize| {
            for _ in 0..ticks {
                scene.tick(&world, Vec3::splat(9000.), 0.015);
            }
        };
        // The file names another citizen: the only actor of the scene is who plays it.
        scene.play_spoken(&world, 1, "a.vcd", line("citizen"));
        assert!(scene.in_running_scene(1) && !scene.in_running_scene(0));
        assert!(scene.scene_words_due(1));
        assert_eq!(scene.spoken_scene(1), Some("a.vcd"));
        run(&mut scene, 30);
        let sounds = std::mem::take(&mut scene.sounds);
        assert_eq!(sounds.len(), 1);
        assert_eq!(sounds[0].actor.as_ref().unwrap().entity, Some(1));
        assert!(!scene.scene_words_due(1), "said");
        // Another answer takes the place of the one he gives.
        scene.play_spoken(&world, 1, "b.vcd", line("!self"));
        assert_eq!(scene.spoken_scene(1), Some("b.vcd"));
        run(&mut scene, 80);
        assert!(scene.choreography.is_empty() && !scene.in_running_scene(1));
        // The dead do not go on.
        scene.play_spoken(&world, 0, "a.vcd", line("citizen"));
        scene.states[0].corpse = true;
        scene.sounds.clear();
        run(&mut scene, 40);
        assert!(scene.sounds.is_empty() && scene.choreography.is_empty());
    }
}
