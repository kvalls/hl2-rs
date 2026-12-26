//! The ammunition panel while he is in a vehicle: `CHudAmmo::UpdateVehicleAmmo`.

use super::effects::{Animate, EventRule, NumericHudEffects, NumericPanel};
use super::{Entry, Inventory, Weapon, WeaponHud};
use std::collections::BTreeMap;

impl WeaponHud {
    /// The vehicle he is in this frame: the rounds of its gun, below zero when it has none.
    pub fn set_vehicle(&self, rounds: Option<i32>) {
        self.numeric_effects.borrow_mut().vehicle = rounds;
    }

    /// The weapon whose ammunition shows. In a vehicle none, neither the first kind nor the
    /// second; a gun on the vehicle shows its rounds, without a clip and without an icon.
    pub(super) fn shown_weapon<'a>(
        &self,
        effects: &NumericHudEffects,
        inv: &Inventory,
        weapons: &'a BTreeMap<String, Weapon>,
    ) -> Option<&'a Weapon> {
        let Some(rounds) = effects.vehicle else {
            return weapons.get(&inv.active);
        };
        if rounds >= 0 {
            self.numeric_panel(
                &self.ammo_panel,
                &self.ammo_label,
                rounds,
                None,
                effects.panels[NumericPanel::Ammo as usize],
            );
        }
        None
    }
}

impl NumericHudEffects {
    /// The panel's events for the gun. The weapon is forgotten, so it comes back as a new one.
    pub(super) fn observe_vehicle(
        &mut self,
        time: f64,
        rules: &[Animate],
        events: &[EventRule],
        settings: &Entry,
    ) {
        let Some(rounds) = self.vehicle else {
            self.vehicle_shown = false;
            return;
        };
        self.active.clear();
        self.secondary_active.clear();
        if rounds < 0 {
            return;
        }
        let mut start = Vec::new();
        if rounds != self.ammo {
            start.push(match rounds {
                0 => "AmmoEmpty",
                _ if rounds < self.ammo => "AmmoDecreased",
                _ => "AmmoIncreased",
            });
            self.ammo = rounds;
        }
        if self.reserve != 0 {
            start.push("Ammo2Empty");
            self.reserve = 0;
        }
        if !std::mem::replace(&mut self.vehicle_shown, true) {
            start.extend(["WeaponDoesNotUseClips", "WeaponChanged"]);
        }
        for event in start {
            self.start(event, time, rules, events, settings);
        }
    }
}

#[cfg(test)]
mod tests;
