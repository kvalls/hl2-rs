//! Voice emission, stereo panning + soundmixers.txt gain computation, and live player updates.
use super::{
    Audio, AudioTrace, MUTE_AMBIENT, SOUNDSCAPE_RANDOM, SoundPlayer, channels,
    distance_variant_key, mixer, wav_bytes,
};
use bevy::prelude::{Commands, Entity, Query, warn};
use hl2_simulation::sounds::{AmbientControl, SoundRequest};
use hl2_simulation::soundscapes::{Command as SoundscapeCommand, Params as SoundscapeParams};

pub(super) struct MixParams<'a> {
    pub spatial: Option<(glam::Vec3, f32)>,
    pub music: bool,
    pub ui: bool,
    pub path: &'a str,
    pub mix_class: &'a str,
    pub channel: i32,
    pub soundlevel: f32,
}

pub(super) struct PlayerUpdateCtx<'a, 'w, 's> {
    pub scene_time: f64,
    /// Entity states: a patch or ambient SourceEntityName follows its entity's origin.
    pub states: &'a [hl2_simulation::entities::State],
    pub gibs: &'a hl2_simulation::gibs::Gibs,
    pub listener: glam::Vec3,
    pub paused: bool,
    pub commands: &'a mut Commands<'w, 's>,
}

impl PlayerUpdateCtx<'_, '_, '_> {
    /// Where an emitter is now, for the patch that moves with it (CSoundPatch follows its entity).
    fn emitter_at(&self, emitter: u64) -> Option<glam::Vec3> {
        let id = usize::try_from(emitter).ok()?;
        if let Some(state) = self.states.get(id) {
            return (!state.killed).then(|| state.origin + glam::Vec3::Z * 64.);
        }
        let mut gibs = self.gibs.active.iter();
        gibs.find(|gib| gib.entity() == id).map(|gib| gib.position)
    }
}

#[derive(Clone)]
struct Wave {
    volume: f32,
    pitch: f32,
    spatial: Option<(glam::Vec3, f32)>,
    looped: bool,
    paused: bool,
    ambient: Option<usize>,
    soundscape: Option<u64>,
    dry_mix: bool,
    pcm: mixer::Pcm,
    trace_key: String,
    preset: Option<u16>,
    follows: Option<(usize, glam::Vec3)>,
}

/// The mixer's class of a sound's source.
fn mix_class(request: &SoundRequest, ambient: Option<usize>) -> &'static str {
    if request.actor.is_some() {
        "NPC"
    } else if request.origin.is_none() && ambient.is_none() && !request.ui {
        "Player"
    } else {
        ""
    }
}

/// Where a sound is now that began at `origin` (walking speakers and `SourceEntityName`).
fn follow_position(
    origin: glam::Vec3,
    follows: Option<(usize, glam::Vec3)>,
    states: &[hl2_simulation::entities::State],
) -> glam::Vec3 {
    follows
        .and_then(|(id, offset)| Some((states.get(id)?, offset)))
        .filter(|(state, _)| !state.killed)
        .map_or(origin, |(state, offset)| state.origin + offset)
}
impl Audio {
    pub(super) fn emit_world(
        &mut self,
        commands: &mut Commands,
        request: &SoundRequest,
        game: &mut crate::gameplay::Gameplay,
        paused: bool,
    ) -> Option<String> {
        let (volume, pitch, level) = self.library.draw_params(&request.name);
        let level = request.soundlevel.unwrap_or(level);
        let spatial = request.origin.map(|o| (o, level));
        let (path, dry_mix, pcm, trace_key) = self.resolve_wave_pcm(request, spatial)?;
        let volume = request.volume.unwrap_or(volume);
        let paused = paused && !request.ui;
        let actor = request.actor.as_ref().and_then(|a| a.entity);
        let follows = actor
            .and_then(|id| Some((id, game.scene.states.get(id)?)))
            .zip(request.origin)
            .map(|((id, state), origin)| (id, origin - state.origin));
        let wave = Wave {
            volume,
            pitch,
            spatial,
            looped: false,
            paused,
            ambient: None,
            soundscape: None,
            dry_mix,
            pcm,
            trace_key,
            preset: None,
            follows,
        };
        let mut swallow = false;
        let mut played = false;
        if let Some(origin) = request.origin.filter(|_| !request.ui) {
            let source = actor.or_else(|| {
                request
                    .emitter
                    .and_then(|id| usize::try_from(id).ok())
                    .filter(|&id| id < game.world.entities.len())
            });
            let scene = &mut game.scene;
            for speaker in scene.speakers(&game.world, source, origin, level) {
                if self
                    .start_wave(
                        commands,
                        request,
                        Wave {
                            volume: volume * speaker.gain,
                            spatial: Some((speaker.origin, level)),
                            preset: Some(speaker.preset),
                            follows: None,
                            ..wave.clone()
                        },
                    )
                    .is_some()
                {
                    scene.fire(speaker.mic, "OnRoutedSound", speaker.mic);
                    *self.speaker_plays.entry(speaker.preset).or_default() += 1;
                    swallow |= speaker.swallow;
                    played = true;
                }
            }
        }
        if !swallow {
            played |= self.start_wave(commands, request, wave).is_some();
        }
        played.then_some(path)
    }

