//! HudSquadStatus: the installed panel layout positions the icons and status
//! text. HudAnimations drives the last member and following text colors.
use super::scheme::{alpha, color, number};
use super::{Entry, NumericPanel, NumericProperty, PanelEffects, PanelLayout, WeaponHud};
use crate::gameui::localize::Localization;
use glam::{vec2, Vec2};
use source_ui::canvas::{Color, MutexCell, Rect};

/// HudSquadStatus inputs for one frame (SDK HL2 local squad fields).
#[derive(Clone, Copy, Debug, Default)]
pub struct SquadStatus {
    pub members: usize,
    pub medics: usize,
    pub following: bool,
}

#[derive(Clone, Copy)]
struct SquadAnim {
    members: usize,
    following: bool,
    added: bool,
    alpha: f32,
    last_at: f64,
}

impl Default for SquadAnim {
    fn default() -> Self {
        Self {
            members: 0,
            following: true,
            added: false,
            alpha: 0.,
            last_at: 0.,
        }
    }
}

pub(super) struct SquadHud {
    panel: Option<PanelLayout>,
    icon: Vec2,
    gap: f32,
    tint: Color,
    rounded: bool,
    following_text: String,
    anim: MutexCell<SquadAnim>,
}

impl SquadHud {
    pub(super) fn new(loc: &Localization, entry: Option<&Entry>) -> Self {
        let value = |key, fallback| entry.map_or(fallback, |e| number(e, key, fallback));
        let default = Color::from_rgba(255, 220, 0, 160);
        Self {
            // Without an installed layout entry, fall back to the installed
            // panel's anchor (lower right), never the top-left origin.
            panel: Some(entry.map_or_else(
                || PanelLayout {
                    x: "r80".into(),
                    y: 432.,
                    width: 102.,
                    height: 36.,
                    text: vec2(8., 20.),
                    digit: vec2(50., 2.),
                    secondary: vec2(98., 16.),
                },
                PanelLayout::read,
            )),
            icon: vec2(value("IconInsetX", 8.), value("IconInsetY", 8.)),
            gap: value("IconGap", 20.),
            tint: entry.map_or(default, |e| color(e, "SquadIconColor", default)),
            rounded: value("PaintBackgroundType", 0.) == 2.,
            following_text: loc.text("#Valve_Hud_SQUAD_FOLLOWING"),
            anim: MutexCell::new(SquadAnim::default()),
        }
    }
}

impl WeaponHud {
    fn squad_effects(&self, anim: &mut SquadAnim, status: SquadStatus, time: f64) -> PanelEffects {
        let mut effects = self.numeric_effects.borrow_mut();
        let panel = NumericPanel::SquadStatus as usize;
        let rules = &self.animation_rules;
        let events = &self.animation_events;
        if anim.members != status.members {
            anim.added = status.members > anim.members;
            anim.members = status.members;
            let mut start = self.squad.tint.to_array().map(|c| c * 255.);
            let event = if anim.added {
                start[3] = 0.;
                "SquadMemberAdded"
            } else {
                "SquadMemberLeft"
            };
            effects.stop_property("HudSquadStatus", "LastMemberColor");
            effects.panels[panel].values[NumericProperty::LastMemberColor as usize] = start;
            effects.start(event, time, rules, events, &self.settings);
        }
        if anim.following != status.following {
            anim.following = status.following;
            let event = if status.following {
                "SquadMembersFollowing"
            } else {
                "SquadMembersStationed"
            };
            effects.stop_property("HudSquadStatus", "SquadTextColor");
            effects.start(event, time, rules, events, &self.settings);
        }
        effects.panels[panel]
    }

