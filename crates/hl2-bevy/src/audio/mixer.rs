//! One audio source for every game sound (DESIGN I). Voices read the 16-bit PCM of loaded
//! backend WAVs in place; the source mixes them a block at a time under one lock, so the
//! output thread's cost per sound is a few multiply-adds per frame instead of a chain of
//! library sources per sample.
use super::wav::BACKEND_RATE;
use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::{Asset, Component, TypePath};
use std::num::NonZero;
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Frames mixed per lock: 256 at 48 kHz is 5.3 ms, about the library's control poll.
const BLOCK: usize = 256;
/// Stereo out; mono voices play on both channels.
const CHANNELS: usize = 2;

/// The 16-bit PCM of a backend WAV, read in place.
#[derive(Clone)]
pub struct Pcm {
    bytes: Arc<[u8]>,
    data: Range<usize>,
    channels: usize,
}

impl Pcm {
    /// The PCM of a 16-bit WAV at the backend rate with one or two channels.
    pub fn parse(bytes: Arc<[u8]>) -> Option<Self> {
        let u16_at = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
            return None;
        }
        let (mut at, mut channels, mut data) = (12, None, None);
        while at + 8 <= bytes.len() {
            let size = u32_at(at + 4)? as usize;
            let body = at + 8..(at + 8 + size).min(bytes.len());
            match bytes.get(at..at + 4)? {
                b"fmt " => {
                    let (format, count) = (u16_at(body.start)?, u16_at(body.start + 2)?);
                    let (rate, bits) = (u32_at(body.start + 4)?, u16_at(body.start + 14)?);
                    let usable = format == 1 && bits == 16 && rate == BACKEND_RATE;
                    channels = (usable && matches!(count, 1 | 2)).then_some(usize::from(count));
                }
                b"data" => data = Some(body),
                _ => {}
            }
            at += 8 + size + size % 2;
        }
        Some(Self {
            bytes,
            data: data?,
            channels: channels?,
        })
    }
    fn frames(&self) -> usize {
        self.data.len() / 2 / self.channels
    }
    fn sample(&self, frame: usize, channel: usize) -> f32 {
        let at = self.data.start + (frame * self.channels + channel.min(self.channels - 1)) * 2;
        f32::from(i16::from_le_bytes([self.bytes[at], self.bytes[at + 1]])) / 32768.
    }
}

struct VoiceState {
    filter: Option<super::speaker::Filter>,
    pcm: Pcm,
    /// Source frames played (fractional while pitch-shifted).
    position: f64,
    speed: f32,
    /// Per-channel `[left, right]` gain reached at the end of the last block, and target.
    gain: [f32; 2],
    target: [f32; 2],
    /// Fraction of mixed mono output sent into the room DSP reverb bus.
    room_send: f32,
    /// Fold stereo waves to mono before panning (positioned world sounds).
    fold_mono: bool,
    paused: bool,
    looped: bool,
    finished: bool,
}

impl VoiceState {
    /// Adds this voice's next block to `out` (and optionally `send`), ramping each channel's gain.
    fn mix_into(&mut self, out: &mut [f32], mut send: Option<&mut [f32]>) {
        let frames = self.pcm.frames();
        let step = f64::from(self.speed.max(0.));
        if self.paused || self.finished || frames == 0 {
            return;
        }
        let (from, to) = (self.gain, self.target);
        self.gain = to;
        if from == [0., 0.] && to == [0., 0.] {
            // Silent: only the position moves on (the same end and loop points).
            self.position += step * BLOCK as f64;
            self.wrap_or_end(frames);
            return;
        }
        for (i, frame) in out.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
            if self.position >= frames as f64 && !self.wrap_or_end(frames) {
                return;
            }
            let frac = (i + 1) as f32 / BLOCK as f32;
            let gl = from[0] + (to[0] - from[0]) * frac;
            let gr = from[1] + (to[1] - from[1]) * frac;
            let index = self.position as usize;
            let t = (self.position - index as f64) as f32;
            let next = if index + 1 < frames {
                index + 1
            } else if self.looped {
                0
            } else {
                index
            };
            let [l, r] = if let Some(filter) = &mut self.filter {
                let mono = |i| (self.pcm.sample(i, 0) + self.pcm.sample(i, 1)) * 0.5;
                let a = mono(index);
                let value = filter.process(a + (mono(next) - a) * t);
                [gl * value, gr * value]
            } else if self.fold_mono && self.pcm.channels == 2 {
                let sl0 = self.pcm.sample(index, 0);
                let sr0 = self.pcm.sample(index, 1);
                let sl1 = self.pcm.sample(next, 0);
                let sr1 = self.pcm.sample(next, 1);
                let mono = 0.5 * ((sl0 + (sl1 - sl0) * t) + (sr0 + (sr1 - sr0) * t));
                [gl * mono, gr * mono]
            } else {
                let a0 = self.pcm.sample(index, 0);
                let b0 = self.pcm.sample(next, 0);
                let a1 = self.pcm.sample(index, 1);
                let b1 = self.pcm.sample(next, 1);
                [gl * (a0 + (b0 - a0) * t), gr * (a1 + (b1 - a1) * t)]
            };
            frame[0] += l;
            frame[1] += r;
            if let Some(bus) = send.as_deref_mut()
                && self.room_send > 0.
                && let Some(slot) = bus.get_mut(i)
            {
                *slot += 0.5 * (l + r) * self.room_send;
            }
            self.position += step;
        }
        self.wrap_or_end(frames);
    }
    /// Past the end a looping voice starts over and a one-shot ends; false once ended.
    fn wrap_or_end(&mut self, frames: usize) -> bool {
        if self.position < frames as f64 {
            return true;
        }
        if self.looped {
            self.position %= frames as f64;
            return true;
        }
        self.finished = true;
        false
    }
}

