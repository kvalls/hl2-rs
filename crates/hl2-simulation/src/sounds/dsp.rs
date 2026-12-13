//! Data-driven `scripts/dsp_presets.txt` parser and distance-based room send calculation.
use source_assets::vpk::Vfs;
use std::collections::HashMap;

const DSP_PRESETS_PATH: &str = "scripts/dsp_presets.txt";

/// Parameters of one room DSP preset derived from `scripts/dsp_presets.txt`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DspPreset {
    pub id: u16,
    pub mix_min: f32,
    pub mix_max: f32,
    pub db_min: f32,
    pub db_mixdrop: f32,
    /// RT60 decay time to -60 dB in seconds (`0.0` = off).
    pub decay: f32,
    pub predelay_ms: f32,
    pub damping: f32,
    pub cutoff_hz: f32,
    pub wet: f32,
    pub echo_ms: f32,
    pub echo_feedback: f32,
    pub echo_gain: f32,
}

impl DspPreset {
    pub const fn off() -> Self {
        Self {
            id: 0,
            mix_min: 0.2,
            mix_max: 0.7,
            db_min: 80.0,
            db_mixdrop: 0.5,
            decay: 0.0,
            predelay_ms: 0.0,
            damping: 0.5,
            cutoff_hz: 8000.0,
            wet: 0.0,
            echo_ms: 0.0,
            echo_feedback: 0.0,
            echo_gain: 0.0,
        }
    }

    pub const fn auto_room(mix_min: f32, mix_max: f32, db_min: f32, db_mixdrop: f32) -> Self {
        Self {
            id: 1,
            mix_min,
            mix_max,
            db_min,
            db_mixdrop,
            decay: 0.9,
            predelay_ms: 8.0,
            damping: 0.5,
            cutoff_hz: 6000.0,
            wet: 0.12,
            echo_ms: 0.0,
            echo_feedback: 0.0,
            echo_gain: 0.0,
        }
    }
}

/// Parsed presets from `scripts/dsp_presets.txt`.
#[derive(Clone, Debug, Default)]
pub struct DspPresets {
    presets: HashMap<u16, DspPreset>,
    speakers: HashMap<u16, Vec<SpeakerStage>>,
}

impl DspPresets {
    pub fn load(vfs: &Vfs) -> Self {
        let Ok(Some(bytes)) = vfs.read(DSP_PRESETS_PATH) else {
            return Self::default();
        };
        Self::parse(&String::from_utf8_lossy(&bytes))
    }

    pub fn parse(text: &str) -> Self {
        let tokens = tokenize(text);
        let mut presets = HashMap::new();
        let mut speakers = HashMap::new();
        let mut i = 0;
        while i < tokens.len() {
            if tokens[i] != "{" {
                i += 1;
                continue;
            }
            i += 1;
            let mut header = Vec::new();
            let mut blocks: Vec<Vec<String>> = Vec::new();
            while i < tokens.len() && tokens[i] != "}" {
                if tokens[i] == "{" {
                    i += 1;
                    let mut proc = Vec::new();
                    while i < tokens.len() && tokens[i] != "}" {
                        proc.push(tokens[i].clone());
                        i += 1;
                    }
                    if tokens.get(i).map(String::as_str) == Some("}") {
                        i += 1;
                    }
                    if !proc.is_empty() {
                        blocks.push(proc);
                    }
                } else {
                    header.push(tokens[i].clone());
                    i += 1;
                }
            }
            if tokens.get(i).map(String::as_str) == Some("}") {
                i += 1;
            }
            if let Some(preset) = build_preset(&header, &blocks) {
                let stages: Vec<_> = blocks
                    .iter()
                    .filter_map(|b| SpeakerStage::parse(b))
                    .collect();
                if !stages.is_empty() {
                    speakers.insert(preset.id, stages);
                }
                presets.insert(preset.id, preset);
            }
        }
        Self { presets, speakers }
    }

