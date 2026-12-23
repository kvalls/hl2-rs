//! A sound at its place: at whoever makes it, and through the env_microphones that hear it at their
//! speakers (SDK game/server/envmicrophone.cpp, routed as @OrbitalMan does in `Scene::speakers`).
use super::{Audio, Owner, SoundRequest};
use bevy::prelude::{default, Commands};

/// An entity's sound goes where the entity goes: its id and the sound's offset from its origin.
pub(super) type Follows = (usize, glam::Vec3);

/// Where a sound is now that began at `origin`.
pub(super) fn position(
    origin: glam::Vec3,
    follows: Option<Follows>,
    states: &[hl2_simulation::entities::State],
) -> glam::Vec3 {
    follows
        .and_then(|(id, offset)| Some((states.get(id)?, offset)))
        .filter(|(state, _)| !state.killed)
        .map_or(origin, |(state, offset)| state.origin + offset)
}

impl Audio {
    /// EmitSound: script volume and pitch drawn per emission unless the caller set the volume;
    /// positioned requests use the script soundlevel for distance gain.
    pub(super) fn emit_placed(
        &mut self,
        commands: &mut Commands,
        request: &SoundRequest,
        game: &mut crate::gameplay::Gameplay,
        paused: bool,
    ) -> Option<String> {
        let (volume, pitch, soundlevel) = self.library.draw_params(&request.name);
        let volume = request.volume.unwrap_or(volume);
        let paused = paused && !request.ui;
        let actor = request.actor.as_ref().and_then(|a| a.entity);
        let speakers = request.origin.filter(|_| !request.ui).map(|origin| {
            let emitter = request.emitter.and_then(|id| usize::try_from(id).ok());
            let source = actor.or(emitter.filter(|&id| id < game.world.entities.len()));
            let scene = &game.scene;
            scene.speakers(&game.world, source, origin, soundlevel)
        });
        let speakers = speakers.unwrap_or_default();
        let mut played = None;
        if !speakers.iter().any(|s| s.swallow) {
            let state = actor.and_then(|id| Some((id, game.scene.states.get(id)?)));
            let owner = Owner {
                paused,
                follows: state
                    .zip(request.origin)
                    .map(|((id, state), origin)| (id, origin - state.origin)),
                ..default()
            };
            let spatial = request.origin.map(|o| (o, soundlevel));
            played = self.emit(commands, request, false, (volume, pitch, spatial), owner);
        }
        for speaker in speakers {
            // The same wave as at the source; stopping that one leaves the speaker's running.
            let relayed = SoundRequest {
                name: played.clone().unwrap_or_else(|| request.name.clone()),
                emitter: None,
                ..request.clone()
            };
            let at = (
                volume * speaker.gain,
                pitch,
                Some((speaker.origin, soundlevel)),
            );
            let owner = Owner {
                paused,
                ..default()
            };
            if let Some(path) = self.emit(commands, &relayed, false, at, owner) {
                game.scene.fire(speaker.mic, "OnRoutedSound", speaker.mic);
                played = Some(path);
            }
        }
        played
    }
}

#[cfg(test)]
mod tests {
    use super::position;

    #[test]
    fn a_walking_speakers_voice_goes_with_it() {
        let world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "npc_citizen".into()),
                    ("origin".into(), "100 0 0".into()),
                ],
            }],
            ..Default::default()
        };
        let mut scene = hl2_simulation::entities::Scene::new(&world);
        let began = glam::Vec3::new(100., 0., 64.);
        let follows = Some((0, glam::Vec3::Z * 64.));
        scene.states[0].origin.x = 300.;
        let at = glam::Vec3::new(300., 0., 64.);
        assert_eq!(position(began, follows, &scene.states), at);
        assert_eq!(position(began, None, &scene.states), began);
        scene.states[0].killed = true;
        assert_eq!(position(began, follows, &scene.states), began);
    }
}