struct Shared {
    voices: Vec<(u64, VoiceState)>,
    next_id: u64,
    room: super::room::RoomReverb,
    send_buf: [f32; BLOCK],
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            voices: Vec::new(),
            next_id: 0,
            room: super::room::RoomReverb::new(BACKEND_RATE),
            send_buf: [0.; BLOCK],
        }
    }
}

impl Shared {
    fn mix(&mut self, out: &mut [f32]) {
        out.fill(0.);
        if self.room.is_active() {
            self.send_buf.fill(0.);
            for (_, voice) in &mut self.voices {
                voice.mix_into(out, Some(&mut self.send_buf));
            }
            self.room.process_block(&self.send_buf, out);
        } else {
            for (_, voice) in &mut self.voices {
                voice.mix_into(out, None);
            }
        }
    }
    fn voice(&mut self, id: u64) -> Option<&mut VoiceState> {
        self.voices
            .iter_mut()
            .find(|(v, _)| *v == id)
            .map(|(_, v)| v)
    }
}

/// The game's sound mixer; clones share it.
#[derive(Clone, Default, bevy::prelude::Resource)]
pub struct Mixer(Arc<Mutex<Shared>>);

/// How a new voice starts.
pub struct Start {
    pub looped: bool,
    pub gains: [f32; 2],
    pub room_send: f32,
    pub fold_mono: bool,
    pub speed: f32,
    pub paused: bool,
}

impl Mixer {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
    pub fn set_room(&self, preset: hl2_simulation::sounds::dsp::DspPreset, volume: f32) {
        self.lock().room.set(preset, volume);
    }
    pub fn play(&self, pcm: Pcm, start: Start) -> Voice {
        self.play_filtered(pcm, None, start)
    }
    pub(super) fn play_filtered(
        &self,
        pcm: Pcm,
        filter: Option<super::speaker::Filter>,
        start: Start,
    ) -> Voice {
        let mut shared = self.lock();
        let id = shared.next_id;
        shared.next_id += 1;
        let state = VoiceState {
            filter,
            pcm,
            position: 0.,
            speed: start.speed,
            gain: start.gains,
            target: start.gains,
            room_send: start.room_send,
            fold_mono: start.fold_mono,
            paused: start.paused,
            looped: start.looped,
            finished: false,
        };
        shared.voices.push((id, state));
        Voice {
            id,
            mixer: self.clone(),
        }
    }
    /// Voices held (playing, paused or finished but not yet released).
    pub fn voices(&self) -> usize {
        self.lock().voices.len()
    }
}

/// One playing sound; dropping it (its entity despawning) stops it.
#[derive(Component)]
pub struct Voice {
    id: u64,
    mixer: Mixer,
}

impl Voice {
    fn with<T>(&self, f: impl FnOnce(&mut VoiceState) -> T) -> Option<T> {
        self.mixer.lock().voice(self.id).map(f)
    }
    pub fn set_gains(&self, gains: [f32; 2]) {
        self.with(|v| v.target = gains);
    }
    pub fn set_room_send(&self, send: f32) {
        self.with(|v| v.room_send = send);
    }
    pub fn gains(&self) -> [f32; 2] {
        self.with(|v| v.target).unwrap_or([0., 0.])
    }
    #[cfg(test)]
    pub fn set_gain(&self, gain: f32) {
        self.set_gains([gain, gain]);
    }
    pub fn gain(&self) -> f32 {
        let [l, r] = self.gains();
        l.max(r)
    }
    pub fn set_speed(&self, speed: f32) {
        self.with(|v| v.speed = speed);
    }
    pub fn set_paused(&self, paused: bool) {
        self.with(|v| v.paused = paused);
    }
    pub fn is_paused(&self) -> bool {
        self.with(|v| v.paused).unwrap_or(false)
    }
    /// Source time played.
    pub fn position(&self) -> Duration {
        Duration::from_secs_f64(self.with(|v| v.position).unwrap_or(0.) / f64::from(BACKEND_RATE))
    }
    /// A one-shot that played to its end.
    pub fn finished(&self) -> bool {
        self.with(|v| v.finished).unwrap_or(true)
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.mixer.lock().voices.retain(|(id, _)| *id != self.id);
    }
}

/// The mixer as a playable asset: the host plays it once and it never ends.
#[derive(Asset, TypePath)]
pub struct MixerStream(pub Mixer);

impl Decodable for MixerStream {
    type Decoder = MixerSource;
    fn decoder(&self) -> MixerSource {
        MixerSource {
            mixer: self.0.clone(),
            block: vec![0.; BLOCK * CHANNELS],
            next: BLOCK * CHANNELS,
        }
    }
}

/// The mixed output, handed out sample by sample from blocks mixed under one lock.
pub struct MixerSource {
    mixer: Mixer,
    block: Vec<f32>,
    next: usize,
}

impl Iterator for MixerSource {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.next == self.block.len() {
            self.mixer.lock().mix(&mut self.block);
            self.next = 0;
        }
        self.next += 1;
        Some(self.block[self.next - 1])
    }
}

impl Source for MixerSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        NonZero::new(CHANNELS as u16).expect("two channels")
    }
    fn sample_rate(&self) -> SampleRate {
        NonZero::new(BACKEND_RATE).expect("backend rate")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests;
