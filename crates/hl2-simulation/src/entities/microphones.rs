//! SDK game/server/envmicrophone.cpp. Cache endpoint IDs, sample live positions
//! at emission time. Replays go directly to static voices to avoid feedback.
use super::{inputs::Delivery, named, number, Scene};
use crate::captions::Microphone;
use glam::Vec3;
use modkit_core::World;

pub(super) struct Mic {
    id: usize,
    measure: usize,
    speaker: Option<usize>,
    filter: Option<String>,
    range: f32,
    flags: u32,
    preset: u16,
}
pub struct Speaker {
    pub mic: usize,
    pub origin: Vec3,
    pub gain: f32,
    pub swallow: bool,
    pub preset: u16,
}
fn endpoint(world: &World, name: &str) -> Option<usize> {
    if name.eq_ignore_ascii_case("!player") {
        Some(usize::MAX)
    } else {
        named(world, name)
    }
}
impl Scene {
    pub(super) fn load_microphones(&mut self, world: &World) {
        self.scene_actors.microphones = world
            .entities
            .iter()
            .enumerate()
            .filter(|(_, e)| e.class() == "env_microphone")
            .map(|(id, e)| {
                let target = |key| e.get(key).and_then(|n| endpoint(world, n));
                Mic {
                    id,
                    measure: target("target").unwrap_or(id),
                    speaker: target("SpeakerName"),
                    filter: e
                        .get("ListenFilter")
                        .filter(|name| !name.is_empty())
                        .map(str::to_owned),
                    range: number(e, "MaxRange", 0.),
                    flags: number(e, "spawnflags", 0.) as u32,
                    preset: number(e, "speaker_dsp_preset", 0.) as u16,
                }
            })
            .collect();
    }
    fn active_mics(&self) -> impl Iterator<Item = (&Mic, Microphone)> {
        let position = |id: usize| {
            if id == usize::MAX {
                Some(self.player_feet)
            } else {
                self.states.get(id).filter(|s| !s.killed).map(|s| s.origin)
            }
        };
        self.scene_actors.microphones.iter().filter_map(move |m| {
            let state = &self.states[m.id];
            if state.killed || !state.enabled {
                return None;
            }
            Some((
                m,
                Microphone {
                    measure: position(m.measure).unwrap_or(state.origin),
                    speaker: position(m.speaker?)?,
                    max_range: m.range,
                },
            ))
        })
    }
    pub(super) fn caption_mics(&self) -> Vec<Microphone> {
        self.active_mics().map(|(_, m)| m).collect()
    }
    pub fn speakers(
        &self,
        world: &World,
        actor: Option<usize>,
        source: Vec3,
        level: f32,
    ) -> Vec<Speaker> {
        self.active_mics()
            .filter_map(|(mic, points)| {
                if mic
                    .filter
                    .as_ref()
                    .is_some_and(|f| !actor.is_some_and(|id| self.passes_filter(world, f, id)))
                {
                    return None;
                }
                let distance = points.measure.distance(source);
                if (mic.range > 0. && distance > mic.range) || (mic.flags & 64 != 0 && level == 0.)
                {
                    return None;
                }
                let gain = crate::sounds::dist_gain(level, distance);
                (gain > 0.).then_some(Speaker {
                    mic: mic.id,
                    origin: points.speaker,
                    gain,
                    swallow: mic.flags & 16 != 0,
                    preset: mic.preset,
                })
            })
            .collect()
    }
}
pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    match d.input {
        "setspeakername" => {
            if let Some(m) = scene
                .scene_actors
                .microphones
                .iter_mut()
                .find(|m| m.id == d.id)
            {
                m.speaker = endpoint(d.world, d.pending.parameter.trim())
            }
        }
        "enable" => scene.states[d.id].enabled = true,
        "disable" => scene.states[d.id].enabled = false,
        _ => return false,
    }
    true
}