    pub fn speaker(&self, id: u16) -> &[SpeakerStage] {
        self.speakers.get(&id).map_or(&[], Vec::as_slice)
    }
    pub fn get(&self, id: u16) -> DspPreset {
        if id == 0 {
            return DspPreset::off();
        }
        self.presets
            .get(&id)
            .or_else(|| self.presets.get(&1))
            .copied()
            .unwrap_or_else(|| DspPreset::auto_room(0.2, 0.7, 80.0, 0.5))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SpeakerStage {
    Amp {
        gain: f32,
        threshold: f32,
        mix: f32,
    },
    Band {
        center: f32,
        width: f32,
        gain: f32,
    },
    Delay {
        ms: f32,
        feedback: f32,
        gain: f32,
        cutoff: f32,
    },
}
impl SpeakerStage {
    fn parse(b: &[String]) -> Option<Self> {
        let n = |i| num(b, i, 0.);
        match (b.first()?.as_str(), b.get(1)?.as_str()) {
            ("AMP", _) => Some(Self::Amp {
                gain: n(1),
                threshold: n(2).max(0.),
                mix: n(3).clamp(0., 1.),
            }),
            ("FLT", "BP") => Some(Self::Band {
                center: n(2),
                width: n(3),
                gain: n(5),
            }),
            ("DLY", "PLAIN") => Some(Self::Delay {
                ms: n(2),
                feedback: n(3).clamp(0., 0.99),
                gain: n(4),
                cutoff: n(6),
            }),
            _ => None,
        }
    }
}
fn num(tokens: &[String], idx: usize, default: f32) -> f32 {
    tokens
        .get(idx)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn build_preset(header: &[String], blocks: &[Vec<String>]) -> Option<DspPreset> {
    let id = header.first()?.parse::<u16>().ok()?;
    let mix_min = num(header, 2, 0.2).clamp(0.0, 1.0);
    let mix_max = num(header, 3, 0.7).clamp(mix_min, 1.0);
    let db_min = num(header, 6, 80.0);
    let db_mixdrop = num(header, 7, 0.5).clamp(0.0, 1.0);
    if id == 0 {
        return Some(DspPreset::off());
    }
    let mut preset = DspPreset::off();
    preset.id = id;
    preset.mix_min = mix_min;
    preset.mix_max = mix_max;
    preset.db_min = db_min;
    preset.db_mixdrop = db_mixdrop;
    let mut has_effect = false;
    for proc in blocks {
        let kind = proc[0].to_ascii_uppercase();
        match kind.as_str() {
            "RVA" => {
                has_effect = true;
                let size = num(proc, 1, 50.0).max(5.0);
                let min_delay = num(proc, 2, 10.0);
                let feedbk = num(proc, 4, 0.85).clamp(0.1, 0.99);
                let gain = num(proc, 5, 1.0).max(0.0);
                let cutoff = num(proc, 6, 6000.0).clamp(200.0, 18000.0);
                preset.predelay_ms = min_delay.clamp(0.0, 100.0);
                preset.cutoff_hz = cutoff;
                preset.decay = (-3.0 * (size / 1000.0) / feedbk.log10()).clamp(0.2, 4.5);
                preset.damping = (1.0 - cutoff / 12000.0).clamp(0.05, 0.85);
                preset.wet = (gain * 0.14).clamp(0.05, 0.35);
            }
            "DLY" => {
                has_effect = true;
                let delay = num(proc, 2, 0.0);
                let feedbk = num(proc, 3, 0.0);
                let gain = num(proc, 4, 0.0);
                let cutoff = num(proc, 6, 0.0);
                preset.echo_ms = delay.clamp(0.0, 400.0);
                preset.echo_feedback = feedbk.clamp(0.0, 0.75);
                preset.echo_gain = (gain * 0.22).clamp(0.0, 0.30);
                if cutoff > 0.0 {
                    preset.cutoff_hz = preset.cutoff_hz.min(cutoff.clamp(200.0, 18000.0));
                }
            }
            "FLT" => {
                let ftype = proc.get(1).map(|s| s.to_ascii_uppercase());
                let cutoff = num(proc, 2, 0.0);
                if matches!(ftype.as_deref(), Some("LP" | "0")) && cutoff > 0.0 {
                    preset.cutoff_hz = preset.cutoff_hz.min(cutoff.clamp(200.0, 18000.0));
                }
            }
            _ => {}
        }
    }
    if !has_effect && id == 1 {
        return Some(DspPreset::auto_room(mix_min, mix_max, db_min, db_mixdrop));
    }
    Some(preset)
}

/// Computes the mono reverb send fraction for one voice based on distance (Source units)
/// and script soundlevel (`db_min`/`db_mixdrop` reduction for quiet local sounds).
pub fn send_gain(preset: &DspPreset, distance_units: Option<f32>, soundlevel: f32) -> f32 {
    if preset.wet <= 0.0 && preset.echo_gain <= 0.0 {
        return 0.0;
    }
    let drop_scale = if soundlevel > 0.0 && soundlevel < preset.db_min {
        (1.0 - preset.db_mixdrop).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let min = preset.mix_min * drop_scale;
    let max = preset.mix_max * drop_scale;
    let t = distance_units.map_or(0.0, |d| (d / 1500.0).clamp(0.0, 1.0));
    min + (max - min) * t
}

fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for line in text.lines() {
        let code = line.split("//").next().unwrap_or("");
        let bytes = code.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b' ' | b'\t' | b'\r' => i += 1,
                b'{' | b'}' => {
                    tokens.push((bytes[i] as char).to_string());
                    i += 1;
                }
                _ => {
                    let start = i;
                    while i < bytes.len() && !matches!(bytes[i], b' ' | b'\t' | b'\r' | b'{' | b'}')
                    {
                        i += 1;
                    }
                    tokens.push(String::from_utf8_lossy(&bytes[start..i]).into_owned());
                }
            }
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
{ 0 LINEAR 0.2 0.7 0.0 0.0 80 0.5
    { 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 }
}
{ 1 LINEAR 0.2 0.7 0.0 0.0 80 0.5
    { 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 }
}
{ 6 LINEAR 0.3 0.8 0.0 0.0 85 0.5
    { DFR 1.0 2 0.15 }
    { RVA 100.0 15.0 2 0.92 1.1 5000 1 0 0 0 0 0 0 0 0 0 }
    { DLY LOWPASS 400.0 0.5 0.84 LP 1500 0 LO 0 0 0 }
    { FLT LP 2500 0 MED 1.0 }
}
"#;

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_speaker_chains() {
        let root = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount_game(&root, "hl2").unwrap();
        let presets = DspPresets::load(&vfs);
        assert!(presets.speaker(50).is_empty());
        assert!(matches!(
            presets.speaker(56),
            [
                SpeakerStage::Amp { .. },
                SpeakerStage::Amp { .. },
                SpeakerStage::Band { .. },
                ..
            ]
        ));
        assert!(presets
            .speaker(57)
            .iter()
            .any(|s| matches!(s, SpeakerStage::Delay { .. })));
    }
    #[test]
    fn dsp_presets_parse_and_compute_send_gain() {
        let presets = DspPresets::parse(SAMPLE);
        assert_eq!(presets.get(0).wet, 0.0);
        let auto = presets.get(1);
        assert_eq!(auto.id, 1);
        assert!(auto.wet > 0.0 && auto.decay > 0.0);
        let tunnel = presets.get(6);
        assert_eq!(tunnel.predelay_ms, 15.0);
        assert_eq!(tunnel.echo_ms, 400.0);
        assert_eq!(tunnel.cutoff_hz, 1500.0);
        assert!(tunnel.decay > 1.0);
        assert!((send_gain(&tunnel, Some(0.0), 90.0) - 0.3).abs() < 1e-4);
        assert!((send_gain(&tunnel, Some(1500.0), 90.0) - 0.8).abs() < 1e-4);
        // Quiet sound (< db_min 85) reduces mix by db_mixdrop (0.5).
        assert!((send_gain(&tunnel, Some(0.0), 75.0) - 0.15).abs() < 1e-4);
        assert_eq!(send_gain(&presets.get(0), Some(500.0), 90.0), 0.0);
    }
}
