//! `ambient_generic` dynamic pitch/volume modulation: Volume, Pitch, FadeIn, FadeOut,
//! spin-up/down, presets 1..=27, and 5 Hz LFO modulation (Source SDK `game/server/sound.cpp`).
use crate::sounds::{AmbientControl, SoundRequest};
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

const RAMP_FIRST: f64 = 0.1;
const RAMP_STEP: f64 = 0.2;
const FLAG_START_SILENT: u32 = 16;
const FLAG_NOT_LOOPING: u32 = 32;

/// `[pitchrun, pitchstart, spinup, spindown, volrun, volstart, fadein, fadeout, lfotype, lforate, lfomodpitch, lfomodvol, cspinup]`
/// matching `rgdpvpreset[27]` in Source SDK `game/server/sound.cpp`.
const PRESETS: [[i32; 13]; 27] = [
    [255, 75, 95, 95, 10, 1, 50, 95, 0, 0, 0, 0, 0],
    [255, 85, 70, 88, 10, 1, 20, 88, 0, 0, 0, 0, 0],
    [255, 100, 50, 75, 10, 1, 10, 75, 0, 0, 0, 0, 0],
    [100, 100, 0, 0, 10, 1, 90, 90, 0, 0, 0, 0, 0],
    [100, 100, 0, 0, 10, 1, 80, 80, 0, 0, 0, 0, 0],
    [100, 100, 0, 0, 10, 1, 50, 70, 0, 0, 0, 0, 0],
    [100, 100, 0, 0, 5, 1, 40, 50, 1, 50, 0, 10, 0],
    [100, 100, 0, 0, 5, 1, 40, 50, 1, 150, 0, 10, 0],
    [100, 100, 0, 0, 5, 1, 40, 50, 1, 750, 0, 10, 0],
    [128, 100, 50, 75, 10, 1, 30, 40, 2, 8, 20, 0, 0],
    [128, 100, 50, 75, 10, 1, 30, 40, 2, 25, 20, 0, 0],
    [128, 100, 50, 75, 10, 1, 30, 40, 2, 70, 20, 0, 0],
    [50, 50, 0, 0, 10, 1, 20, 50, 0, 0, 0, 0, 0],
    [70, 70, 0, 0, 10, 1, 20, 50, 0, 0, 0, 0, 0],
    [90, 90, 0, 0, 10, 1, 20, 50, 0, 0, 0, 0, 0],
    [120, 120, 0, 0, 10, 1, 20, 50, 0, 0, 0, 0, 0],
    [180, 180, 0, 0, 10, 1, 20, 50, 0, 0, 0, 0, 0],
    [255, 255, 0, 0, 10, 1, 20, 50, 0, 0, 0, 0, 0],
    [200, 75, 90, 90, 10, 1, 50, 90, 2, 100, 20, 0, 0],
    [255, 75, 97, 90, 10, 1, 50, 90, 1, 40, 50, 0, 0],
    [100, 100, 0, 0, 10, 1, 30, 50, 3, 15, 20, 0, 0],
    [160, 160, 0, 0, 10, 1, 50, 50, 3, 500, 25, 0, 0],
    [255, 75, 88, 0, 10, 1, 40, 0, 0, 0, 0, 0, 5],
    [200, 20, 95, 70, 10, 1, 70, 70, 3, 20, 50, 0, 0],
    [180, 100, 50, 60, 10, 1, 40, 60, 2, 90, 100, 100, 0],
    [60, 60, 0, 0, 10, 1, 40, 70, 3, 80, 20, 50, 0],
    [128, 90, 10, 10, 10, 1, 20, 40, 1, 5, 10, 20, 0],
];