    /// The host advances the shared animation controller in draw_status first.
    pub fn draw_squad(&self, status: SquadStatus, time: f64) {
        let mut anim = self.squad.anim.borrow_mut();
        if time < anim.last_at {
            *anim = SquadAnim::default();
        }
        let step = (time - anim.last_at) as f32 * 2.5;
        anim.last_at = time;
        if status.members == 0 && anim.members == 0 && anim.alpha <= 0. {
            return;
        }
        let panel = self.squad_effects(&mut anim, status, time);
        let target = if anim.members > 0 { 1. } else { 0. };
        anim.alpha += (target - anim.alpha).clamp(-step, step);
        if anim.alpha <= 0. {
            return;
        }

        let _frame = self.framed();
        let squad = &self.squad;
        let viewport = self.canvas_size();
        let scale = crate::proportional::scale(viewport);
        let rect = squad
            .panel
            .as_ref()
            .map_or(Rect::default(), |p| p.rect(scale, viewport));
        if squad.rounded {
            self.rounded_box(
                rect,
                alpha(panel.color(NumericProperty::Background), anim.alpha),
            );
        }
        let origin = vec2(rect.x, rect.y);
        let icon = origin + squad.icon * scale;
        let x = |i: usize| icon.x + i as f32 * squad.gap * scale;
        let last = alpha(panel.color(NumericProperty::LastMemberColor), anim.alpha);
        let normal = alpha(squad.tint, anim.alpha);
        self.canvas.additive(true);
        for i in 0..anim.members {
            let glyph = if i < status.medics { "M" } else { "C" };
            let color = if anim.added && i + 1 == anim.members {
                last
            } else {
                normal
            };
            self.numbers.draw(glyph, x(i), icon.y, color);
        }
        if !anim.added && last.a > 0. {
            self.numbers.draw("C", x(anim.members), icon.y, last);
        }
        // Transient commands are on, so the stationed line is hidden.
        if anim.following && !squad.following_text.is_empty() {
            let offset = squad.panel.as_ref().map_or(vec2(8., 20.), |p| p.text);
            let text = origin + offset * scale;
            let tint = alpha(panel.color(NumericProperty::SquadTextColor), anim.alpha);
            self.labels
                .draw(&squad.following_text, text.x, text.y, tint);
        }
        self.canvas.additive(false);
    }
}

#[cfg(test)]
mod tests {
    use super::{SquadHud, SquadStatus, WeaponHud};
    use crate::gameui::localize::Localization;
    use glam::vec2;
    use source_assets::{keyvalues, vpk::Vfs};
    use source_ui::canvas::{Canvas, Rect};

    #[test]
    fn squad_panel_without_a_layout_entry_falls_back_to_the_lower_right() {
        let squad = SquadHud::new(&Localization::default(), None);
        let panel = squad.panel.expect("fallback panel");
        let rect = panel.rect_for(vec2(1280., 960.));
        assert!(
            rect.x > 640.,
            "fallback must not anchor at the top-left: {rect:?}"
        );
    }

    #[test]
    fn squad_panel_uses_the_active_layout_and_icon_overrides() {
        let layout = keyvalues::parse_resource(
            br#"Root {
            HudSquadStatus [$DECK] { xpos 1 }
            HudSquadStatus [!$DECK] { xpos r80 ypos 340 wide 72 tall 32
                IconInsetX 4 IconInsetY 2 IconGap 16 text_xpos 7 text_ypos 22 }
        }"#,
        )
        .unwrap();
        let squad = SquadHud::new(&Localization::default(), layout[0].get("HudSquadStatus"));
        let panel = squad.panel.unwrap();
        assert_eq!(
            panel.rect_for(vec2(1280., 960.)),
            Rect::new(1120., 680., 144., 64.)
        );
        assert_eq!(panel.text, vec2(7., 22.));
        assert_eq!(squad.icon, vec2(4., 2.));
        assert_eq!(squad.gap, 16.);
    }

    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn owned_squad_panel_uses_the_right_aligned_layout_and_draws_inside_it() {
        let root = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount_game(&root, "hl2").unwrap();
        let canvas = Canvas::default();
        canvas.resize(640., 480.);
        let hud = WeaponHud::load(&vfs, canvas.clone()).unwrap();
        let panel = hud.squad.panel.as_ref().expect("desktop HudSquadStatus");
        assert_eq!(
            panel.rect_for(vec2(640., 480.)),
            Rect::new(520., 380., 104., 46.)
        );
        assert_eq!(panel.text, vec2(8., 34.));
        assert_eq!(hud.squad.icon, vec2(8., 0.));
        assert_eq!(hud.squad.gap, 24.);
        let status = SquadStatus {
            members: 2,
            medics: 1,
            following: true,
        };
        hud.draw_squad(status, 0.);
        hud.numeric_effects.borrow_mut().advance(0.7);
        hud.draw_squad(status, 0.7);
        let quads = canvas.drain();
        assert!(quads.iter().any(|q| q.additive && q.destination.x > 550.));
        assert!(quads
            .iter()
            .all(|q| q.destination.x >= 520. && q.destination.y >= 380.));
    }
}
