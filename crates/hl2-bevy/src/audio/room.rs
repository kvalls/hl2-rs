//! In-mixer Freeverb room reverb, predelay, low-pass send filter, and feedback echo
//! driven by `scripts/dsp_presets.txt` and soundscape `dsp`/`dsp_volume`.
use hl2_simulation::sounds::dsp::DspPreset;
use std::f32::consts::TAU;

const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
const SPREAD: usize = 23;
const INPUT_GAIN: f32 = 0.015;
const WET_SCALE: f32 = 3.0;
const RETUNE_BLOCK: u32 = 64;
const SMOOTHING: f32 = 0.05;
const MAX_PREDELAY_MS: f32 = 100.0;
const MAX_ECHO_MS: f32 = 400.0;

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    store: f32,
    feedback: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
            store: 0.0,
            feedback: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f32, damping: f32) -> f32 {
        let out = self.buf[self.idx];
        self.store = out * (1.0 - damping) + self.store * damping;
        self.buf[self.idx] = x + self.store * self.feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

struct AllPass {
    buf: Vec<f32>,
    idx: usize,
}

impl AllPass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.idx];
        self.buf[self.idx] = x + b * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        b - x
    }
}

struct DelayLine {
    buf: Vec<f32>,
    idx: usize,
}

impl DelayLine {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
        }
    }

    #[inline]
    fn read(&self, delay: usize) -> f32 {
        let n = self.buf.len();
        self.buf[(self.idx + n - delay.min(n - 1)) % n]
    }

    #[inline]
    fn write(&mut self, x: f32) {
        self.buf[self.idx] = x;
        self.idx = (self.idx + 1) % self.buf.len();
    }
}

#[derive(Clone, Copy, Default)]
struct Running {
    decay: f32,
    damping: f32,
    wet: f32,
    echo_feedback: f32,
    echo_gain: f32,
}

/// Stereo room reverb + feedback echo processor fed by the mixer's mono room send bus.
pub(super) struct RoomReverb {
    rate: f32,
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<AllPass>; 2],
    predelay: DelayLine,
    echo: DelayLine,
    low: f32,
    alpha: f32,
    now: Running,
    target: DspPreset,
    volume: f32,
    predelay_frames: usize,
    echo_frames: usize,
    counter: u32,
    tail_active: bool,
}

fn low_pass_alpha(cutoff_hz: f32, rate: f32) -> f32 {
    let omega = TAU * cutoff_hz.max(1.0);
    (omega / (omega + rate)).clamp(0.0, 1.0)
}

impl RoomReverb {
    pub fn new(rate: u32) -> Self {
        let scale = rate as f32 / 44100.0;
        let len = |n: usize| ((n as f32 * scale) as usize).max(1);
        let side = |extra: usize| {
            (
                COMBS.iter().map(|&n| Comb::new(len(n + extra))).collect(),
                ALLPASSES
                    .iter()
                    .map(|&n| AllPass::new(len(n + extra)))
                    .collect(),
            )
        };
        let (cl, al) = side(0);
        let (cr, ar) = side(SPREAD);
        let ms = |m: f32| (m * rate as f32 / 1000.0) as usize + 1;
        let mut reverb = Self {
            rate: rate as f32,
            combs: [cl, cr],
            allpasses: [al, ar],
            predelay: DelayLine::new(ms(MAX_PREDELAY_MS)),
            echo: DelayLine::new(ms(MAX_ECHO_MS)),
            low: 0.0,
            alpha: 1.0,
            now: Running::default(),
            target: DspPreset::off(),
            volume: 0.0,
            predelay_frames: 0,
            echo_frames: 0,
            counter: 0,
            tail_active: false,
        };
        reverb.retune();
        reverb
    }

    pub fn set(&mut self, preset: DspPreset, volume: f32) {
        self.target = preset;
        self.volume = volume.max(0.0);
        if self.target_enabled() {
            self.tail_active = true;
        }
        self.retune();
    }