    pub(super) fn sync_room(&mut self) {
        let id = if self.dsp_off {
            0
        } else {
            self.soundscape.dsp()
        };
        let preset = self.dsp.get(id);
        let volume = if self.muted || self.dsp_off {
            0.
        } else {
            self.soundscape.dsp_volume().unwrap_or(self.dsp_volume)
        };
        self.active_room = preset;
        let key = (preset.id, volume.to_bits());
        if key != self.last_room {
            self.last_room = key;
            self.mixer.set_room(preset, volume);
        }
    }

    pub(super) fn voice_gains(
        &mut self,
        volume: f32,
        listener: glam::Vec3,
        params: &MixParams<'_>,
    ) -> ([f32; 2], f32, bool, Option<(f32, f32)>) {
        let mut distance = None;
        let dist_gain = match params.spatial {
            Some((origin, soundlevel)) if soundlevel > 0. => {
                let d = listener.distance(origin);
                distance = Some(d);
                hl2_simulation::sounds::dist_gain(soundlevel, d)
            }
            _ => 1.,
        };
        let (pan, fold_mono) = match params.spatial {
            Some((origin, soundlevel)) if soundlevel > 0. => {
                let (fwd, right, up) = self.listener_basis;
                (
                    hl2_simulation::sounds::spatial::speaker_pan(listener, fwd, right, up, origin),
                    true,
                )
            }
            _ => ([1., 1.], false),
        };
        let group_gain = if params.ui {
            1.
        } else {
            self.mixers.gain(
                self.soundscape.soundmixer(),
                params.path,
                params.mix_class,
                params.channel,
                params.soundlevel,
            )
        };
        let room_send = if params.ui || params.music || self.muted {
            0.
        } else {
            hl2_simulation::sounds::dsp::send_gain(&self.active_room, distance, params.soundlevel)
        };
        let base = (volume * dist_gain).clamp(0., 1.);
        let scale = base * group_gain * self.mix(params.music);
        let [pre_l, pre_r] = [scale * pan[0], scale * pan[1]];
        let _ = self.output(pre_l.max(pre_r));
        (
            [pre_l * self.global_volume, pre_r * self.global_volume],
            room_send,
            fold_mono,
            distance.map(|d| (d, base)),
        )
    }

    pub(super) fn start_gains(
        &mut self,
        volume: f32,
        params: &MixParams<'_>,
    ) -> ([f32; 2], f32, bool) {
        let (gains, room_send, fold_mono, _) = self.voice_gains(volume, self.listener, params);
        (gains, room_send, fold_mono)
    }

    fn apply_mix(
        &mut self,
        sink: &mixer::Voice,
        volume: f32,
        spatial: Option<(glam::Vec3, f32)>,
        player: &SoundPlayer,
        listener: glam::Vec3,
    ) -> Option<(f32, f32)> {
        let (gains, room_send, _, reported) = self.voice_gains(
            volume,
            listener,
            &MixParams {
                spatial,
                music: player.music,
                ui: player.ui,
                path: &player.path,
                mix_class: player.mix_class,
                channel: player.channel,
                soundlevel: player.soundlevel,
            },
        );
        sink.set_gains(gains);
        sink.set_room_send(room_send);
        reported
    }

