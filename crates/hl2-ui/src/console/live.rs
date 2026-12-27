//! The live console: the developer console docked over the running game. It takes the keyboard
//! and the pointer as the console window does, but the mode stays [`Mode::Gameplay`], so nothing
//! pauses. Off unless a contributor enables it; the contributor says where it starts, and
//! draws it in its colors. While it is enabled or open, every way to open or close the console
//! ([`Console::toggle`], `toggleconsole`, `showconsole`, `hideconsole`) means this one.
//! Its log can also show alone ([`LiveView::Log`]): that takes no input and is not "open".

use super::{Console, Effect, Mode};
use source_ui::canvas::{Color, Rect, WHITE};
use source_ui::console::panel::Dock;
use source_ui::input::Input;

/// The colors a contributor draws it in.
#[derive(Clone, Copy)]
pub struct LiveLook {
    pub backing: Color,
    /// Behind its popups.
    pub popup: Color,
    /// Behind a popup's chosen row.
    pub highlight: Color,
}

/// How much of it shows over the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveView {
    Hidden,
    /// Its log, to look at while playing.
    Log,
    /// All of it, taking the input.
    Open,
}

#[derive(Default)]
pub(super) struct LiveConsole {
    /// The ways to open the console mean this one.
    enabled: bool,
    /// Stays set under the pause menu: the console is back when the game goes on.
    open: bool,
    /// Its log shows while it is not open.
    log: bool,
    /// Its top edge in canvas pixels.
    top: f32,
}

impl Console {
    /// Makes the console open over the running game; `false` closes it.
    pub fn enable_live_console(&mut self, on: bool) {
        self.live.enabled = on;
        self.live.open &= on;
        self.sync_live_console();
    }

    pub fn live_console_enabled(&self) -> bool {
        self.live.enabled
    }

    /// Shows it as asked, enabled or not.
    pub fn show_live_console(&mut self, view: LiveView) {
        self.live.open = view == LiveView::Open;
        self.live.log = view == LiveView::Log;
        self.shell.key_repeat.cancel();
        self.sync_live_console();
    }

    /// What shows of it whenever a game is played and nothing lies over it.
    pub fn live_console_view(&self) -> LiveView {
        match (self.live.open, self.live.log) {
            (true, _) => LiveView::Open,
            (false, true) => LiveView::Log,
            (false, false) => LiveView::Hidden,
        }
    }

    /// It or its log is on the screen.
    pub fn live_console_visible(&self) -> bool {
        self.live_console_view() != LiveView::Hidden && self.live_console_allowed()
    }

    /// Moves its top edge (canvas pixels).
    pub fn place_live_console(&mut self, top: f32) {
        self.live.top = top;
        self.sync_live_console();
    }

    /// It is on the screen and takes the input.
    pub fn live_console_open(&self) -> bool {
        self.live.open && self.live_console_allowed()
    }

    /// The console is on the screen, as its window or over the game.
    pub fn console_shown(&self) -> bool {
        self.console_open() || self.live_console_open()
    }

    /// Where it is, in canvas pixels.
    pub fn live_console_bounds(&self) -> Rect {
        let log_only = self.live_console_view() == LiveView::Log;
        let height = self.shell.panel.docked_height(&self.canvas, log_only);
        Rect::new(0., self.live.top, self.canvas.width(), height)
    }

    /// A game is played and nothing lies over it.
    fn live_console_allowed(&self) -> bool {
        self.mode == Mode::Gameplay
            && !self.background_level
            && !self.is_background_loading()
            && self.loading_dialog.is_none()
            && self.video_panel.is_none()
            && self.confirm_box.is_none()
    }

    /// Opens or closes it; `false` when the console window is the one to open or close.
    pub(super) fn toggle_live_console(&mut self) -> bool {
        if !(self.live.enabled || self.live.open) || !self.live_console_allowed() {
            return false;
        }
        self.live.open = !self.live.open && self.config.keyboard.developer_console;
        self.shell.key_repeat.cancel();
        self.sync_live_console();
        true
    }

    /// Closes it; a log shown before it is back.
    pub fn close_live_console(&mut self) {
        self.live.open = false;
        self.sync_live_console();
    }

