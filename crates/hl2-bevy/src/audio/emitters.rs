//! The voices of emitters: what `CBaseEntity::StopSound(name)` ends, and what the sound patches of
//! `CSoundEnvelopeController` start, shape and destroy.
use super::{Audio, SOUND_PATCH_CAPTION_LENGTH};
use bevy::prelude::{Commands, Entity};
use hl2_simulation::physics_scrapes::ScrapeCue;
use hl2_simulation::sounds::{PatchEnvelope, PatchOp, SoundRequest};

/// An emitter's handle and the cue it plays.
pub(super) type Key = (u64, String);

/// The voices that play for an emitter, also those that this frame's requests have just started: a
/// later request of the same frame ends them too.
#[derive(Default)]
pub(super) struct Emitters(Vec<(Entity, Key)>);

impl Emitters {
    pub fn add(&mut self, voice: Entity, key: Key) {
        self.0.push((voice, key));
    }

    /// Forgets the voices that have ended.
    pub fn retain(&mut self, live: impl Fn(Entity) -> bool) {
        self.0.retain(|(voice, _)| live(*voice));
    }

    fn end(&mut self, commands: &mut Commands, key: &Key) {
        self.0.retain(|(voice, owner)| {
            let stays = owner != key;
            if !stays {
                commands.entity(*voice).try_despawn();
            }
            stays
        });
    }
}

/// When and where a request is heard.
#[derive(Clone, Copy)]
pub(super) struct Heard {
    pub time: f64,
    pub paused: bool,
    pub player: glam::Vec3,
}

impl Audio {
    /// `StopSound` and the operations of sound patches. False: an ordinary sound, still to play.
    pub(super) fn emitter_request(
        &mut self,
        commands: &mut Commands,
        request: &SoundRequest,
        heard: Heard,
        captions: &mut Vec<hl2_ui::closecaption::Request>,
    ) -> bool {
        let Some(emitter) = request.emitter else {
            return false;
        };
        if !request.stop && request.patch.is_none() {
            return false;
        }
        let key = (emitter, request.name.clone());
        match request.patch.filter(|_| !request.stop) {
            None | Some(PatchOp::Destroy) => self.end_voices(commands, &key),
            Some(PatchOp::Play { volume, pitch }) => {
                self.end_voices(commands, &key);
                let envelope = PatchEnvelope::new(volume, pitch, heard.time);
                self.patches.insert(key, envelope);
                let soundlevel = self.library.draw_params(&request.name).2;
                let spatial = request.origin.map(|o| (o, soundlevel));
                // The patch loops (SoundCreate on a looping wave; cue points are not read, so
                // the wave is assumed to loop).
                let path = self.emit(
                    commands,
                    request,
                    true,
                    (volume, pitch.max(1.), spatial),
                    (heard.paused, None, None),
                );
                // CSoundPatch::StartSound captions the script name.
                let length = Some(SOUND_PATCH_CAPTION_LENGTH);
                captions.extend(path.and_then(|path| {
                    self.caption(request, &path, length, (request.origin, heard.player))
                }));
            }
            Some(op) => {
                if let Some(envelope) = self.patches.get_mut(&key) {
                    envelope.apply(op, heard.time);
                }
            }
        }
        true
    }

    fn end_voices(&mut self, commands: &mut Commands, key: &Key) {
        self.emitters.end(commands, key);
        self.patches.remove(key);
    }

