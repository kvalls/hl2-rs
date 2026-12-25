//! What the airboat sounds like to its driver (`CPropAirboat::UpdateSound`): the motor, the fan
//! by throttle and speed, and the water under the pontoons.

use glam::Vec3;

use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use crate::vehicles::remap_clamped;

const START: &str = "Airboat_engine_start";
const STOP: &str = "Airboat_engine_stop";
const ENGINE: &str = "Airboat_engine_idle";
const FAN: &str = "Airboat_fan_idle";
const FAN_FAST: &str = "Airboat_fan_fullthrottle";
const WATER_STILL: &str = "Airboat_water_stopped";
const WATER_FAST: &str = "Airboat_water_fast";
const SPLASH: &str = "Airboat_impact_splash";
const SMACK: &str = "Airboat_impact_hard";

/// Every sound of the boat, for the host to prepare.
pub const SOUNDS: &[&str] = &[
    // The installed script's crash sounds.
    "ATV_impact_medium",
    "ATV_impact_heavy",
    START,
    STOP,
    ENGINE,
    FAN,
    FAN_FAST,
    WATER_STILL,
    WATER_FAST,
    SPLASH,
    SMACK,
    super::gun::LOOP,
    super::gun::REV_DOWN,
    // Nowhere to get out.
    "HL2Player.UseDeny",
];

const ENGINE_VOLUME: (f32, f32) = (0.22, 0.62);
const ENGINE_PITCH: (f32, f32) = (80., 140.);
/// The motor's first loop starts loud and is quieter this many seconds later.
const DUCK: f32 = 4.;
const FAN_VOLUME: f32 = 0.82;
/// From this part of the top speed on, the fan of full speed takes over.
const FAST: f32 = 0.8;

/// One looping sound. The library is told again only what has changed.
#[derive(Clone, Debug)]
struct Loop {
    cue: &'static str,
    volume: f32,
    pitch: f32,
    playing: bool,
}

impl Loop {
    const fn new(cue: &'static str) -> Self {
        Self {
            cue,
            volume: 0.,
            pitch: 100.,
            playing: false,
        }
    }

    fn send(&self, id: usize, op: PatchOp, out: &mut Vec<SoundRequest>) {
        out.push(SoundRequest::patch(self.cue, entity_emitter(id), op));
    }

    fn volume(&mut self, id: usize, volume: f32, seconds: f32, out: &mut Vec<SoundRequest>) {
        if !self.playing {
            if volume <= 0. {
                return;
            }
            self.playing = true;
            let (volume, pitch) = (0., self.pitch);
            self.send(id, PatchOp::Play { volume, pitch }, out);
        }
        let last = volume == 0. && self.volume != 0.;
        if (volume - self.volume).abs() > 0.01 || last {
            self.volume = volume;
            self.send(id, PatchOp::Volume { volume, seconds }, out);
        }
    }

    fn pitch(&mut self, id: usize, pitch: f32, seconds: f32, out: &mut Vec<SoundRequest>) {
        if (pitch - self.pitch).abs() > 0.5 {
            self.pitch = pitch;
            if self.playing {
                self.send(id, PatchOp::Pitch { pitch, seconds }, out);
            }
        }
    }

    fn stop(&mut self, id: usize, out: &mut Vec<SoundRequest>) {
        if std::mem::take(&mut self.playing) {
            self.send(id, PatchOp::Destroy, out);
        }
        *self = Self::new(self.cue);
    }
}

/// What the sounds follow.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heard {
    pub time: f64,
    /// Speed as a part of the top speed, 0 to 1, from whole miles per hour.
    pub speed: f32,
    pub throttle: f32,
    pub velocity: Vec3,
    pub in_water: bool,
}

#[derive(Clone, Debug)]
pub struct Noise {
    engine: Loop,
    fan: Loop,
    fan_fast: Loop,
    water_still: Loop,
    water_fast: Loop,
    /// When the start sound gives way to the motor's loop, and when that has become quiet.
    idle_at: f64,
    ducked_at: f64,
    fan_ducked: bool,
    was_in_water: bool,
    /// When the lapping of the water next changes.
    lapping_at: f64,
    random: u32,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            engine: Loop::new(ENGINE),
            fan: Loop::new(FAN),
            fan_fast: Loop::new(FAN_FAST),
            water_still: Loop::new(WATER_STILL),
            water_fast: Loop::new(WATER_FAST),
            idle_at: 0.,
            ducked_at: 0.,
            fan_ducked: false,
            was_in_water: false,
            lapping_at: 0.,
            random: 1,
        }
    }
}

