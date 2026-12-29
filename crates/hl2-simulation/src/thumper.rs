//! Isolated prop_thumper motor and strike decisions.
//! Source SDK `game/server/hl2/prop_thumper.cpp` and `game/server/baseanimating.cpp`.
//! A caller supplies the idle clip and resolves the hammer after advancing the pose.

use crate::ai::senses::{sound, SoundEnt};
use crate::entities::number;
use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::{animation::Clip, Entity};
use std::time::Duration;

#[cfg(test)]
mod tests;

pub const CLASS: &str = "prop_thumper";
pub const HAMMER: &str = "hammer";
const AMBIENT: &str = "coast.thumper_ambient";
const STARTUP: &str = "coast.thumper_startup";
const SHUTDOWN: &str = "coast.thumper_shutdown";
const DUST: &str = "coast.thumper_dust";
const HIT: &str = "coast.thumper_hit";
const LARGE_HIT: &str = "coast.thumper_large_hit";
/// The client animation sound is collected independently from the rig.
pub const SOUNDS: &[&str] = &[AMBIENT, STARTUP, SHUTDOWN, DUST, HIT, LARGE_HIT];

const SMALL: i32 = 128;
const THINK: Duration = Duration::from_millis(100);
const MAX_ADVANCE: Duration = Duration::from_millis(200);
const STEP: f32 = 0.02;
const HIT_RATE: f32 = 0.7;

#[derive(Clone, Copy, Debug)]
struct Source {
    id: usize,
    origin: Vec3,
}

impl Source {
    fn cue(self, name: &str) -> SoundRequest {
        SoundRequest {
            origin: Some(self.origin),
            emitter: Some(entity_emitter(self.id)),
            ..name.into()
        }
    }

    fn motor(self, op: PatchOp) -> SoundRequest {
        SoundRequest {
            origin: Some(self.origin),
            ..SoundRequest::patch(AMBIENT, entity_emitter(self.id), op)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Thumper {
    source: Source,
    radius: f32,
    scale: i32,
    enabled: bool,
    rate: f32,
    motor_pitch: Option<f32>,
    last: Duration,
    elapsed: f64,
}

/// Apply the pose at `elapsed` before resolving strikes, then update the motor.
#[derive(Debug)]
pub struct Update {
    pub elapsed: f32,
    pub strikes: Vec<Strike>,
    pub motor: Option<SoundRequest>,
}

impl Thumper {
    /// The caller supplies the initial random playback rate in the range 0 to 1.
    pub fn spawn(id: usize, entity: &Entity, now: Duration, rate: f32) -> Option<Self> {
        if entity.class() != CLASS || !rate.is_finite() {
            return None;
        }
        let key = |name, default| match number(entity, name, 0.) as i32 {
            0 => default,
            value => value,
        };
        Some(Self {
            source: Source {
                id,
                origin: entity.origin(),
            },
            radius: key("EffectRadius", 1000) as f32,
            scale: key("dustscale", SMALL),
            enabled: true,
            rate: rate.clamp(0., 1.),
            motor_pitch: None,
            last: now,
            elapsed: 0.,
        })
    }

    /// The power input acts immediately on the repellant, even during spin-down.
    pub fn set_enabled(&mut self, enabled: bool) -> SoundRequest {
        self.enabled = enabled;
        self.source.cue(if enabled { STARTUP } else { SHUTDOWN })
    }

    /// The active area for this prop's own point_antlion_repellant.
    pub fn repellant(&self) -> Option<(Vec3, f32)> {
        self.enabled.then_some((self.source.origin, self.radius))
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }

    pub fn next_think(&self) -> Duration {
        let delay = if self.motor_pitch.is_some() {
            THINK
        } else {
            Duration::from_secs(1)
        };
        self.last.saturating_add(delay)
    }

    /// A delayed think advances animation once, bounded by StudioFrameAdvance.
    /// The events use the rate at the start of this interval.
    pub fn think(&mut self, now: Duration, idle: Option<&Clip>) -> Option<Update> {
        if now < self.next_think() {
            return None;
        }
        let dt = (now - self.last).min(MAX_ADVANCE);
        self.last = now;
        let mut strikes = Vec::new();
        if let Some(clip) = idle {
            let previous = self.elapsed as f32;
            self.elapsed += dt.as_secs_f64() * f64::from(self.rate);
            for event in clip.events_between(previous, self.elapsed as f32) {
                if event.name.eq_ignore_ascii_case("AE_THUMPER_THUMP") {
                    strikes.push(Strike {
                        source: self.source,
                        time: now.as_secs_f64(),
                        radius: self.radius * self.rate,
                        scale: self.scale,
                        rate: self.rate,
                    });
                }
            }
        }
        Some(Update {
            elapsed: self.elapsed as f32,
            strikes,
            motor: self.update_motor(),
        })
    }

    fn update_motor(&mut self) -> Option<SoundRequest> {
        // Playing an existing SDK patch retunes it. Restarting the host voice
        // every tenth of a second would repeatedly play the start of the wave.
        let op = if let Some(previous) = self.motor_pitch {
            let step = if self.enabled { STEP } else { -STEP };
            self.rate = (self.rate + step).clamp(0., 1.);
            let pitch = self.rate * 100.;
            if previous == pitch {
                return None;
            }
            self.motor_pitch = Some(pitch);
            PatchOp::Pitch { pitch, seconds: 0. }
        } else {
            self.motor_pitch = Some(100.);
            PatchOp::Play {
                volume: 1.,
                pitch: 100.,
            }
        };
        Some(self.source.motor(op))
    }

    /// Destroy a started patch once when the entity goes away.
    pub fn remove(self) -> Option<SoundRequest> {
        self.motor_pitch
            .map(|_| self.source.motor(PatchOp::Destroy))
    }
}

/// One named animation event, retaining the rate before the next motor adjustment.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    source: Source,
    time: f64,
    radius: f32,
    scale: i32,
    rate: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub origin: Vec3,
    pub dust_scale: f32,
    /// Amplitude, frequency, duration and radius for `ScreenShakes::start`.
    pub shake: (f32, f32, f32, f32),
}

impl Strike {
    pub fn impact(self, hammer: Option<Vec3>) -> Option<Impact> {
        Some(Impact {
            origin: hammer?,
            dust_scale: self.scale as f32 * self.rate,
            shake: (10. * self.rate, self.rate, self.rate * 0.5, self.radius),
        })
    }

    /// The AI sound is centered on the prop, regardless of hammer availability.
    pub fn alert(self, sounds: &mut SoundEnt) {
        // CSoundEnt takes an integer volume even though the shake radius is fractional.
        sounds.insert(
            sound::THUMPER,
            self.source.origin,
            self.radius.trunc(),
            1.5,
            Some(self.source.id),
            self.time,
        );
    }

    /// The dust cue plays even when the hammer is too slow to count as a hit.
    pub fn sounds(self) -> impl Iterator<Item = SoundRequest> {
        let hit = if self.scale == SMALL { HIT } else { LARGE_HIT };
        std::iter::once(DUST)
            .chain(self.output().map(|_| hit))
            .map(move |name| self.source.cue(name))
    }

    pub fn output(self) -> Option<&'static str> {
        (self.rate >= HIT_RATE).then_some("OnThumped")
    }
}
