//! The engine of a car on wheels (the sound states of SDK server/vehicle_baseserver.cpp): which
//! sound of its script plays, by throttle and speed, and what crashes and skids add to it.

use super::crash::crash_sound;
use crate::sounds::{channels, entity_emitter, PatchOp, SoundRequest};
use source_assets::vehicle_script::VehicleSounds;

/// How long a loop fades when another one takes over (StopLoopingSound).
const FADE: f32 = 0.25;
/// DEFAULT_SKID_THRESHOLD, in/s, and the part of its speed a car slides before it squeals.
const SKID: f32 = 10.;
const SKID_PART: f32 = 0.15;
const SKID_SOUND: &str = "skid_normalfriction";

/// sound_states, but for the ones of a boost and of water in the engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Off,
    Start,
    Idle,
    Gear(usize),
    /// Back into a gear from less throttle.
    Resume(usize),
    Reverse,
    Slowdown,
}

/// What the car does this tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heard {
    pub time: f64,
    pub dt: f32,
    pub throttle: bool,
    pub reverse: bool,
    /// Its speed as a part of the top speed, 0 to 1, from whole miles per hour.
    pub share: f32,
    /// Along the car and of its fastest sliding tire, in/s.
    pub speed: f32,
    pub skid: f32,
}

#[derive(Clone, Debug, Default)]
pub struct EngineSound {
    state: State,
    since: f64,
    /// The least time in this state.
    least: f32,
    /// The part of the top speed as the engine follows it, and the gear that belongs to it.
    share: f32,
    gear: usize,
    /// The speed of the last look for a crash.
    before: f32,
    playing: Option<String>,
    skids: bool,
}

impl EngineSound {
    pub fn runs(&self) -> bool {
        self.state != State::Off
    }

    /// SoundUpdate; the first one starts the engine.
    pub fn update(
        &mut self,
        id: usize,
        sounds: &VehicleSounds,
        heard: Heard,
        out: &mut Vec<SoundRequest>,
    ) {
        self.shift(sounds, &heard);
        let crashed = self.crashes(id, sounds, &heard, out);
        let next = if crashed {
            State::Idle
        } else {
            self.next(&heard)
        };
        if next != self.state {
            self.enter(id, next, sounds, &heard, out);
        }
        self.skid(id, sounds, &heard, out);
    }

    /// SoundShutdown: the engine goes off without a sound of its own.
    pub fn stop(&mut self, id: usize, sounds: &VehicleSounds, out: &mut Vec<SoundRequest>) {
        if self.runs() {
            self.play(id, None, 0., out);
            self.squeal(id, sounds, false, out);
        }
        *self = Self::default();
    }

    /// The gear by the speed, which the engine follows only slowly and only under throttle.
    fn shift(&mut self, sounds: &VehicleSounds, heard: &Heard) {
        if let Some(gear) = sounds.gears.get(self.gear) {
            if heard.share > self.share {
                let step = heard.dt * gear.approach_factor;
                let gain = if heard.throttle {
                    (heard.share - self.share).min(step)
                } else {
                    0.
                };
                self.share += gain;
            } else {
                self.share = heard.share;
            }
        }
        let reached = |gear: &source_assets::vehicle_script::SoundGear| self.share > gear.min_speed;
        self.gear = sounds.gears.iter().rposition(reached).unwrap_or(self.gear);
        if heard.reverse {
            self.gear = 0;
        }
    }

    /// CheckCrash, in the states that drive.
    fn crashes(
        &mut self,
        id: usize,
        sounds: &VehicleSounds,
        heard: &Heard,
        out: &mut Vec<SoundRequest>,
    ) -> bool {
        use State::{Gear, Resume, Reverse, Slowdown};
        if !matches!(self.state, Gear(_) | Resume(_) | Reverse | Slowdown) {
            return false;
        }
        let before = std::mem::replace(&mut self.before, heard.speed);
        let sound = crash_sound(sounds, self.gear, before, heard.speed);
        out.extend(sound.map(|name| from_car(id, name)));
        sound.is_some()
    }

    /// SoundState_ChooseState.
    fn next(&self, heard: &Heard) -> State {
        use State::{Gear, Idle, Off, Resume, Reverse, Slowdown, Start};
        let settled = heard.time - self.since > f64::from(self.least);
        let throttle = heard.throttle;
        let by_gear = |gear: usize| match gear {
            0 if heard.reverse => Reverse,
            gear => Gear(gear),
        };
        match self.state {
            Off => Start,
            Start if settled || throttle => Idle,
            Idle if settled && throttle => by_gear(0),
            Gear(0) | Resume(0) if settled && !throttle || heard.reverse => Idle,
            Gear(0) | Resume(0) if self.gear > 0 => Gear(1),
            Gear(1..) | Resume(1..) if settled && !throttle => Slowdown,
            Gear(1) | Resume(1) if self.gear != 1 => by_gear(self.gear),
            Gear(gear @ (2 | 3)) | Resume(gear @ (2 | 3)) if settled && self.gear != gear => {
                by_gear(self.gear)
            }
            Reverse if settled && !heard.reverse => Slowdown,
            Slowdown if throttle && heard.reverse => Reverse,
            Slowdown if throttle => Resume(self.gear),
            Slowdown if self.gear == 0 => Idle,
            state => state,
        }
    }

