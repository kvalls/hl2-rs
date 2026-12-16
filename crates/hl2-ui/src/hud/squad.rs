//! HudSquadStatus (hud_squadstatus.cpp): the player-squad member icons and
//! status line. Icons are HudNumbers glyphs ('M' medics first, then 'C') at
//! the class-default insets (no installed .res override exists); the panel
//! fades over 0.4 s and a departed member leaves a fading ghost icon. The
//! stationed line shows only with transient commands off (the SDK default
//! is on, so it stays hidden).
use super::scheme::alpha;
use super::WeaponHud;
use crate::gameui::localize::Localization;
use source_ui::canvas::{Color, MutexCell};

/// `player_squad_transient_commands` (SDK default 1).
const TRANSIENT_SQUAD_COMMANDS: bool = true;

/// HudSquadStatus inputs for one frame (SDK `m_HL2Local` squad fields):
/// commandable member and medic counts and whether the squad is following.
#[derive(Clone, Copy, Debug, Default)]
pub struct SquadStatus {
    pub members: usize,
    pub medics: usize,
    pub following: bool,
}

/// HudSquadStatus animation state (0.4 s fades; the last-member ghost after
/// a departure decays over the same window).
#[derive(Clone, Copy, Debug)]
struct SquadAnim {
    members: usize,
    following: bool,
    alpha: f32,
    ghost_until: f64,
    last_at: f64,
}

impl Default for SquadAnim {
    fn default() -> Self {
        Self {
            members: 0,
            following: true,
            alpha: 0.,
            ghost_until: 0.,
            last_at: 0.,
        }
    }
}

/// The squad panel's localized lines and animation state.
pub(super) struct SquadHud {
    following_text: String,
    stationed_text: String,
    anim: MutexCell<SquadAnim>,
}

impl SquadHud {
    pub(super) fn new(loc: &Localization) -> Self {
        Self {
            following_text: loc.text("#Valve_Hud_SQUAD_FOLLOWING"),
            stationed_text: loc.text("#Valve_Hud_SQUAD_STATIONED"),
            anim: MutexCell::new(SquadAnim::default()),
        }
    }
}

impl WeaponHud {
    /// Draw the squad status (see module docs). Colors are the class
    /// defaults (255 220 0 160).
    pub fn draw_squad(&self, status: SquadStatus, time: f64) {
        let _frame = self.framed();
        let mut anim = self.squad.anim.borrow_mut();
        let dt = (time - anim.last_at).max(0.) as f32;
        anim.last_at = time;
        if status.members != anim.members {
            if status.members < anim.members {
                anim.ghost_until = time + 0.4;
            }
            anim.members = status.members;
        }
        anim.following = status.following;
        let target = if anim.members > 0 { 1. } else { 0. };
        anim.alpha = (anim.alpha + (target - anim.alpha).clamp(-dt * 2.5, dt * 2.5)).clamp(0., 1.);
        let ghost = time < anim.ghost_until;
        if anim.alpha <= 0. && !ghost {
            return;
        }
        let scale = crate::proportional::scale(self.canvas_size());
        let color = alpha(Color::new(1., 220. / 255., 0., 160. / 255.), anim.alpha);
        for i in 0..anim.members {
            let glyph = if i < status.medics { "M" } else { "C" };
            self.numbers
                .draw(glyph, (8. + i as f32 * 20.) * scale, 8. * scale, color);
        }
        if ghost {
            let fade = ((anim.ghost_until - time) / 0.4).clamp(0., 1.) as f32;
            let ghost_color = Color::new(
                1.,
                220. / 255.,
                0.,
                160. / 255. * fade * anim.alpha.max(fade),
            );
            self.numbers.draw(
                "C",
                (8. + anim.members as f32 * 20.) * scale,
                8. * scale,
                ghost_color,
            );
        }
        let text = if anim.following {
            Some(self.squad.following_text.as_str())
        } else if !TRANSIENT_SQUAD_COMMANDS {
            Some(self.squad.stationed_text.as_str())
        } else {
            None
        };
        if let Some(text) = text.filter(|t| !t.is_empty() && anim.alpha > 0.) {
            self.labels.draw(text, 8. * scale, 20. * scale, color);
        }
    }
}