    /// The simulation decides when something scrapes; how loud and how high that is stands in the
    /// sound scripts, which are the host's. Told once per map.
    pub(super) fn teach_scrapes(&self, game: &mut crate::gameplay::Gameplay) {
        if game.scene.scrapes.knows_cues() {
            return;
        }
        let cues = game.impacts.required_scrape_cues().map(|cue| {
            let script = self.library.params(&cue);
            let volume = script.volume;
            let pitch = script.pitch_range;
            (cue, ScrapeCue { volume, pitch })
        });
        let cues = cues.collect::<Vec<_>>();
        game.scene.scrapes.learn(cues);
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    const LOOP: &str = "test/loop.wav";

    /// One second of silence as the mixer takes it.
    fn wave() -> std::sync::Arc<[u8]> {
        let data = vec![0u8; BACKEND_RATE as usize * 2];
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend_from_slice(&BACKEND_RATE.to_le_bytes());
        wav.extend_from_slice(&(BACKEND_RATE * 2).to_le_bytes());
        wav.extend_from_slice(b"\x02\0\x10\0data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        wav.into()
    }

    /// A map whose one sound loops.
    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<Assets<mixer::MixerStream>>()
            .init_resource::<GlobalVolume>()
            .insert_resource(crate::gameplay::Gameplay::synthetic(Default::default()))
            .insert_resource(crate::simulation::Simulation::new(
                &Default::default(),
                glam::Vec3::ZERO,
                0.,
                0.,
                false,
                vec![],
            ));
        let start = |mut commands: Commands, mut streams: ResMut<Assets<mixer::MixerStream>>| {
            let mut prepared = PreparedAudio::silent();
            prepared.ready = true;
            for path in [LOOP, "sound/test/loop.wav"] {
                prepared.waves.push((path.into(), wave()));
            }
            install(&mut commands, &mut streams, prepared, true);
        };
        app.world_mut().run_system_once(start).unwrap();
        app
    }

    const PLAY: PatchOp = PatchOp::Play {
        volume: 0.5,
        pitch: 100.,
    };

    fn patch(emitter: u64, op: PatchOp) -> SoundRequest {
        SoundRequest::patch(LOOP, emitter, op)
    }

    fn stop(emitter: u64) -> SoundRequest {
        SoundRequest {
            emitter: Some(emitter),
            stop: true,
            ..LOOP.into()
        }
    }

    /// Plays one frame's requests; the emitters whose voices are there after it.
    fn frame(app: &mut App, requests: Vec<SoundRequest>) -> Vec<u64> {
        let mut game = app.world_mut().resource_mut::<crate::gameplay::Gameplay>();
        game.sound_requests.extend(requests);
        app.world_mut().run_system_once(queue).unwrap();
        app.world_mut().run_system_once(observe).unwrap();
        let mut voices = app.world_mut().query::<&SoundPlayer>();
        let mut heard: Vec<u64> = voices
            .iter(app.world())
            .filter_map(|voice| voice.emitter.as_ref().map(|key| key.0))
            .collect();
        heard.sort_unstable();
        heard
    }

    #[test]
    fn a_dry_world_wave_reaches_its_channel_instead_of_the_sentence_player() {
        assert!(is_sentence("#GROUP"));
        assert!(is_sentence("!SENTENCE"));
        assert!(!is_sentence("#motor.Mp3"));
        let mut app = app();
        let request = SoundRequest {
            emitter: Some(7),
            channel: Some(channels::CHAN_STATIC),
            ..format!("#{LOOP}").into()
        };
        assert_eq!(frame(&mut app, vec![request]), [7]);
        let audio = app.world().resource::<Audio>();
        assert!(audio.library.errors.is_empty());
        assert_eq!(audio.channels.playing(), (0, 1));
    }

    #[test]
    fn stopping_one_repeated_flight_keeps_the_launcher_and_the_other_missile() {
        let mut app = app();
        let sound = |id, channel| SoundRequest {
            emitter: Some(id),
            channel: Some(channel),
            ..LOOP.into()
        };
        let requests = vec![sound(7, 1), sound(8, 4), sound(9, 4), sound(8, 4), stop(8)];
        assert_eq!(frame(&mut app, requests), [7, 9]);
        assert_eq!(frame(&mut app, Vec::new()), [7, 9]);
        assert_eq!(app.world().resource::<Audio>().channels.playing(), (2, 0));
    }

    #[test]
    fn a_raw_patch_keeps_the_callers_channel() {
        let mut app = app();
        let mut train = patch(7, PLAY);
        train.channel = Some(channels::CHAN_STATIC);
        assert_eq!(frame(&mut app, vec![train, patch(8, PLAY)]), [7, 8]);
        let mut voices = app.world_mut().query::<&SoundPlayer>();
        let mut by_emitter: Vec<_> = voices
            .iter(app.world())
            .map(|voice| (voice.emitter.as_ref().unwrap().0, voice.channel))
            .collect();
        by_emitter.sort_unstable();
        assert_eq!(
            by_emitter,
            [(7, channels::CHAN_STATIC), (8, channels::CHAN_AUTO)]
        );
        assert_eq!(app.world().resource::<Audio>().channels.playing(), (1, 1));
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn installed_manhack_engine_patches_share_an_emitter_on_two_static_channels() {
        let root = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount(&root).unwrap();
        let mut app = app();
        let mut audio = app.world_mut().resource_mut::<Audio>();
        audio.library = Library::new(&vfs);
        // Only the script and its alternatives come from the game. Keep playback silent.
        let silence = audio.waves[LOOP].clone();
        let engines = ["NPC_Manhack.EngineSound1", "NPC_Manhack.EngineSound2"];
        for cue in engines {
            for path in audio.library.all_alternatives(cue).unwrap() {
                audio.waves.insert(path, silence.clone());
            }
        }
        let requests = engines.map(|cue| SoundRequest::patch(cue, 7, PLAY));
        assert_eq!(frame(&mut app, requests.into()), [7, 7]);
        assert_eq!(app.world().resource::<Audio>().channels.playing(), (0, 2));
        let end = SoundRequest::patch(engines[0], 7, PatchOp::Destroy);
        assert_eq!(frame(&mut app, vec![end]), [7]);
        let mut voices = app.world_mut().query::<&SoundPlayer>();
        let other = voices.single(app.world()).unwrap();
        assert_eq!(other.emitter.as_ref().unwrap().1, engines[1]);
        assert_eq!(other.channel, channels::CHAN_STATIC);
    }

    #[test]
    fn a_patch_that_starts_and_ends_in_one_frame_leaves_no_voice() {
        for (requests, left) in [
            (vec![patch(7, PLAY)], vec![7]),
            (vec![patch(7, PLAY), patch(7, PatchOp::Destroy)], vec![]),
            (vec![patch(7, PLAY), stop(7)], vec![]),
            (vec![patch(7, PLAY), patch(7, PLAY)], vec![7]),
            (
                vec![patch(7, PLAY), patch(7, PatchOp::Destroy), patch(7, PLAY)],
                vec![7],
            ),
            // Another emitter's voice is its own.
            (
                vec![patch(7, PLAY), patch(8, PLAY), patch(7, PatchOp::Destroy)],
                vec![8],
            ),
        ] {
            let mut app = app();
            let case = format!("{requests:?}");
            assert_eq!(frame(&mut app, requests), left, "{case}");
            assert_eq!(frame(&mut app, vec![]), left, "a frame later: {case}");
            let audio = app.world().resource::<Audio>();
            assert_eq!(audio.library.errors.len(), 0, "{:?}", audio.library.errors);
            assert_eq!(audio.patches.len(), left.len());
        }
    }

    #[test]
    fn a_patch_ends_in_a_later_frame_and_never_outlives_its_envelope() {
        let mut app = app();
        assert_eq!(
            frame(&mut app, vec![patch(7, PLAY), patch(8, PLAY)]),
            [7, 8]
        );
        assert_eq!(frame(&mut app, vec![patch(7, PatchOp::Destroy)]), [8]);
        // Whatever took the envelope: the voice does not play on as an ordinary sound.
        app.world_mut().resource_mut::<Audio>().patches.clear();
        assert_eq!(frame(&mut app, vec![]), [0u64; 0]);
    }
}