/// Spawn-time audio parameters shared with the host audio preloader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InitialParams {
    pub volume: f32,
    pub pitch: f32,
    pub active: bool,
    pub looping: bool,
    pub fadein: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Lfo {
    #[default]
    Off,
    Square,
    Triangle,
    Random,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Modulation {
    pitch_run: i32,
    pitch_start: i32,
    spinup: i32,
    spindown: i32,
    spinupsav: i32,
    spindownsav: i32,
    pitch: i32,
    pitch_frac: i32,
    spin: i32,
    vol_run: i32,
    vol_start: i32,
    fadein: i32,
    fadeout: i32,
    fadeinsav: i32,
    fadeoutsav: i32,
    vol: i32,
    vol_frac: i32,
    fade: i32,
    lfo: Lfo,
    lfo_rate: i32,
    lfo_frac: i32,
    lfo_mult: i32,
    lfo_mod_pitch: i32,
    lfo_mod_vol: i32,
    cspinup: i32,
    cspin_count: i32,
}

#[derive(Clone, Debug)]
struct AmbientState {
    message: String,
    looping: bool,
    active: bool,
    playing: bool,
    modu: Modulation,
    next_think: Option<f64>,
}

/// Manages `ambient_generic` activation, dynamic Volume/Pitch/FadeIn/FadeOut inputs,
/// and 5 Hz `RampThink` envelopes across the scene.
#[derive(Clone, Debug, Default)]
pub struct AmbientManager {
    states: BTreeMap<usize, AmbientState>,
    rng: u64,
}

fn legacy_rate(s: i32) -> i32 {
    if s <= 0 {
        0
    } else {
        (101 - s.clamp(1, 100)) * 64
    }
}

fn seconds_rate(t: f32) -> i32 {
    let t = t.clamp(0.0, 100.0);
    if t <= 0.0 {
        return 100 << 8;
    }
    (25600.0 / (5.0 * t)).floor() as i32
}

fn kv_i(e: &Entity, key: &str) -> i32 {
    e.get(key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(0, |v| v.round() as i32)
}

fn kv_f(e: &Entity, key: &str) -> f32 {
    e.get(key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

impl Modulation {
    fn from_entity(e: &Entity) -> Self {
        let preset_idx = kv_i(e, "preset");
        let p = (1..=27)
            .contains(&preset_idx)
            .then(|| PRESETS[(preset_idx - 1) as usize]);
        let fade = |secs: &str, legacy: &str, preset_val: Option<i32>| {
            let t = kv_f(e, secs);
            if t > 0.0 {
                seconds_rate(t)
            } else {
                legacy_rate(preset_val.unwrap_or_else(|| kv_i(e, legacy)))
            }
        };
        let pitch_run = p
            .map_or_else(|| kv_i(e, "pitch"), |row| row[0])
            .clamp(0, 255);
        let pitch_start = p
            .map_or_else(|| kv_i(e, "pitchstart"), |row| row[1])
            .clamp(0, 255);
        let spinupsav = legacy_rate(p.map_or_else(|| kv_i(e, "spinup"), |row| row[2]));
        let spindownsav = legacy_rate(p.map_or_else(|| kv_i(e, "spindown"), |row| row[3]));
        let vol_run = p
            .map_or_else(
                || (kv_f(e, "health") * 10.0).round() as i32,
                |row| row[4] * 10,
            )
            .clamp(0, 100);
        let vol_start = p
            .map_or_else(|| kv_i(e, "volstart") * 10, |row| row[5] * 10)
            .clamp(0, 100);
        let fadeinsav = fade("fadeinsecs", "fadein", p.map(|row| row[6]));
        let fadeoutsav = fade("fadeoutsecs", "fadeout", p.map(|row| row[7]));
        let lfo_code = p.map_or_else(|| kv_i(e, "lfotype"), |row| row[8]);
        let lfo_rate = p
            .map_or_else(|| kv_i(e, "lforate"), |row| row[9])
            .clamp(0, 1000)
            * 256;
        let lfo_mod_pitch = p
            .map_or_else(|| kv_i(e, "lfomodpitch"), |row| row[10])
            .clamp(0, 100);
        let lfo_mod_vol = p
            .map_or_else(|| kv_i(e, "lfomodvol"), |row| row[11])
            .clamp(0, 100);
        let cspinup = p
            .map_or_else(|| kv_i(e, "cspinup"), |row| row[12])
            .clamp(0, 100);
        let mut m = Self {
            pitch_run,
            pitch_start,
            spinup: spinupsav,
            spindown: spindownsav,
            spinupsav,
            spindownsav,
            vol_run,
            vol_start,
            fadein: fadeinsav,
            fadeout: fadeoutsav,
            fadeinsav,
            fadeoutsav,
            lfo: match lfo_code {
                1 => Lfo::Square,
                2 => Lfo::Triangle,
                3 => Lfo::Random,
                t if t > 4 => Lfo::Triangle,
                _ => Lfo::Off,
            },
            lfo_rate,
            lfo_mod_pitch,
            lfo_mod_vol,
            cspinup,
            ..Default::default()
        };
        m.init_startup_parms();
        m
    }

    fn init_startup_parms(&mut self) {
        self.spinup = self.spinupsav;
        self.spindown = self.spindownsav;
        self.fadein = self.fadeinsav;
        self.fadeout = self.fadeoutsav;
        if self.fadein > 0 {
            self.vol = self.vol_start;
            self.fade = self.fadein;
        } else {
            self.vol = self.vol_run;
            self.fade = 0;
        }
        if self.spinup > 0 {
            self.pitch = self.pitch_start;
            self.spin = self.spinup;
        } else {
            self.pitch = self.pitch_run;
            self.spin = 0;
        }
        if self.pitch == 0 {
            self.pitch = 100;
        }
        if self.cspinup > 0 {
            self.cspin_count = 1;
            self.pitch_run = (self.pitch_start + (255 - self.pitch_start) / self.cspinup).min(255);
        }
        let pitch_mod = self.spinup > 0
            || self.spindown > 0
            || (self.lfo != Lfo::Off && self.lfo_mod_pitch > 0);
        if pitch_mod && self.pitch == 100 {
            self.pitch = 101;
        }
        self.pitch_frac = self.pitch << 8;
        self.vol_frac = self.vol << 8;
    }

    fn lfo_on(&self) -> bool {
        self.lfo != Lfo::Off
            && self.lfo_rate != 0
            && (self.lfo_mod_pitch > 0 || self.lfo_mod_vol > 0)
    }

    fn ramping(&self) -> bool {
        self.spin != 0 || self.fade != 0 || self.lfo_on()
    }
}

/// Computes initial volume (`0..=1`), pitch (`1..=255`), and active/looping state for `ambient_generic`.
pub fn initial_params(e: &Entity) -> InitialParams {
    let flags = e
        .get("spawnflags")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    let looping = flags & FLAG_NOT_LOOPING == 0;
    let active = looping && flags & FLAG_START_SILENT == 0;
    let m = Modulation::from_entity(e);
    InitialParams {
        volume: m.vol as f32 / 100.0,
        pitch: m.pitch.clamp(1, 255) as f32,
        active,
        looping,
        fadein: m.fade > 0,
    }
}

enum RampStep {
    Same,
    Changed,
    Stop,
}

fn step_modulation(m: &mut Modulation, mut rand_byte: impl FnMut() -> i32) -> RampStep {
    let mut changed = false;
    if m.spin != 0 {
        let prev = m.pitch;
        m.pitch_frac += m.spin;
        m.pitch = m.pitch_frac >> 8;
        if m.spin > 0 && m.pitch > m.pitch_run {
            m.pitch = m.pitch_run;
            m.pitch_frac = m.pitch << 8;
            m.spin = 0;
        } else if m.spin < 0 && m.pitch < m.pitch_start {
            m.spin = 0;
            m.fade = 0;
            return RampStep::Stop;
        }
        m.pitch = m.pitch.clamp(1, 255);
        changed |= m.pitch != prev;
    }
    if m.fade != 0 {
        let prev = m.vol;
        m.vol_frac += m.fade;
        m.vol = m.vol_frac >> 8;
        if m.fade > 0 && m.vol > m.vol_run {
            m.vol = m.vol_run;
            m.vol_frac = m.vol << 8;
            m.fade = 0;
        } else if m.fade < 0 && m.vol < m.vol_start {
            m.vol = m.vol_start;
            m.spin = 0;
            m.fade = 0;
            return RampStep::Stop;
        }
        m.vol = m.vol.clamp(1, 100);
        changed |= m.vol != prev;
    }
    if m.lfo_on() {
        m.lfo_frac += m.lfo_rate;
        let mut pos = m.lfo_frac >> 8;
        if pos >= 255 {
            pos = 255;
            m.lfo_frac = 255 << 8;
            m.lfo_rate = -m.lfo_rate.abs();
            if m.lfo == Lfo::Random {
                m.lfo_mult = rand_byte();
            }
        } else if pos <= 0 {
            pos = 0;
            m.lfo_frac = 0;
            m.lfo_rate = m.lfo_rate.abs();
        }
        match m.lfo {
            Lfo::Square => m.lfo_mult = if pos < 128 { 255 } else { 0 },
            Lfo::Triangle => m.lfo_mult = pos,
            _ => {}
        }
        if m.lfo_mod_pitch > 0 {
            m.pitch = (m.pitch + (m.lfo_mult - 128) * m.lfo_mod_pitch / 100).clamp(1, 255);
            changed = true;
        }
        if m.lfo_mod_vol > 0 {
            m.vol = (m.vol + (m.lfo_mult - 128) * m.lfo_mod_vol / 100).clamp(0, 100);
            changed = true;
        }
    }
    if changed {
        RampStep::Changed
    } else {
        RampStep::Same
    }
}

impl AmbientState {
    fn from_entity(e: &Entity, time: f64) -> Option<Self> {
        let message = e.get("message")?.trim();
        if message.is_empty() {
            return None;
        }
        let init = initial_params(e);
        let modu = Modulation::from_entity(e);
        let ramping = init.active && modu.ramping();
        Some(Self {
            message: message.to_owned(),
            looping: init.looping,
            active: init.active,
            playing: init.active,
            modu,
            next_think: ramping.then_some(time + RAMP_FIRST),
        })
    }

    fn emit(&self, control: AmbientControl, out: &mut Vec<SoundRequest>) {
        out.push(SoundRequest {
            ambient: Some(control),
            ..self.message.as_str().into()
        });
    }

    fn toggle(&mut self, id: usize, time: f64, out: &mut Vec<SoundRequest>) {
        if self.looping && self.active {
            if self.modu.cspinup > 0 {
                if self.modu.cspin_count <= self.modu.cspinup {
                    self.modu.cspin_count += 1;
                    let step = (255 - self.modu.pitch_start) / self.modu.cspinup;
                    self.modu.pitch_run = (self.modu.pitch_run + step).min(255);
                    if self.modu.spinupsav > 0 {
                        self.modu.spin = self.modu.spinupsav;
                        self.next_think = Some(time + RAMP_FIRST);
                    } else {
                        self.modu.pitch = self.modu.pitch_run.clamp(1, 255);
                        self.modu.pitch_frac = self.modu.pitch << 8;
                        self.emit(
                            AmbientControl::Change {
                                id,
                                volume: self.modu.vol as f32 / 100.0,
                                pitch: self.modu.pitch as f32,
                            },
                            out,
                        );
                    }
                }
                return;
            }
            self.active = false;
            if self.modu.spindownsav > 0 || self.modu.fadeoutsav > 0 {
                self.modu.spin = if self.modu.spindownsav > 0 {
                    -self.modu.spindownsav
                } else {
                    0
                };
                self.modu.fade = if self.modu.fadeoutsav > 0 {
                    -self.modu.fadeoutsav
                } else {
                    0
                };
                self.next_think = Some(time + RAMP_FIRST);
            } else {
                self.playing = false;
                self.next_think = None;
                self.emit(AmbientControl::Stop(id), out);
            }
            return;
        }
        if self.looping {
            self.active = true;
        }
        self.modu.init_startup_parms();
        self.playing = true;
        self.emit(
            AmbientControl::Play {
                id,
                volume: self.modu.vol as f32 / 100.0,
                pitch: self.modu.pitch.clamp(1, 255) as f32,
            },
            out,
        );
        self.next_think = self.modu.ramping().then_some(time + RAMP_FIRST);
    }
}

impl AmbientManager {
    pub fn spawn(world: &World, time: f64) -> Self {
        let mut states = BTreeMap::new();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() == "ambient_generic" {
                if let Some(state) = AmbientState::from_entity(e, time) {
                    states.insert(id, state);
                }
            }
        }
        Self {
            states,
            rng: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub fn tick(&mut self, time: f64, out: &mut Vec<SoundRequest>) {
        let mut rng = self.rng;
        let mut next_byte = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 56) as i32
        };
        for (&id, state) in &mut self.states {
            let Some(due) = state.next_think else {
                continue;
            };
            if due > time {
                continue;
            }
            match step_modulation(&mut state.modu, &mut next_byte) {
                RampStep::Stop => {
                    state.playing = false;
                    state.active = false;
                    state.next_think = None;
                    state.emit(AmbientControl::Stop(id), out);
                    continue;
                }
                RampStep::Changed if state.playing => {
                    state.emit(
                        AmbientControl::Change {
                            id,
                            volume: state.modu.vol as f32 / 100.0,
                            pitch: state.modu.pitch as f32,
                        },
                        out,
                    );
                }
                _ => {}
            }
            let again = state.modu.ramping()
                && (state.playing || state.modu.spin != 0 || state.modu.fade != 0);
            state.next_think = again.then_some(time + RAMP_STEP);
        }
        self.rng = rng;
    }

    pub fn input(
        &mut self,
        world: &World,
        id: usize,
        input: &str,
        value: f32,
        time: f64,
        out: &mut Vec<SoundRequest>,
    ) -> bool {
        if !matches!(
            input,
            "playsound" | "stopsound" | "togglesound" | "volume" | "pitch" | "fadein" | "fadeout"
        ) {
            return false;
        }
        let state = match self.states.entry(id) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let Some(state) = world
                    .entities
                    .get(id)
                    .and_then(|ent| AmbientState::from_entity(ent, time))
                else {
                    return true;
                };
                e.insert(state)
            }
        };
        match input {
            "playsound" => {
                if !state.active {
                    state.toggle(id, time, out);
                }
            }
            "stopsound" => {
                if state.active {
                    state.toggle(id, time, out);
                }
            }
            "togglesound" => state.toggle(id, time, out),
            "pitch" => {
                state.modu.pitch = (value.round() as i32).clamp(1, 255);
                state.modu.pitch_frac = state.modu.pitch << 8;
                if state.playing {
                    state.emit(
                        AmbientControl::Change {
                            id,
                            volume: state.modu.vol as f32 / 100.0,
                            pitch: state.modu.pitch as f32,
                        },
                        out,
                    );
                }
            }
            "volume" => {
                state.modu.vol = (value * 10.0).round().clamp(0.0, 100.0) as i32;
                state.modu.vol_frac = state.modu.vol << 8;
                if state.playing {
                    state.emit(
                        AmbientControl::Change {
                            id,
                            volume: state.modu.vol as f32 / 100.0,
                            pitch: state.modu.pitch as f32,
                        },
                        out,
                    );
                }
            }
            "fadein" | "fadeout" => {
                let rate = seconds_rate(value);
                if input == "fadein" {
                    state.modu.fadein = rate;
                    state.modu.fade = rate;
                } else {
                    state.modu.fadeout = rate;
                    state.modu.fade = -rate;
                }
                state.next_think = Some(time + RAMP_FIRST);
            }
            _ => unreachable!(),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ent(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: [("classname", "ambient_generic"), ("targetname", "amb")]
                .into_iter()
                .chain(pairs.iter().copied())
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        }
    }

    #[test]
    fn volume_pitch_fade_in_fade_out_and_spinup_drive_controls() {
        let world = World {
            entities: vec![ent(&[
                ("message", "hum.wav"),
                ("health", "8"),
                ("pitch", "100"),
                ("spawnflags", "0"),
            ])],
            ..Default::default()
        };
        let mut mgr = AmbientManager::spawn(&world, 0.0);
        let mut out = Vec::new();
        assert!(mgr.input(&world, 0, "volume", 5.0, 0.1, &mut out));
        assert!(mgr.input(&world, 0, "pitch", 140.0, 0.1, &mut out));
        assert_eq!(
            out.iter().filter_map(|r| r.ambient).collect::<Vec<_>>(),
            vec![
                AmbientControl::Change {
                    id: 0,
                    volume: 0.5,
                    pitch: 100.0
                },
                AmbientControl::Change {
                    id: 0,
                    volume: 0.5,
                    pitch: 140.0
                }
            ]
        );

        // FadeOut over 0.4 s fades vol from 50 -> 0 in two 0.2 s steps then stops.
        out.clear();
        assert!(mgr.input(&world, 0, "fadeout", 0.4, 0.1, &mut out));
        mgr.tick(0.2, &mut out);
        mgr.tick(0.4, &mut out);
        assert!(out
            .iter()
            .any(|r| matches!(r.ambient, Some(AmbientControl::Stop(0)))));

        // ToggleSound restarts and spins up with cspinup / preset.
        let p_world = World {
            entities: vec![ent(&[
                ("message", "spin.wav"),
                ("preset", "1"),
                ("spawnflags", "16"),
            ])],
            ..Default::default()
        };
        let mut p_mgr = AmbientManager::spawn(&p_world, 0.0);
        out.clear();
        p_mgr.input(&p_world, 0, "playsound", 0.0, 0.0, &mut out);
        assert!(matches!(
            out.first().and_then(|r| r.ambient),
            Some(AmbientControl::Play { id: 0, pitch, .. }) if (pitch - 75.0).abs() < 1e-3
        ));
        out.clear();
        p_mgr.tick(0.1, &mut out);
        assert!(matches!(
            out.first().and_then(|r| r.ambient),
            Some(AmbientControl::Change { id: 0, pitch, .. }) if pitch > 75.0
        ));
    }
}