    /// SoundState_OnNewState.
    fn enter(
        &mut self,
        id: usize,
        state: State,
        sounds: &VehicleSounds,
        heard: &Heard,
        out: &mut Vec<SoundRequest>,
    ) {
        (self.state, self.since) = (state, heard.time);
        if state == State::Idle {
            self.before = 0.;
        }
        let name = match state {
            State::Off => return,
            State::Start => "SS_START_IDLE".to_owned(),
            State::Idle => "SS_IDLE".to_owned(),
            State::Gear(gear) => format!("SS_GEAR_{gear}"),
            State::Resume(gear) => format!("SS_GEAR_{gear}_RESUME"),
            State::Reverse => "SS_REVERSE".to_owned(),
            State::Slowdown if self.gear < 2 => "SS_SLOWDOWN".to_owned(),
            State::Slowdown => "SS_SLOWDOWN_HIGHSPEED".to_owned(),
        };
        let sound = sounds.states.get(&name);
        self.least = sound.map_or(0., |sound| sound.min_time);
        let sound = sound.map(|sound| sound.sound.clone());
        self.play(id, sound.filter(|name| !name.is_empty()), FADE, out);
    }

    /// PlayLoopingSound: the same sound goes on, another one starts while the last fades.
    fn play(&mut self, id: usize, name: Option<String>, fade: f32, out: &mut Vec<SoundRequest>) {
        if name == self.playing {
            return;
        }
        let patch = |name: &str, op| SoundRequest {
            channel: channels::raw(name, channels::STATIC),
            ..SoundRequest::patch(name, entity_emitter(id), op)
        };
        if let Some(last) = self.playing.take() {
            out.push(patch(&last, PatchOp::FadeOut { seconds: fade }));
        }
        if let Some(name) = &name {
            let (volume, pitch) = (1., 100.);
            out.push(patch(name, PatchOp::Play { volume, pitch }));
        }
        self.playing = name;
    }

    /// The tires squeal when they slide by more than a part of the speed.
    fn skid(
        &mut self,
        id: usize,
        sounds: &VehicleSounds,
        heard: &Heard,
        out: &mut Vec<SoundRequest>,
    ) {
        let part = if self.skids {
            SKID
        } else {
            heard.speed * SKID_PART
        };
        let least = if part < SKID {
            let slow = (0., SKID / SKID_PART);
            super::remap_clamped(heard.speed.abs(), slow, (SKID * 8., SKID))
        } else {
            part
        };
        self.squeal(id, sounds, heard.skid > least, out);
    }

    fn squeal(&mut self, id: usize, sounds: &VehicleSounds, on: bool, out: &mut Vec<SoundRequest>) {
        if std::mem::replace(&mut self.skids, on) == on {
            return;
        }
        if let Some(name) = sounds.others.get(SKID_SOUND) {
            out.push(if on {
                SoundRequest {
                    channel: channels::raw(name, channels::VOICE),
                    ..from_car(id, name)
                }
            } else {
                SoundRequest::stop(name, entity_emitter(id))
            });
        }
    }
}

