//! Runtime captions submitted to the shared game HUD: the remote Console speaker's chat and
//! `caption` lines. Runtime speech shows whatever the closed-caption setting says.
use hl2_ui::closecaption::{CaptionHud, Settings};
use source_ui::console::panel::{CHAT_REMOTE_RGB, Level, chat_label_end};
use std::collections::VecDeque;

const PENDING_LIMIT: usize = 4;
const CHARACTER_LIMIT: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Plain,
    Objective,
    Console,
    Agent,
}

impl Kind {
    fn speech_duration(self, duration: f32) -> f32 {
        let linger = Settings::default().linger_time;
        (duration + linger) * self.lifetime_scale() - linger
    }

    fn lifetime_scale(self) -> f32 {
        match self {
            Self::Plain | Self::Console => 1.,
            Self::Objective => 1.5,
            Self::Agent => 2.,
        }
    }
}

#[derive(Default)]
pub(super) struct RemoteSubtitles(VecDeque<(String, Kind)>);

impl RemoteSubtitles {
    pub(super) fn push_chat(&mut self, text: &str) {
        let label = chat_label_end(Level::ChatRemote, text).map(|end| &text[..end - 1]);
        let kind = if label == Some(hl2_ui::console::remote::RCON_SPEAKER) {
            Kind::Console
        } else {
            Kind::Agent
        };
        self.queue(text, kind);
    }

    pub(super) fn push_status(&mut self, text: &str) {
        self.queue(text, Kind::Agent);
    }

    pub(super) fn push_caption(&mut self, text: &str, objective: bool) {
        self.queue(
            text,
            if objective {
                Kind::Objective
            } else {
                Kind::Plain
            },
        );
    }

    fn queue(&mut self, text: &str, kind: Kind) {
        if text.trim().is_empty() {
            return;
        }
        let mut chars = text.chars();
        let mut text: String = chars.by_ref().take(CHARACTER_LIMIT).collect();
        if chars.next().is_some() {
            text.push_str("...");
        }
        if self.0.len() == PENDING_LIMIT {
            self.0.pop_front();
        }
        self.0.push_back((text, kind));
    }

    pub(super) fn submit(&mut self, captions: &CaptionHud) {
        for (line, kind) in self.0.drain(..) {
            let duration = (4. + line.chars().count() as f32 / 24.).min(15.);
            let line = match kind {
                Kind::Plain | Kind::Objective => line,
                Kind::Console | Kind::Agent => console_speech(&line),
            };
            captions.speak(&line, kind.speech_duration(duration));
        }
    }
}

fn console_speech(line: &str) -> String {
    let [r, g, b] = CHAT_REMOTE_RGB;
    let (label, body) = line.split_at(chat_label_end(Level::ChatRemote, line).unwrap_or_default());
    format!("{label}<clr:{r},{g},{b}>{body}")
}

#[cfg(test)]
mod tests {
    use super::Settings;
    #[test]
    fn speaker_label_precedes_body_color_and_native_tags_pass_through() {
        assert_eq!(
            super::console_speech("Console: <B>bold<B>"),
            "Console:<clr:115,230,255> <B>bold<B>"
        );
    }

    #[test]
    fn each_caption_source_uses_its_own_lifetime() {
        let mut subtitles = super::RemoteSubtitles::default();
        subtitles.push_caption("Plain cue", false);
        subtitles.push_caption("Objective cue", true);
        subtitles.push_chat("Agy: hi");
        subtitles.push_status("Console: Working");
        subtitles.push_caption("   ", false);
        let scales: Vec<_> = subtitles
            .0
            .iter()
            .map(|(_, kind)| kind.lifetime_scale())
            .collect();
        assert_eq!(scales, [1., 1.5, 2., 2.]);
        let linger = Settings::default().linger_time;
        for ((_, kind), scale) in subtitles.0.iter().zip(scales) {
            assert_eq!(kind.speech_duration(4.) + linger, (4. + linger) * scale);
        }
    }
}