impl Noise {
    /// `EnterVehicle`: the start sound, and the loop as it ends.
    pub fn start(&mut self, now: f64, start_length: f32, out: &mut Vec<SoundRequest>) {
        out.push(START.into());
        self.idle_at = now + f64::from(start_length) - 0.1;
    }

    /// `ExitVehicle`: the motor dies away as loud as it last was.
    pub fn stop(&mut self, id: usize, out: &mut Vec<SoundRequest>) {
        out.push(SoundRequest {
            volume: Some(self.engine.volume),
            ..STOP.into()
        });
        let loops = [
            &mut self.engine,
            &mut self.fan,
            &mut self.fan_fast,
            &mut self.water_still,
            &mut self.water_fast,
        ];
        for sound in loops {
            sound.stop(id, out);
        }
        self.fan_ducked = false;
    }

    pub fn update(&mut self, id: usize, heard: Heard, out: &mut Vec<SoundRequest>) {
        self.engine_sound(id, heard, out);
        self.fan_sound(id, heard, out);
        self.water_sound(id, heard, out);
    }

    fn engine_sound(&mut self, id: usize, heard: Heard, out: &mut Vec<SoundRequest>) {
        let engine = &mut self.engine;
        if !engine.playing {
            if heard.time > self.idle_at {
                engine.playing = true;
                let (volume, pitch) = (ENGINE_VOLUME.1, 100.);
                engine.send(id, PatchOp::Play { volume, pitch }, out);
                engine.volume(id, ENGINE_VOLUME.0, DUCK, out);
                engine.pitch(id, ENGINE_PITCH.0, DUCK, out);
                self.ducked_at = heard.time + f64::from(DUCK);
            }
        } else if heard.time > self.ducked_at {
            engine.volume(id, mix(ENGINE_VOLUME, heard.speed), 0., out);
            engine.pitch(id, mix(ENGINE_PITCH, heard.speed), 0., out);
        }
    }

    fn fan_sound(&mut self, id: usize, heard: Heard, out: &mut Vec<SoundRequest>) {
        let throttle = heard.throttle.abs();
        if heard.speed >= FAST {
            // The one fades into the other over a second; at first the slow one is ducked.
            let part = remap_clamped(heard.speed, (FAST, 1.), (0., 1.));
            if !std::mem::replace(&mut self.fan_ducked, true) {
                self.fan.volume(id, ENGINE_VOLUME.0, 2., out);
            } else {
                self.fan.volume(id, FAN_VOLUME * (1. - part), 1., out);
            }
            self.fan_fast.volume(id, FAN_VOLUME * part, 1., out);
        } else {
            self.fan_ducked = false;
            self.fan.volume(id, FAN_VOLUME * throttle, 0.25, out);
            self.fan_fast.volume(id, 0., 0., out);
        }
        self.fan.pitch(id, 100. * (throttle + 0.2), 0.25, out);
    }

    fn water_sound(&mut self, id: usize, heard: Heard, out: &mut Vec<SoundRequest>) {
        let was_in_water = std::mem::replace(&mut self.was_in_water, heard.in_water);
        if !heard.in_water {
            self.water_still.volume(id, 0., 0., out);
            self.water_fast.volume(id, 0., 0., out);
            return;
        }
        // Fell or ran into it: a splash, and a smack when it came down hard.
        if !was_in_water && heard.velocity.abs().max_element() > 400. {
            out.push(SPLASH.into());
            if heard.velocity.z.abs() > 200. {
                out.push(SMACK.into());
            }
        }
        if heard.speed > 0.1 {
            self.water_still.volume(id, 0., 1., out);
        } else if self.water_still.volume == 0. {
            self.water_still.volume(id, 1., 2., out);
            self.lapping_at = heard.time + f64::from(self.roll(1., 3.));
        } else if heard.time > self.lapping_at {
            let (volume, pitch) = (self.roll(0.2, 1.), self.roll(90., 110.));
            let (louder, higher) = (self.roll(1., 3.), self.roll(1., 3.));
            self.water_still.volume(id, volume, louder, out);
            self.water_still.pitch(id, pitch, higher, out);
            self.lapping_at = heard.time + f64::from(self.roll(2., 4.));
        }
        self.water_fast.volume(id, heard.speed, 0., out);
    }