fn from_car(id: usize, name: &str) -> SoundRequest {
    SoundRequest {
        emitter: Some(entity_emitter(id)),
        ..name.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use source_assets::vehicle_script::{CrashSound, SoundGear, StateSound};

    fn sounds() -> VehicleSounds {
        let gear = |min_speed: f32, max_speed: f32| SoundGear {
            min_speed,
            max_speed,
            approach_factor: 1.,
        };
        let state = |name: &str, sound: &str, min_time: f32| {
            let sound = sound.to_owned();
            (name.to_owned(), StateSound { sound, min_time })
        };
        VehicleSounds {
            gears: vec![gear(0., 0.1), gear(0.1, 0.2), gear(0.2, 1.)],
            states: [
                state("SS_START_IDLE", "start", 0.),
                state("SS_IDLE", "idle", 0.),
                state("SS_GEAR_0", "idle", 0.2),
                state("SS_GEAR_1", "idle", 0.2),
                state("SS_GEAR_2", "fast", 1.),
                state("SS_GEAR_2_RESUME", "again", 2.5),
                state("SS_SLOWDOWN_HIGHSPEED", "off", 0.),
                state("SS_REVERSE", "back", 0.7),
            ]
            .into(),
            crashes: vec![CrashSound {
                min_speed: 350.,
                min_speed_change: 250.,
                gear_limit: 0,
                sound: "crash".into(),
            }],
            others: [(SKID_SOUND.to_owned(), "skid".to_owned())].into(),
        }
    }

    /// Lets the engine run for `seconds`; what started to play in that time.
    fn run(engine: &mut EngineSound, now: &mut f64, seconds: f64, heard: Heard) -> Vec<String> {
        let (sounds, mut out) = (sounds(), Vec::new());
        let end = *now + seconds;
        while *now < end {
            *now += 0.015;
            let heard = Heard {
                time: *now,
                dt: 0.015,
                ..heard
            };
            engine.update(7, &sounds, heard, &mut out);
        }
        let starts = |r: &SoundRequest| !matches!(r.patch, Some(PatchOp::FadeOut { .. }));
        out.iter()
            .filter(|r| starts(r))
            .map(|r| r.name.clone())
            .collect()
    }

    #[test]
    fn raw_skids_use_voice_without_overriding_named_skids_or_crashes() {
        let mut engine = EngineSound::default();
        let mut cues = sounds();
        let mut out = Vec::new();
        engine.squeal(3, &cues, true, &mut out);
        engine.squeal(3, &cues, false, &mut out);
        let raw = "test/skid.wav";
        cues.others.insert(SKID_SOUND.into(), raw.into());
        engine.squeal(3, &cues, true, &mut out);
        engine.squeal(3, &cues, false, &mut out);
        assert_eq!(out[0].channel, None);
        assert_eq!(out[2].channel, Some(2));
        assert!(out[3].stop);
        assert_eq!(out[3].emitter, out[2].emitter);
        assert_eq!(out[3].name, raw);
        assert_eq!(from_car(3, raw).channel, None);
    }

    #[test]
    fn engine_crossfades_keep_script_channels_and_use_static_for_raw_waves() {
        let mut engine = EngineSound::default();
        let mut out = Vec::new();
        engine.play(7, Some("Engine.Idle".into()), 0.1, &mut out);
        engine.play(7, Some("*engine/fast.WAV".into()), 0.2, &mut out);
        engine.play(7, None, 0.3, &mut out);
        let channels: Vec<_> = out.iter().map(|r| r.channel).collect();
        assert_eq!(channels, [None, None, Some(6), Some(6)]);
        assert_eq!(out[1].patch, Some(PatchOp::FadeOut { seconds: 0.2 }));
        assert_eq!(out[3].patch, Some(PatchOp::FadeOut { seconds: 0.3 }));
    }

    #[test]
    fn it_starts_idles_and_goes_up_and_down_the_gears() {
        let (mut engine, mut now) = (EngineSound::default(), 10.);
        assert_eq!(
            run(&mut engine, &mut now, 1., Heard::default()),
            ["start", "idle"]
        );
        let fast = Heard {
            throttle: true,
            share: 0.9,
            speed: 500.,
            ..Heard::default()
        };
        // Both low gears have the sound of the idling engine, which goes on.
        assert_eq!(run(&mut engine, &mut now, 2., fast), ["fast"]);
        let rolls = Heard {
            throttle: false,
            ..fast
        };
        assert_eq!(run(&mut engine, &mut now, 0.5, rolls), ["off"]);
        assert_eq!(run(&mut engine, &mut now, 0.5, fast), ["again"]);
    }

    #[test]
    fn it_drives_back_with_its_own_sound_and_a_crash_sends_it_back_to_idle() {
        let (mut engine, mut now) = (EngineSound::default(), 10.);
        run(&mut engine, &mut now, 1., Heard::default());
        let back = Heard {
            throttle: true,
            reverse: true,
            speed: -100.,
            ..Heard::default()
        };
        assert_eq!(run(&mut engine, &mut now, 1., back), ["back"]);
        let wall = Heard { speed: 0., ..back };
        let fast = Heard {
            speed: -500.,
            ..back
        };
        run(&mut engine, &mut now, 1., fast);
        let heard = run(&mut engine, &mut now, 0.03, wall);
        assert!(
            heard.starts_with(&["crash".into(), "idle".into()]),
            "{heard:?}"
        );
    }

    #[test]
    fn its_tires_squeal_once_per_slide() {
        let (mut engine, mut now) = (EngineSound::default(), 10.);
        run(&mut engine, &mut now, 1., Heard::default());
        let slides = Heard {
            speed: 300.,
            skid: 60.,
            ..Heard::default()
        };
        assert_eq!(run(&mut engine, &mut now, 1., slides), ["skid"]);
        assert!(engine.skids);
        let grips = Heard { skid: 5., ..slides };
        run(&mut engine, &mut now, 0.1, grips);
        assert!(!engine.skids);
    }
}
