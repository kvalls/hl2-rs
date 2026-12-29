//! Source SDK soundflags.h channels used by sound scripts and mixer rules.

pub(crate) const WEAPON: i32 = 1;
pub(crate) const VOICE: i32 = 2;
pub(crate) const ITEM: i32 = 3;
pub(crate) const BODY: i32 = 4;
pub(crate) const STATIC: i32 = 6;

const NAMES: [(&str, i32); 8] = [
    ("CHAN_AUTO", 0),
    ("CHAN_WEAPON", WEAPON),
    ("CHAN_VOICE", VOICE),
    ("CHAN_ITEM", ITEM),
    ("CHAN_BODY", BODY),
    ("CHAN_STREAM", 5),
    ("CHAN_STATIC", STATIC),
    ("CHAN_VOICE2", 7),
];

pub(super) fn named(text: &str) -> Option<i32> {
    let text = text.trim();
    NAMES
        .iter()
        .find_map(|&(name, channel)| name.eq_ignore_ascii_case(text).then_some(channel))
}

/// Scripts also accept numeric channels. Mixer filters accept names only.
pub(super) fn script(text: &str) -> Option<i32> {
    named(text).or_else(|| text.trim().parse().ok())
}

/// SoundEmitterSystem and CSoundPatch keep the caller's channel for raw waves.
/// A named cue leaves the choice to the host's script, including CHAN_AUTO.
pub(crate) fn raw(name: &str, channel: i32) -> Option<i32> {
    super::raw_wave(name).then_some(channel)
}

#[cfg(test)]
mod tests {
    use super::{named, raw, script, STATIC};

    #[test]
    fn raw_channels_leave_a_named_cue_to_its_script() {
        for wave in ["*engine.Idle.WAV", "#motor.Mp3"] {
            assert_eq!(raw(wave, STATIC), Some(6));
        }
        let channel = raw("Engine.Idle", STATIC);
        assert_eq!(channel, None);
        assert_eq!(channel.or(script(" chan_auto ")), Some(0));
        assert_eq!(channel.or(script("CHAN_ITEM")), Some(3));
        assert_eq!(named(" 6 "), None);
        assert_eq!(script(" 6 "), Some(6));
        assert_eq!(script("unknown"), None);
    }
}