    fn resolve_wave_pcm(
        &mut self,
        request: &SoundRequest,
        spatial: Option<(glam::Vec3, f32)>,
    ) -> Option<(String, bool, mixer::Pcm, String)> {
        let wave = match self.library.resolve_wave(request) {
            Ok(wave) => wave,
            Err(error) => {
                warn!("sound request failed: {error:#}");
                self.library
                    .errors
                    .insert(request.name.clone(), format!("{error:#}"));
                self.failed += 1;
                return None;
            }
        };
        let path = wave.path;
        // A distance-variant wave plays the premix for the listener's distance at the start
        // (unpositioned requests are at the listener: the near channel).
        let variant = self.library.distance_variant(&path).then(|| {
            let distance = spatial.map_or(0., |(origin, _)| self.listener.distance(origin));
            distance_variant_key(&path, distance)
        });
        let variant = variant.filter(|key| self.waves.contains_key(key));
        let Some(pcm) = variant
            .as_ref()
            .and_then(|key| self.waves.get(key))
            .or_else(|| self.waves.get(&path))
            .cloned()
        else {
            self.library.errors.entry(path).or_insert_with(|| {
                "cue variant was not preloaded; no file reads are allowed in playback systems"
                    .into()
            });
            self.failed += 1;
            return None;
        };
        let trace_key = variant.unwrap_or_else(|| path.clone());
        Some((path, wave.dry_mix, pcm, trace_key))
    }

    pub(super) fn handle_ambient_control(
        &mut self,
        commands: &mut Commands,
        control: AmbientControl,
        players: &Query<(Entity, &SoundPlayer, Option<&mixer::Voice>)>,
        states: &[hl2_simulation::entities::State],
        captions: &mut Vec<hl2_ui::closecaption::Request>,
        (paused, player_pos): (bool, glam::Vec3),
    ) {
        let despawn_owned = |commands: &mut Commands, id: usize| {
            for (entity, p, _) in players {
                if p.ambient == Some(id) {
                    commands.entity(entity).try_despawn();
                }
            }
        };
        match control {
            AmbientControl::Stop(id) => {
                self.ambient_overrides.remove(&id);
                despawn_owned(commands, id);
            }
            AmbientControl::Change { id, volume, pitch } => {
                self.ambient_overrides.insert(id, (volume, pitch));
                let speed = super::wav::playback_speed(pitch);
                for (_, p, voice) in players {
                    if p.ambient == Some(id)
                        && let Some(voice) = voice
                    {
                        voice.set_speed(speed);
                    }
                }
            }
            AmbientControl::Play { id, volume, pitch } => {
                self.ambient_overrides.insert(id, (volume, pitch));
                despawn_owned(commands, id);
                if let Some(mut ambient) = self.ambient.get(&id).cloned()
                    && (volume > 0. || ambient.fadein)
                    && !MUTE_AMBIENT.load(std::sync::atomic::Ordering::Relaxed)
                {
                    if let Some(src) = ambient
                        .source_entity
                        .and_then(|s| states.get(s))
                        .filter(|s| !s.killed)
                    {
                        ambient.spatial.0 = glam::Vec3::from_array(src.origin.to_array());
                    }
                    if let Some(path) = self.emit(
                        commands,
                        &ambient.request,
                        ambient.looped,
                        (volume, pitch, Some(ambient.spatial)),
                        (paused, Some(id), None),
                    ) {
                        // EmitAmbientSound captions the start of the sound, at any distance.
                        captions.extend(self.caption(
                            &ambient.request,
                            &path,
                            None,
                            (None, player_pos),
                        ));
                    }
                }
            }
        }
    }