    /// Keeps the panel docked exactly while it shows here.
    pub(super) fn sync_live_console(&mut self) {
        let dock = self.live_console_visible().then(|| Dock {
            area: self.live_console_bounds(),
            log_only: !self.live.open,
        });
        self.shell.panel.set_dock(dock);
    }

    /// Its input, or `None` while it is not shown. The wheel scrolls it only under the pointer.
    pub(super) fn live_console_input(&mut self, input: &Input) -> Option<Vec<Effect>> {
        self.sync_live_console();
        if !self.live_console_open() {
            return None;
        }
        let mut share = input.clone();
        if !input.pointer.is_some_and(|p| self.live_console_contains(p)) {
            share.wheel = 0.;
        }
        Some(self.console_input(&share))
    }

    /// Whether `point` is on it or its popup, which can reach past it.
    pub fn live_console_contains(&self, point: glam::Vec2) -> bool {
        self.live_console_open()
            && (self.live_console_bounds().contains(point)
                || self.completion_bounds().is_some_and(|r| r.contains(point)))
    }

    /// Escape: a popup or a history search goes first, then the console. `false` while it is not
    /// shown.
    pub(super) fn escape_live_console(&mut self) -> bool {
        if !self.live_console_open() {
            return false;
        }
        let panel = &mut self.shell.panel;
        if !panel.dismiss_clipboard_menu() && !panel.editor.dismiss() {
            self.close_live_console();
        }
        true
    }

