//! The health and suit events of the HUD's animation state.
use super::{Animate, Entry, EventRule, Inventory, NumericHudEffects};

impl NumericHudEffects {
    /// CHudHealth and CHudBattery: their animation events as the values change.
    pub(super) fn observe_vitals(
        &mut self,
        inv: &Inventory,
        time: f64,
        rules: &[Animate],
        events: &[EventRule],
        settings: &Entry,
    ) {
        let health = (inv.health as i32).max(0);
        if health != self.health {
            if health >= 20 {
                self.start("HealthIncreasedAbove20", time, rules, events, settings);
            } else if health > 0 {
                self.start("HealthIncreasedBelow20", time, rules, events, settings);
                self.start("HealthLow", time, rules, events, settings);
            }
            // CHudHealth starts nothing at zero; HudPlayerDeath comes from the
            // damage indicator's message handler.
            self.health = health;
        }
        let armor = inv.armor as i32;
        if armor != self.armor {
            if armor == 0 {
                self.start("SuitPowerZero", time, rules, events, settings);
            } else if armor < self.armor {
                self.start("SuitDamageTaken", time, rules, events, settings);
                if armor < 20 {
                    self.start("SuitArmorLow", time, rules, events, settings);
                }
            } else {
                let event = if self.armor == -1 || self.armor == 0 || armor >= 20 {
                    "SuitPowerIncreasedAbove20"
                } else {
                    "SuitPowerIncreasedBelow20"
                };
                self.start(event, time, rules, events, settings);
            }
            self.armor = armor;
        }
    }
}

/// Valve_HudPoisonDamage ("NEUROTOXIN DETECTED\nADMINISTERING ANTIDOTE"), one entry per
/// line; empty when the token is missing.
pub(super) fn poison_lines(loc: &crate::gameui::localize::Localization) -> Vec<String> {
    loc.lookup("Valve_HudPoisonDamage")
        .map_or_else(Vec::new, |value| {
            value.split('\n').map(str::to_owned).collect()
        })
}

pub(super) fn poison_text(entry: Option<&super::Entry>) -> [f32; 4] {
    entry
        .and_then(|e| e.get("TextColor"))
        .and_then(super::Entry::text)
        .and_then(super::rgba)
        .map_or([255., 170., 0., 220.], |c| {
            [c.r * 255., c.g * 255., c.b * 255., c.a * 255.]
        })
}

/// HudDamageIndicator dmg_xpos, dmg_ypos, dmg_wide, dmg_tall1, dmg_tall2, with the
/// CPanelAnimationVarAliasType defaults when the layout omits a value.
pub(super) fn damage_layout(layout: &super::Entry) -> [f32; 5] {
    let entry = layout.get("HudDamageIndicator");
    let value = |key, fallback| entry.map_or(fallback, |e| super::number(e, key, fallback));
    [
        value("dmg_xpos", 10.),
        value("dmg_ypos", 80.),
        value("dmg_wide", 30.),
        value("dmg_tall1", 300.),
        value("dmg_tall2", 240.),
    ]
}