    pub(super) fn emit(
        &mut self,
        commands: &mut Commands,
        request: &SoundRequest,
        looped: bool,
        (volume, pitch, spatial): (f32, f32, Option<(glam::Vec3, f32)>),
        (paused, ambient, soundscape): (bool, Option<usize>, Option<u64>),
    ) -> Option<String> {
        let spatial = spatial.map(|(at, level)| (at, request.soundlevel.unwrap_or(level)));
        let (path, dry_mix, pcm, trace_key) = self.resolve_wave_pcm(request, spatial)?;
        // A looping channel replays only a wave that marks its loop (scrape patches can draw
        // one-shot impact waves).
        let looped = looped
            && self
                .library
                .decoded
                .get(&path)
                .is_none_or(|wave| wave.loops);
        self.start_wave(
            commands,
            request,
            Wave {
                volume,
                pitch,
                spatial,
                looped,
                paused,
                ambient,
                soundscape,
                dry_mix,
                pcm,
                trace_key,
                preset: None,
                follows: None,
            },
        )?;
        Some(path)
    }
    fn start_wave(
        &mut self,
        commands: &mut Commands,
        request: &SoundRequest,
        wave: Wave,
    ) -> Option<()> {
        let Wave {
            pcm,
            trace_key,
            dry_mix,
            preset,
            volume,
            pitch,
            spatial,
            looped,
            paused,
            ambient,
            soundscape,
            follows,
        } = wave;
        // Positioned channels use their own soundlevel; others the script's.
        let soundlevel =
            spatial.map_or_else(|| self.library.params(&request.name).soundlevel, |s| s.1);
        let music = hl2_simulation::sounds::is_music(dry_mix, soundlevel);
        let channel = request
            .channel
            .unwrap_or_else(|| self.library.params(&request.name).channel);
        let channel = if preset.is_some() {
            channels::CHAN_STATIC
        } else {
            channel
        };
        let statics = ambient.is_some() || soundscape.is_some() || channel == channels::CHAN_STATIC;
        let claim = self.claim(commands, request, statics, channel)?;
        let mix_class = mix_class(request, ambient);
        let (gains, room_send, fold_mono) = self.start_gains(
            volume,
            &MixParams {
                spatial,
                music,
                ui: request.ui,
                path: &trace_key,
                mix_class,
                channel,
                soundlevel,
            },
        );
        let filter = preset
            .filter(|_| !self.dsp_off)
            .and_then(|id| super::speaker::Filter::new(self.dsp.speaker(id)));
        let voice = self.mixer.play_filtered(
            pcm,
            filter,
            mixer::Start {
                looped,
                gains,
                room_send,
                fold_mono,
                speed: super::wav::playback_speed(pitch),
                paused,
            },
        );
        let follows = follows.or_else(|| {
            ambient
                .and_then(|id| self.ambient.get(&id)?.source_entity)
                .map(|id| (id, glam::Vec3::ZERO))
        });
        let key = request.emitter.map(|e| (e, request.name.clone()));
        let player = commands
            .spawn((
                crate::campaign::MapOwned,
                SoundPlayer {
                    // The premix key for distance variants (traces show the mix chosen).
                    path: trace_key,
                    queued_frame: self.frame,
                    observed: false,
                    volume,
                    spatial,
                    ambient,
                    follows,
                    soundscape,
                    mix_class,
                    channel,
                    soundlevel,
                    music,
                    ui: request.ui,
                    emitter: key.clone(),
                    patch: request.patch.is_some(),
                },
                voice,
            ))
            .id();
        if let Some(key) = key {
            self.emitters.add(player, key);
        }
        self.record(claim, player);
        self.requested += 1;
        Some(())
    }

