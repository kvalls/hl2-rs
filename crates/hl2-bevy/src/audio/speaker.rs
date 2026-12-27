//! Per-voice approximation of the linear speaker chains in scripts/dsp_presets.txt.
//! Build coefficients and delay storage before locking the audio stream.
use super::wav::BACKEND_RATE;
use hl2_simulation::sounds::dsp::SpeakerStage;
pub(super) struct Filter(Box<[Stage]>);
enum Stage {
    Amp(f32, f32, f32),
    Band {
        b: f32,
        a1: f32,
        a2: f32,
        z1: f32,
        z2: f32,
    },
    Delay {
        line: Vec<f32>,
        at: usize,
        feedback: f32,
        gain: f32,
        low: f32,
        k: f32,
    },
}
impl Filter {
    pub(super) fn new(chain: &[SpeakerStage]) -> Option<Self> {
        if chain.is_empty() {
            return None;
        }
        let rate = BACKEND_RATE as f32;
        Some(Self(
            chain
                .iter()
                .map(|&stage| match stage {
                    SpeakerStage::Amp {
                        gain,
                        threshold,
                        mix,
                    } => Stage::Amp(gain, threshold, mix),
                    SpeakerStage::Band {
                        center,
                        width,
                        gain,
                    } => {
                        let f = center.clamp(1., rate * 0.49);
                        let w = std::f32::consts::TAU * f / rate;
                        let alpha = w.sin() * width.max(1.) / (2. * f);
                        let inv = (1. + alpha).recip();
                        Stage::Band {
                            b: gain * alpha * inv,
                            a1: -2. * w.cos() * inv,
                            a2: (1. - alpha) * inv,
                            z1: 0.,
                            z2: 0.,
                        }
                    }
                    SpeakerStage::Delay {
                        ms,
                        feedback,
                        gain,
                        cutoff,
                    } => Stage::Delay {
                        line: vec![0.; (ms.clamp(1., 2000.) * rate * 0.001) as usize],
                        at: 0,
                        feedback,
                        gain,
                        low: 0.,
                        k: 1. - (-std::f32::consts::TAU * cutoff.max(1.) / rate).exp(),
                    },
                })
                .collect(),
        ))
    }
    pub(super) fn process(&mut self, mut x: f32) -> f32 {
        for stage in self.0.iter_mut() {
            x = match stage {
                Stage::Amp(g, t, m) => *g * (x + *m * (x.clamp(-*t, *t) - x)),
                Stage::Band { b, a1, a2, z1, z2 } => {
                    let y = *b * x + *z1;
                    *z1 = *z2 - *a1 * y;
                    *z2 = -*b * x - *a2 * y;
                    y
                }
                Stage::Delay {
                    line,
                    at,
                    feedback,
                    gain,
                    low,
                    k,
                } => {
                    *low += *k * (line[*at] - *low);
                    line[*at] = x + *low * *feedback;
                    *at = (*at + 1) % line.len();
                    x + *low * *gain
                }
            };
        }
        x
    }
}
#[test]
fn speaker_chain_is_selected_and_has_local_history() {
    let presets = hl2_simulation::sounds::dsp::DspPresets::parse(
        "{ 50 LINEAR { 0 } } { 56 LINEAR { AMP 2 1 0 0 } { FLT BP 2500 3800 HI 1 } }",
    );
    assert!(Filter::new(presets.speaker(50)).is_none());
    let mut f = Filter::new(presets.speaker(56)).unwrap();
    assert!(f.process(0.5) > 0.);
    assert_ne!(f.process(0.), 0.);
    assert_eq!(Filter::new(presets.speaker(56)).unwrap().process(0.), 0.);
}