    /// RandomFloat.
    fn roll(&mut self, low: f32, high: f32) -> f32 {
        self.random = (self.random.wrapping_mul(1_103_515_245)).wrapping_add(12_345);
        low + (high - low) * ((self.random >> 16) & 0x7fff) as f32 / 32_768.
    }
}

fn mix(range: (f32, f32), part: f32) -> f32 {
    remap_clamped(part, (0., 1.), range)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ops(out: &[SoundRequest], cue: &str) -> Vec<PatchOp> {
        (out.iter().filter(|s| s.name == cue))
            .filter_map(|s| s.patch)
            .collect()
    }

    #[test]
    fn the_motor_loop_takes_over_from_the_start_sound() {
        let (mut noise, mut out) = (Noise::default(), Vec::new());
        noise.start(10., 2., &mut out);
        assert_eq!(out[0].name, START);
        let at = |time| Heard {
            time,
            ..Default::default()
        };
        noise.update(3, at(11.8), &mut out);
        assert!(ops(&out, ENGINE).is_empty(), "the start sound still plays");
        noise.update(3, at(11.95), &mut out);
        let expected = [
            PatchOp::Play {
                volume: 0.62,
                pitch: 100.,
            },
            PatchOp::Volume {
                volume: 0.22,
                seconds: 4.,
            },
            PatchOp::Pitch {
                pitch: 80.,
                seconds: 4.,
            },
        ];
        assert_eq!(ops(&out, ENGINE), expected);
        out.clear();
        let fast = Heard {
            speed: 1.,
            ..at(16.)
        };
        noise.update(3, fast, &mut out);
        assert_eq!(noise.engine.volume, 0.62);
        assert_eq!(noise.engine.pitch, 140.);
        out.clear();
        noise.update(3, fast, &mut out);
        assert!(ops(&out, ENGINE).is_empty(), "nothing new to tell");
    }

    #[test]
    fn the_fan_follows_the_throttle_and_changes_over_near_the_top_speed() {
        let (mut noise, mut out) = (Noise::default(), Vec::new());
        let heard = |speed, throttle| Heard {
            speed,
            throttle,
            ..Default::default()
        };
        noise.update(0, heard(0.3, -1.), &mut out);
        assert_eq!(noise.fan.volume, 0.82);
        assert!((noise.fan.pitch - 120.).abs() < 0.01);
        assert!(!noise.fan_fast.playing);
        noise.update(0, heard(1., 1.), &mut out);
        assert_eq!((noise.fan.volume, noise.fan_fast.volume), (0.22, 0.82));
        noise.update(0, heard(1., 1.), &mut out);
        assert_eq!(noise.fan.volume, 0.);
    }

    #[test]
    fn landing_in_water_splashes_and_a_hard_landing_smacks() {
        let landed = |velocity: Vec3| {
            let (mut noise, mut out) = (Noise::default(), Vec::new());
            let heard = Heard {
                velocity,
                in_water: true,
                ..Default::default()
            };
            noise.update(0, heard, &mut out);
            noise.update(0, heard, &mut out);
            let count = |cue: &str| out.iter().filter(|s| s.name == cue).count();
            (count(SPLASH), count(SMACK))
        };
        assert_eq!(landed(Vec3::new(300., 0., -250.)), (0, 0));
        assert_eq!(landed(Vec3::new(500., 0., -150.)), (1, 0));
        assert_eq!(landed(Vec3::new(500., 0., -250.)), (1, 1));
    }

    #[test]
    fn leaving_ends_every_loop() {
        let (mut noise, mut out) = (Noise::default(), Vec::new());
        let heard = Heard {
            time: 1.,
            throttle: 1.,
            in_water: true,
            ..Default::default()
        };
        noise.update(5, heard, &mut out);
        out.clear();
        noise.stop(5, &mut out);
        assert_eq!(out[0].name, STOP);
        let ended = |s: &&SoundRequest| s.patch == Some(PatchOp::Destroy);
        assert_eq!(out.iter().filter(ended).count(), 3, "motor, fan and water");
    }
}
