//! The player's air: `CBasePlayer::WaterMove`, and of `CheckTimeBasedDamage` what gives back
//! the health that drowning took.

use super::{DamageInfo, Inventory, PlayerDamage, DMG_DROWN, DMG_DROWNRECOVER};
use glam::Vec3;
use serde::Serialize;

/// AIRTIME, seconds.
const AIR: f64 = 7.;
/// DROWNING_DAMAGE_MAX: health a second.
const DROWNING: f32 = 10.;

#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct Breath {
    /// m_AirFinished.
    lasts_until: f64,
    /// When he last breathed or held his breath.
    seen: Option<f64>,
    /// m_PainFinished.
    hurts_at: f64,
    /// m_idrowndmg less m_idrownrestored.
    pub(super) owed: f32,
}

impl Breath {
    /// CHL2_Player::OnTakeDamage on drowning: the first hit, then those while it still owes
    /// health. The hit under way is part of what is owed.
    pub(super) fn gasp(&self) -> &'static str {
        if self.owed > DROWNING {
            "Player.DrownContinue"
        } else {
            "Player.DrownStart"
        }
    }
}

impl PlayerDamage {
    /// Once a tick. `air`: the eyes are over water, or the suit has power for its breather.
    pub fn breathe(&mut self, inv: &Inventory, now: f64, air: bool) -> Option<DamageInfo> {
        if inv.health <= 0. {
            return None;
        }
        let breath = &mut self.breath;
        // A new life, another map, or he flew through the walls meanwhile.
        if (breath.seen).is_none_or(|seen| (now - seen).abs() > 0.5) {
            breath.lasts_until = now + AIR;
        }
        breath.seen = Some(now);
        let lasts_until = breath.lasts_until;
        if air {
            if lasts_until < now {
                self.sounds.push("Player.DrownStart");
            }
            breath.lasts_until = now + AIR;
            if breath.owed > 0. {
                self.bits_damage_type |= DMG_DROWNRECOVER;
                self.bits_damage_type &= !DMG_DROWN;
            }
            return None;
        }
        self.bits_damage_type &= !DMG_DROWNRECOVER;
        if lasts_until >= now {
            self.bits_damage_type &= !DMG_DROWN;
            return None;
        }
        if breath.hurts_at >= now {
            return None;
        }
        breath.hurts_at = now + 1.;
        breath.owed += DROWNING;
        Some(DamageInfo::new(DROWNING, DMG_DROWN, Vec3::ZERO))
    }

    /// Every two seconds in the air: up to ten of what drowning took.
    pub(super) fn recover_from_drowning(&mut self, inv: &mut Inventory) {
        let back = self.breath.owed.min(10.);
        if inv.health > 0. {
            inv.health = (inv.health + back).min(100.);
        }
        self.breath.owed -= back;
        if self.breath.owed <= 0. {
            self.bits_damage_type &= !DMG_DROWNRECOVER;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_breath_is_no_gasp() {
        let mut damage = PlayerDamage::default();
        for tick in 0..60 {
            let now = f64::from(tick) * 0.015;
            assert!(damage.breathe(&Inventory::default(), now, true).is_none());
        }
        assert!(damage.sounds.is_empty(), "{:?}", damage.sounds);
    }

    #[test]
    fn he_drowns_after_seven_seconds_and_gets_it_back_in_the_air() {
        let mut inv = Inventory::default();
        assert_eq!(inv.health, 100.);
        let mut damage = PlayerDamage::default();
        let mut hits = Vec::new();
        let mut now = 100.;
        while now < 110.5 {
            if let Some(info) = damage.breathe(&inv, now, false) {
                hits.push(now - 100.);
                damage.take(&mut inv, info);
            }
            now += 0.015;
        }
        assert_eq!(hits.len(), 4, "{hits:?}");
        assert!((hits[0] - 7.).abs() < 0.02 && (hits[1] - hits[0] - 1.).abs() < 0.02);
        assert_eq!(inv.health, 60.);
        assert_eq!(
            damage.sounds[..2],
            ["Player.DrownStart", "Player.DrownContinue"]
        );
        // Up: a gasp, ten at once and ten every two seconds.
        damage.sounds.clear();
        let up = now;
        let mut health = Vec::new();
        while now < up + 9. {
            assert!(damage.breathe(&inv, now, true).is_none());
            damage.check_time_based(&mut inv, now);
            if health.last() != Some(&inv.health) {
                health.push(inv.health);
            }
            now += 0.015;
        }
        assert_eq!(damage.sounds, ["Player.DrownStart"]);
        assert_eq!(health, [70., 80., 90., 100.]);
        assert_eq!(damage.bits() & (DMG_DROWN | DMG_DROWNRECOVER), 0);
    }
}