    /// A VOX sentence request ("!NAME" or "#GROUP"), rendered from preloaded words. The
    /// engine captions a sentence when its channel starts (VOX_LoadSound's `closecaption`,
    /// through the client's EmitCloseCaption): no script caption flag and no caption radius,
    /// only the server's audibility for who hears it.
    pub(super) fn emit_sentence(
        &mut self,
        commands: &mut Commands,
        request: &SoundRequest,
        paused: bool,
        captions: &mut Vec<hl2_ui::closecaption::Request>,
    ) -> Option<String> {
        let Some((path, pcm)) = self.vox.render(&request.name) else {
            self.library
                .errors
                .insert(request.name.clone(), "unknown VOX sentence".into());
            self.failed += 1;
            return None;
        };
        let caption = self
            .vox
            .caption(&path, pcm.len() as f32 / super::wav::BACKEND_RATE as f32);
        let wav = match wav_bytes(&pcm, 1) {
            Ok(wav) => wav,
            Err(error) => {
                self.library.errors.insert(path, format!("{error:#}"));
                self.failed += 1;
                return None;
            }
        };
        // NPC sentences (CAI_Sentence) use the class's SentenceParameters script entry
        // for volume and soundlevel and play at the speaker; the suit's are unspatialized.
        let parameters = hl2_simulation::ai::runtime::sentence_parameters(&request.name)
            .map(|cue| self.library.draw_params(cue));
        let volume = request.volume.or(parameters.map(|p| p.0)).unwrap_or(1.);
        let spatial = request
            .origin
            .zip(parameters)
            .map(|(origin, (_, _, soundlevel))| (origin, soundlevel));
        // EmitSentence speaks on CHAN_VOICE.
        let claim = self.claim(commands, request, false, channels::CHAN_VOICE)?;
        let pcm = mixer::Pcm::parse(wav.into())?;
        let soundlevel = spatial.map_or(0., |s| s.1);
        let mix_class = mix_class(request, None);
        let (gains, room_send, fold_mono) = self.start_gains(
            volume,
            &MixParams {
                spatial,
                music: false,
                ui: request.ui,
                path: &path,
                mix_class,
                channel: channels::CHAN_VOICE,
                soundlevel,
            },
        );
        let start = mixer::Start {
            looped: false,
            gains,
            room_send,
            fold_mono,
            speed: 1.,
            paused,
        };
        let voice = self.mixer.play(pcm, start);
        let player = commands
            .spawn((
                crate::campaign::MapOwned,
                SoundPlayer {
                    path: path.clone(),
                    queued_frame: self.frame,
                    observed: false,
                    volume,
                    spatial,
                    ambient: None,
                    follows: None,
                    soundscape: None,
                    mix_class,
                    channel: channels::CHAN_VOICE,
                    soundlevel,
                    music: false,
                    ui: request.ui,
                    emitter: None,
                    patch: false,
                },
                voice,
            ))
            .id();
        self.record(claim, player);
        self.requested += 1;
        if let Some((token, duration)) = caption {
            captions.push(hl2_ui::closecaption::Request {
                token,
                duration,
                from_player: false,
                gender: None,
            });
        }
        Some(path)
    }

    pub(super) fn tick_soundscape(
        &mut self,
        commands: &mut Commands,
        mut trace: Option<&mut AudioTrace>,
        params: Option<&SoundscapeParams>,
        (now, paused): (f64, bool),
        view: (glam::Vec3, glam::Vec3, glam::Vec3),
        owned: &[(Entity, Option<usize>, Option<u64>)],
    ) {
        let dt = self
            .soundscape_time
            .map_or(0., |t| (now - t).max(0.) as f32);
        self.soundscape_time = Some(now);
        let operations = self
            .soundscape
            .update(&self.soundscapes, params, now, dt, view);
        self.sync_room();
        let mute = MUTE_AMBIENT.load(std::sync::atomic::Ordering::Relaxed);
        for operation in operations {
            if let Some(trace) = trace.as_deref_mut() {
                trace.write(
                    serde_json::json!({"event":"soundscape","operation":format!("{operation:?}"),
                    "frame":self.frame,"scene_time":now}),
                );
            }
            match operation {
                SoundscapeCommand::StartLoop {
                    handle,
                    wave,
                    volume,
                    pitch,
                    spatial,
                } => {
                    self.soundscape_volumes.insert(handle, volume);
                    if !mute {
                        self.emit(
                            commands,
                            &wave.into(),
                            true,
                            (volume, pitch, spatial),
                            (paused, None, Some(handle)),
                        );
                    }
                }
                SoundscapeCommand::LoopVolume { handle, volume } => {
                    self.soundscape_volumes.insert(handle, volume);
                }
                SoundscapeCommand::StopLoop { handle } => {
                    self.soundscape_volumes.remove(&handle);
                    for (entity, _, owner) in owned {
                        if owner == &Some(handle) {
                            commands.entity(*entity).try_despawn();
                        }
                    }
                }
                SoundscapeCommand::Play {
                    wave,
                    volume,
                    pitch,
                    spatial,
                } => {
                    self.soundscape_plays += 1;
                    if mute {
                        continue;
                    }
                    // Soundscape sounds are ambient sounds: static channels.
                    self.emit(
                        commands,
                        &wave.into(),
                        false,
                        (volume, pitch.max(1.), spatial),
                        (paused, None, Some(SOUNDSCAPE_RANDOM)),
                    );
                }
            }
        }
    }