    /// Draws it in the contributor's colors.
    pub fn draw_live_console(&self, time: f64, look: LiveLook) {
        if self.live_console_visible() {
            let r = self.live_console_bounds();
            self.canvas.rectangle(r.x, r.y, r.w, r.h, look.backing);
            let mut theme = self.theme.focus_faded(1., true);
            theme.menu_bg = look.popup;
            theme.selection_bg = look.highlight;
            theme.selection_text = WHITE;
            self.draw_console_panel(&theme, &theme, (true, false), time, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::Window;
    use source_ui::input::Key;

    /// A console over a game, with a contributor that enabled this one.
    fn console() -> Console {
        let mut console = Console::default();
        console.enable_live_console(true);
        console
    }

    fn enter(console: &mut Console, line: &str) -> Vec<Effect> {
        console.input(&Input {
            text: line.into(),
            keys: [Key::Enter].into_iter().collect(),
            ..Default::default()
        })
    }

    #[test]
    fn it_opens_over_the_game_without_pausing_and_runs_what_is_typed() {
        let mut console = console();
        console.toggle();
        assert!(console.live_console_open() && !console.console_open());
        assert!(!console.paused());
        enter(&mut console, "sv_cheats 1");
        assert!(console.cheats && console.live_console_open());
        console.toggle();
        assert!(!console.live_console_open() && !console.paused());
    }

    #[test]
    fn the_console_commands_open_and_close_it() {
        let mut console = console();
        for (command, open) in [
            ("showconsole", true),
            ("showconsole", true),
            ("hideconsole", false),
            ("hideconsole", false),
            ("toggleconsole", true),
        ] {
            console.submit(command);
            assert_eq!(console.live_console_open(), open, "{command}");
            assert!(!console.console_open() && !console.paused());
        }
        console.config.keyboard.developer_console = false;
        console.toggle();
        console.toggle();
        assert!(!console.console_shown(), "con_enable 0 keeps it closed");
    }

    #[test]
    fn menus_and_background_maps_get_the_console_window() {
        let mut off = Console::default();
        off.toggle();
        assert!(off.console_open() && off.paused(), "not enabled");

        let mut paused = console();
        paused.set_mode(Mode::Pause);
        paused.toggle();
        assert!(paused.console_open() && !paused.live_console_open());

        let mut menu = console();
        menu.level_loaded(true);
        menu.toggle();
        assert!(menu.console_open() && !menu.live_console_open());
    }

    #[test]
    fn pausing_hides_it_until_the_game_goes_on() {
        let mut console = console();
        console.toggle();
        enter(&mut console, "pause");
        assert!(console.paused() && !console.console_shown());
        console.set_mode(Mode::Gameplay);
        assert!(console.live_console_open());
        // Closing the console window over the pause menu closes the console for good.
        console.set_mode(Mode::Pause);
        console.toggle();
        assert!(console.console_open());
        console.toggle();
        assert!(!console.paused() && !console.console_shown());
    }

    #[test]
    fn escape_ends_its_popup_then_closes_it_and_a_new_map_does_too() {
        let mut console = console();
        console.toggle();
        console.input(&Input {
            text: "sv_".into(),
            ..Default::default()
        });
        assert!(console.shell.panel.editor.can_dismiss());
        // The list opens below the entry, off the log, and is the console's to click.
        let popup = console.completion_bounds().unwrap();
        let layout = console.shell.panel.dialog_layout(&console.canvas);
        let entry = layout.canvas(layout.entry);
        assert_eq!(popup.y, entry.y + entry.h);
        let last_row = glam::vec2(popup.x + 5., popup.y + popup.h - 2.);
        assert!(!console.live_console_bounds().contains(last_row));
        assert!(console.live_console_contains(last_row));
        console.escape_pressed();
        console.escape_released();
        assert!(console.live_console_open());
        console.escape_pressed();
        assert!(!console.live_console_open() && !console.paused());
        console.escape_pressed();
        assert_eq!(console.mode(), Mode::Pause);

        console.set_mode(Mode::Gameplay);
        console.toggle();
        console.level_loaded(false);
        assert!(!console.console_shown());
    }

    #[test]
    fn it_leaves_the_window_placement_alone_and_turning_it_off_closes_it() {
        let mut console = console();
        let window = console.window_bounds(Window::Console);
        console.toggle();
        console.place_live_console(100.);
        let bounds = console.live_console_bounds();
        assert_eq!((bounds.y, bounds.w), (100., console.canvas.width()));
        console.enable_live_console(false);
        assert!(!console.console_shown());
        assert_eq!(console.window_bounds(Window::Console), window);
    }

    #[test]
    fn its_log_alone_shows_over_the_game_and_takes_no_input() {
        let mut console = Console::default();
        console.show_live_console(LiveView::Log);
        assert!(console.live_console_visible());
        assert!(!console.console_shown() && !console.paused());
        enter(&mut console, "sv_cheats 1");
        assert!(!console.cheats && console.input_line().is_empty());
        // The pause menu hides it, and a new map keeps it.
        console.escape_pressed();
        assert!(console.paused() && !console.live_console_visible());
        console.set_mode(Mode::Gameplay);
        console.level_loaded(false);
        assert!(console.live_console_visible());
        console.show_live_console(LiveView::Hidden);
        assert!(!console.live_console_visible());
    }

    #[test]
    fn the_console_opens_from_its_log_and_goes_back_to_it() {
        let mut console = console();
        console.show_live_console(LiveView::Log);
        let log = console.live_console_bounds();
        console.toggle();
        assert_eq!(console.live_console_view(), LiveView::Open);
        assert!(console.live_console_bounds().h > log.h);
        console.enable_live_console(false);
        assert_eq!(console.live_console_view(), LiveView::Log);
        assert_eq!(console.live_console_bounds(), log);
    }

    #[test]
    fn opened_without_being_enabled_it_closes_as_usual() {
        let close: [fn(&mut Console); 3] = [Console::toggle, Console::escape_pressed, |console| {
            drop(console.submit("hideconsole"))
        }];
        for close in close {
            let mut console = Console::default();
            console.show_live_console(LiveView::Open);
            assert!(console.live_console_open());
            close(&mut console);
            assert!(!console.console_shown() && !console.paused());
            assert_eq!(console.live_console_view(), LiveView::Hidden);
        }
    }

    #[test]
    fn the_wheel_scrolls_it_only_under_the_pointer() {
        let mut console = console();
        for n in 0..200 {
            console.log(format!("line {n}"));
        }
        console.toggle();
        let bounds = console.live_console_bounds();
        let mut wheel = |y: f32| {
            console.input(&Input {
                pointer: Some(glam::vec2(bounds.w * 0.5, y)),
                wheel: 3.,
                ..Default::default()
            });
            console.shell.panel.scroll
        };
        assert_eq!(wheel(bounds.h + 50.), 0);
        assert!(wheel(bounds.h * 0.5) > 0);
    }
}