    fn target_enabled(&self) -> bool {
        (self.target.wet > 0.0 || self.target.echo_gain > 0.0) && self.volume > 0.0
    }

    pub fn is_active(&self) -> bool {
        self.target_enabled() || self.tail_active
    }

    fn retune(&mut self) {
        let t = self.target;
        let step = |a: &mut f32, b: f32| *a += (b - *a) * SMOOTHING;
        step(&mut self.now.decay, t.decay);
        step(&mut self.now.damping, t.damping);
        step(&mut self.now.wet, t.wet * self.volume);
        step(&mut self.now.echo_feedback, t.echo_feedback);
        step(&mut self.now.echo_gain, t.echo_gain * self.volume);
        for side in &mut self.combs {
            for c in side.iter_mut() {
                let seconds = c.buf.len() as f32 / self.rate;
                c.feedback = if self.now.decay > 1e-3 {
                    10f32.powf(-3.0 * seconds / self.now.decay).min(0.98)
                } else {
                    0.0
                };
            }
        }
        self.alpha = low_pass_alpha(t.cutoff_hz, self.rate);
        let frames = |ms: f32| (ms * self.rate / 1000.0) as usize;
        self.predelay_frames = frames(t.predelay_ms.min(MAX_PREDELAY_MS));
        self.echo_frames = frames(t.echo_ms.min(MAX_ECHO_MS));
    }

    /// Processes mono `send` samples and mixes stereo wet room reflections into interleaved `out`.
    pub fn process_block(&mut self, send: &[f32], out: &mut [f32]) {
        let mut peak = 0.0f32;
        for (&x, frame) in send.iter().zip(out.as_chunks_mut::<2>().0.iter_mut()) {
            if self.counter == 0 {
                self.retune();
            }
            self.counter = (self.counter + 1) % RETUNE_BLOCK;
            // Flush denormals via tiny offset.
            self.low += self.alpha * (x - self.low) + 1e-18;
            self.predelay.write(self.low);
            let input = self.predelay.read(self.predelay_frames) * INPUT_GAIN;
            let mut wet = [0.0f32; 2];
            for (side, w) in wet.iter_mut().enumerate() {
                let mut acc = 0.0;
                for c in self.combs[side].iter_mut() {
                    acc += c.run(input, self.now.damping);
                }
                for a in self.allpasses[side].iter_mut() {
                    acc = a.run(acc);
                }
                *w = acc * self.now.wet * WET_SCALE;
            }
            let echoed = if self.echo_frames > 0 {
                self.echo.read(self.echo_frames)
            } else {
                0.0
            };
            self.echo.write(self.low + echoed * self.now.echo_feedback);
            let e = echoed * self.now.echo_gain;
            let [l, r] = [wet[0] + e, wet[1] + e];
            frame[0] += l;
            frame[1] += r;
            peak = peak.max(l.abs()).max(r.abs());
        }
        self.tail_active = self.target_enabled() || peak > 1e-5 || self.now.wet > 1e-4;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_reverb_bypasses_when_off_and_emits_stereo_tail_when_enabled() {
        let mut room = RoomReverb::new(48_000);
        assert!(!room.is_active());
        room.set(DspPreset::auto_room(0.2, 0.7, 80.0, 0.5), 1.0);
        assert!(room.is_active());
        let mut send = vec![0.0; 256];
        send[0] = 1.0;
        let mut out = vec![0.0; 512];
        for _ in 0..8 {
            room.process_block(&send, &mut out);
            send.fill(0.0);
        }
        let energy: f32 = out.iter().map(|s| s.abs()).sum();
        assert!(energy > 0.01, "expected wet reverb tail, got {energy}");
        // Stereo spread differs between L and R combs/all-passes.
        assert_ne!(out[10], out[11]);

        room.set(DspPreset::off(), 0.0);
        for _ in 0..200 {
            out.fill(0.0);
            room.process_block(&send, &mut out);
        }
        assert!(!room.is_active());
    }
}
