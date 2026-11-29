//! Runtime captions submitted to the shared game HUD: the remote Console speaker's chat and
//! `caption` lines. Runtime speech shows whatever the closed-caption setting says.
use hl2_ui::closecaption::CaptionHud;
use source_ui::console::panel::{CHAT_REMOTE_RGB, Level, chat_label_end};
use std::collections::VecDeque;

const PENDING_LIMIT: usize = 4;
const CHARACTER_LIMIT: usize = 512;

#[derive(Default)]
pub(super) struct RemoteSubtitles(VecDeque<(String, bool)>);

impl RemoteSubtitles {
    /// A remote Console chat line: its speaker label stays uncolored, its body takes the remote
    /// chat color.
    pub(super) fn push(&mut self, text: &str) {
        self.queue(text, false);
    }

    /// A `caption` line: shown as written (native caption tags such as `<clr:r,g,b>` pass).
    pub(super) fn push_caption(&mut self, text: &str) {
        self.queue(text, true);
    }

    fn queue(&mut self, text: &str, plain: bool) {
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
        self.0.push_back((text, plain));
    }

    pub(super) fn submit(&mut self, captions: &CaptionHud) {
        for (line, plain) in self.0.drain(..) {
            let duration = (4. + line.chars().count() as f32 / 24.).min(15.);
            if plain {
                // As written: white by default, colored and styled by its own caption tags.
                captions.speak(&line, duration);
            } else {
                captions.speak(&console_speech(&line), duration);
            }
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
    #[test]
    fn speaker_label_precedes_body_color_and_native_tags_pass_through() {
        assert_eq!(
            super::console_speech("Console: <B>bold<B>"),
            "Console:<clr:115,230,255> <B>bold<B>"
        );
    }

    #[test]
    fn caption_lines_queue_as_written_and_chat_lines_keep_their_color() {
        let mut subtitles = super::RemoteSubtitles::default();
        subtitles.push_caption("Too slow: three more behind you.");
        subtitles.push("Console: hi");
        subtitles.push_caption("   ");
        let queued: Vec<_> = subtitles.0.iter().cloned().collect();
        assert_eq!(
            queued,
            [
                ("Too slow: three more behind you.".to_owned(), true),
                ("Console: hi".to_owned(), false)
            ]
        );
    }
}