    /// The sounds and scripts that could not be loaded, with the reason.
    pub(crate) fn errors(&self) -> &std::collections::BTreeMap<String, String> {
        &self.library.errors
    }

    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"ready":self.ready,"preparation_ms":self.preparation_ms,"preloaded_waves":self.waves.len(),"preloaded_bytes":self.bytes,"referenced_cues":self.cues,
            "speaker_plays":self.speaker_plays,"requested":self.requested,"started_sinks":self.started,"failed_requests":self.failed,"capacity_rejections":self.capacity_rejections,
            "pending_sinks":self.pending_sinks,"active_sinks":self.active_sinks,"peak_sinks":self.peak_sinks,"peak_empty_sinks":self.peak_empty_sinks,"paused_sinks":self.paused_sinks,
            "pause_changes":self.pause_changes,"resume_changes":self.resume_changes,"spatial":self.spatial,
            "channels":{"dynamic":self.channels.playing().0,"static":self.channels.playing().1},"mixer_voices":self.mixer.voices(),"muted":self.muted,"peak_output":self.peak_output,
            "variants":self.library.variants_played,"decoded":self.library.decoded,"errors":self.library.errors,
            "soundscape":{"definitions":self.soundscapes.len(),"active":self.soundscape.active(),"started":self.soundscape.started,
                "loops":self.soundscape.loops(),"random_plays":self.soundscape_plays,"unknown":self.soundscape.unknown,
                "dsp":{"preset":self.active_room.id,"volume":f32::from_bits(self.last_room.1)}},
            "vox":{"sentences":self.vox.sentences.len(),"words":self.vox.words.len(),"played":self.vox.played,"errors":self.vox.errors},
            "mixing":"stereo speaker panning, scripts/soundmixers.txt, soundscape room DSP (scripts/dsp_presets.txt), and physics scrapes applied"})
    }
}

pub(super) fn update_player(
    entity: Entity,
    player: &SoundPlayer,
    sink: Option<&mixer::Voice>,
    audio: &mut Audio,
    ctx: &mut PlayerUpdateCtx<'_, '_, '_>,
) {
    // CSoundPatch: the envelope drives volume and pitch (scene time, so pause holds), and the
    // sound ends with it.
    let key = player.emitter.as_ref().filter(|_| player.patch);
    if let Some(key) = key {
        let sample = audio.patches.get_mut(key).and_then(|envelope| {
            let sample = envelope.sample(ctx.scene_time);
            (!envelope.stopped).then_some(sample)
        });
        let Some((volume, pitch)) = sample else {
            audio.patches.remove(key);
            ctx.commands.entity(entity).try_despawn();
            return;
        };
        let spatial = (player.spatial)
            .map(|(origin, soundlevel)| (ctx.emitter_at(key.0).unwrap_or(origin), soundlevel));
        if let Some(sink) = sink {
            audio.apply_mix(sink, volume, spatial, player, ctx.listener);
            sink.set_speed(super::wav::playback_speed(pitch));
        }
    } else if let Some(sink) = sink {
        let ambient_override = player
            .ambient
            .and_then(|id| audio.ambient_overrides.get(&id).copied());
        let base = ambient_override.map_or_else(
            || {
                player
                    .soundscape
                    .and_then(|h| audio.soundscape_volumes.get(&h).copied())
                    .unwrap_or(player.volume)
            },
            |(vol, _)| vol,
        );
        if let Some((_, pitch)) = ambient_override {
            sink.set_speed(super::wav::playback_speed(pitch));
        }
        let spatial = player.spatial.map(|(origin, soundlevel)| {
            (
                follow_position(origin, player.follows, ctx.states),
                soundlevel,
            )
        });
        if let Some((distance, level)) = audio.apply_mix(sink, base, spatial, player, ctx.listener)
        {
            audio.spatial.push((player.path.clone(), distance, level));
        }
    }
    if let Some(sink) = sink.filter(|_| !player.ui) {
        sink.set_paused(ctx.paused);
    }
}

#[cfg(test)]
mod tests {
    use super::follow_position;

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
        assert_eq!(follow_position(began, follows, &scene.states), at);
        assert_eq!(follow_position(began, None, &scene.states), began);
        scene.states[0].killed = true;
        assert_eq!(follow_position(began, follows, &scene.states), began);
    }
}
