//! The player's portable equipment for an agent-supervised restart.
use hl2_simulation::gameplay::Inventory;
use std::collections::BTreeMap;
use std::fmt::Write as _;

const MAX_TOKEN_BYTES: usize = 16 * 1024;

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equipment {
    pub map: String,
    pub health: f32,
    pub armor: f32,
    pub suit: bool,
    pub active: String,
    pub owned: BTreeMap<String, i32>,
    pub pistol_ammo: i32,
    pub reserve_ammo: BTreeMap<String, i32>,
}

impl Equipment {
    pub fn capture(map: &str, inventory: &Inventory) -> Self {
        Self {
            map: map.to_owned(),
            health: inventory.health,
            armor: inventory.armor,
            suit: inventory.suit,
            active: inventory.active.clone(),
            owned: inventory.owned.clone(),
            pistol_ammo: inventory.pistol_ammo,
            reserve_ammo: inventory.reserve_ammo.clone(),
        }
    }

    /// One console-safe token that survives the launch argument and command parsers.
    pub fn encode(&self) -> Option<String> {
        let bytes = serde_json::to_vec(self).ok()?;
        let len = bytes.len() * 2;
        if len > MAX_TOKEN_BYTES || !self.valid() {
            return None;
        }
        let mut token = String::with_capacity(len);
        for byte in bytes {
            write!(token, "{byte:02x}").ok()?;
        }
        Some(token)
    }

    pub fn decode(token: &str) -> Option<Self> {
        if token.len() > MAX_TOKEN_BYTES || !token.len().is_multiple_of(2) || !token.is_ascii() {
            return None;
        }
        let bytes: Option<Vec<_>> = (0..token.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&token[index..index + 2], 16).ok())
            .collect();
        let equipment = serde_json::from_slice::<Self>(&bytes?).ok()?;
        equipment.valid().then_some(equipment)
    }

    fn valid(&self) -> bool {
        !self.map.is_empty()
            && self.health.is_finite()
            && self.health > 0.
            && self.armor.is_finite()
            && self.armor >= 0.
            && (self.active.is_empty() || self.owned.contains_key(&self.active))
            && self.owned.values().all(|clip| *clip >= -1)
            && self.pistol_ammo >= 0
            && self.reserve_ammo.values().all(|reserve| *reserve >= 0)
    }
}

#[cfg(test)]
mod tests {
    use super::Equipment;
    use hl2_simulation::gameplay::Inventory;

    #[test]
    fn equipment_round_trips_suit_health_clip_and_reserve_as_one_console_token() {
        let mut inventory = Inventory::default();
        inventory.health = 57.;
        inventory.armor = 19.;
        inventory.suit = true;
        inventory.active = "weapon_smg1".into();
        inventory.owned = [("weapon_smg1".into(), 21), ("weapon_frag".into(), -1)].into();
        inventory.reserve_ammo = [("SMG1".into(), 79), ("Grenade".into(), 2)].into();
        inventory.pistol_ammo = 12;
        let equipment = Equipment::capture("d1_canals_01", &inventory);
        let encoded = equipment.encode().unwrap();
        assert!(encoded.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(Equipment::decode(&encoded), Some(equipment));
        assert!(Equipment::decode("invalid").is_none());
    }
}
