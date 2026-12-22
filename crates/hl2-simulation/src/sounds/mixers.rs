//! Data-driven `scripts/soundmixers.txt` group rules and mixer gain lookup.
use source_assets::vpk::Vfs;
use std::collections::HashMap;

const MIXERS_PATH: &str = "scripts/soundmixers.txt";
const DEFAULT_MIXER: &str = "default_mix";

#[derive(Clone, Debug, PartialEq)]
struct GroupRule {
    group: String,
    wave: String,
    classname: String,
    channel: Option<i32>,
    sndlvl_min: Option<f32>,
    sndlvl_max: Option<f32>,
}

/// Parsed `GROUPRULES` and named sound mixers from `scripts/soundmixers.txt`.
#[derive(Clone, Debug, Default)]
pub struct SoundMixers {
    rules: Vec<GroupRule>,
    mixers: HashMap<String, HashMap<String, f32>>,
}

impl SoundMixers {
    pub fn load(vfs: &Vfs) -> Self {
        let Ok(Some(bytes)) = vfs.read(MIXERS_PATH) else {
            return Self::default();
        };
        Self::parse(&String::from_utf8_lossy(&bytes))
    }

    pub fn parse(text: &str) -> Self {
        let tokens = tokenize(text);
        let mut i = 0;
        let mut rules = Vec::new();
        let mut mixers = HashMap::new();
        while i < tokens.len() {
            let name = tokens[i].to_ascii_lowercase();
            i += 1;
            if tokens.get(i).map(String::as_str) != Some("{") {
                continue;
            }
            i += 1;
            if name == "grouprules" {
                let mut fields = Vec::with_capacity(11);
                while i < tokens.len() && tokens[i] != "}" {
                    fields.push(tokens[i].as_str());
                    i += 1;
                    if fields.len() == 11 {
                        rules.push(GroupRule {
                            group: fields[0].to_ascii_lowercase(),
                            wave: fields[1].replace('\\', "/").to_ascii_lowercase(),
                            classname: fields[2].to_ascii_lowercase(),
                            channel: parse_channel(fields[3]),
                            sndlvl_min: parse_opt_f32(fields[4]),
                            sndlvl_max: parse_opt_f32(fields[5]),
                        });
                        fields.clear();
                    }
                }
            } else {
                let mut groups = HashMap::new();
                while i + 1 < tokens.len() && tokens[i] != "}" {
                    let group = tokens[i].to_ascii_lowercase();
                    i += 1;
                    if tokens[i] == "}" {
                        break;
                    }
                    if let Ok(value) = tokens[i].trim().parse::<f32>() {
                        groups.insert(group, value);
                    }
                    i += 1;
                }
                mixers.insert(name, groups);
            }
            if tokens.get(i).map(String::as_str) == Some("}") {
                i += 1;
            }
        }
        Self { rules, mixers }
    }

    /// Gain from the active sound mixer (`mixer_name`, falling back to `Default_Mix`) for
    /// the first matching group in `GROUPRULES` that the mixer defines, or `1.0` if none matches.
    pub fn gain(
        &self,
        mixer_name: Option<&str>,
        wave_path: &str,
        classname: &str,
        channel: i32,
        soundlevel: f32,
    ) -> f32 {
        let Some(mixer) = mixer_name
            .and_then(|n| self.mixers.get(&n.to_ascii_lowercase()))
            .or_else(|| self.mixers.get(DEFAULT_MIXER))
        else {
            return 1.0;
        };
        let trimmed =
            wave_path.trim_start_matches(['*', '#', '@', '<', '>', '^', ')', '(', '!', '$']);
        for rule in &self.rules {
            if !rule.wave.is_empty() && !wave_contains(trimmed, &rule.wave) {
                continue;
            }
            if !rule.classname.is_empty() && !ascii_contains_ci(classname, &rule.classname) {
                continue;
            }
            if rule.channel.is_some_and(|ch| ch != channel) {
                continue;
            }
            if rule.sndlvl_min.is_some_and(|min| soundlevel < min) {
                continue;
            }
            if rule.sndlvl_max.is_some_and(|max| soundlevel > max) {
                continue;
            }
            if let Some(&value) = mixer.get(&rule.group) {
                return value;
            }
        }
        1.0
    }
}

fn parse_opt_f32(s: &str) -> Option<f32> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.parse().ok()).flatten()
}

fn parse_channel(s: &str) -> Option<i32> {
    match s.trim().to_ascii_lowercase().as_str() {
        "chan_auto" => Some(0),
        "chan_weapon" => Some(1),
        "chan_voice" => Some(2),
        "chan_item" => Some(3),
        "chan_body" => Some(4),
        "chan_stream" => Some(5),
        "chan_static" => Some(6),
        "chan_voice2" => Some(7),
        _ => None,
    }
}

fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("");
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b' ' | b'\t' | b'\r' => i += 1,
                b'{' | b'}' => {
                    tokens.push((bytes[i] as char).to_string());
                    i += 1;
                }
                b'"' => {
                    i += 1;
                    let start = i;
                    while i < bytes.len() && bytes[i] != b'"' {
                        i += 1;
                    }
                    tokens.push(String::from_utf8_lossy(&bytes[start..i]).into_owned());
                    if i < bytes.len() {
                        i += 1;
                    }
                }
                _ => {
                    let start = i;
                    while i < bytes.len()
                        && !matches!(bytes[i], b' ' | b'\t' | b'\r' | b'{' | b'}' | b'"')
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

fn ascii_contains_ci(haystack: &str, needle_lower: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    n.is_empty()
        || h.windows(n.len())
            .any(|w| w.iter().zip(n).all(|(a, b)| a.to_ascii_lowercase() == *b))
}

/// Checks if normalized `wave_path` (or `'/' + wave_path` for rules like `"/vort"`) contains
/// `pattern_lower` with `'\\'` folded to `'/'`. Zero heap allocations.
fn wave_contains(wave_path: &str, pattern_lower: &str) -> bool {
    let h = wave_path.as_bytes();
    let n = pattern_lower.as_bytes();
    if n.is_empty() {
        return true;
    }
    let norm = |b: u8| {
        if b == b'\\' {
            b'/'
        } else {
            b.to_ascii_lowercase()
        }
    };
    if h.windows(n.len())
        .any(|w| w.iter().zip(n).all(|(&a, &b)| norm(a) == b))
    {
        return true;
    }
    n[0] == b'/' && h.len() + 1 >= n.len() && n[1..].iter().zip(h).all(|(&b, &a)| b == norm(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
"GROUPRULES"
{
    "bullethit"           "impact_bullet" ""       ""           ""    ""  "50" "0" "0" "100" "40"
    "Explosions"          "explo"         ""       ""           "120" ""  "50" "0" "1" "100" "40"
    "Player_Suit"         "fvox/"         "Player" ""           ""    ""  "50" "0" "0" "100" "40"
    "Player_Weapons_Loud" "weapon"        "Player" ""           "140" ""  "50" "0" "1" "100" "40"
    "NPC_Voice"           ""              "NPC"    "CHAN_VOICE" ""    ""  "50" "0" "1" "100" "40"
    "Music"               "music/"        ""       ""           ""    ""  "25" "1" "1" "75"  "40"
    "Weapons"             "weapon"        ""       ""           "120" ""  "50" "0" "0" "100" "40"
    "Commentary"          "commentary/"   ""       ""           ""    ""  "50" "0" "0" "100" "40"
    "All"                 ""              ""       ""           ""    ""  "50" "0" "0" "100" "40"
}
"Default_Mix"
{
    "Explosions"          "0.90"
    "Player_Weapons_Loud" "1.0"
    "Player_Suit"         "0.56"
    "Weapons"             "0.79"
    "bullethit"           "0.67"
    "Music"               "0.81"
    "Commentary"          "1.00"
    "All"                 "0.72"
}
"Citadel_Dialog_Only"
{
    "NPC_Voice"           "0.72"
    "Music"               "0.81"
    "All"                 "0.01"
}
"#;

    #[test]
    fn soundmixers_matches_rules_order_and_named_mixer_override() {
        let m = SoundMixers::parse(SAMPLE);
        assert_eq!(
            m.gain(None, "weapons/357/357_fire2.wav", "Player", 1, 140.),
            1.0
        );
        assert_eq!(
            m.gain(None, "weapons/357/357_fire2.wav", "NPC", 1, 140.),
            0.79
        );
        assert_eq!(m.gain(None, "^weapons/explode3.wav", "", 0, 140.), 0.90);
        assert_eq!(m.gain(None, "fvox/bell.wav", "Player", 2, 0.), 0.56);
        assert_eq!(
            m.gain(
                None,
                "physics\\concrete\\concrete_impact_bullet1.wav",
                "",
                0,
                75.
            ),
            0.67
        );
        assert_eq!(m.gain(None, "#music/hl2_song1.mp3", "", 0, 0.), 0.81);
        assert_eq!(m.gain(None, "ambient/wind.wav", "", 0, 75.), 0.72);
        assert_eq!(
            m.gain(
                Some("Citadel_Dialog_Only"),
                "vo/br_welcome.wav",
                "NPC",
                2,
                75.
            ),
            0.72
        );
        assert_eq!(
            m.gain(Some("Citadel_Dialog_Only"), "ambient/wind.wav", "", 0, 75.),
            0.01
        );
        assert_eq!(
            SoundMixers::default().gain(None, "ambient/wind.wav", "", 0, 75.),
            1.0
        );
    }
}
