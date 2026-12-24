//! What an item or a weapon does once the player has it (CItem::ItemTouch,
//! CBaseCombatWeapon::DefaultTouch and OnPickedUp).

use crate::entities::Scene;
use crate::sounds::SoundRequest;
use modkit_core::Entity;

/// It is gone, tells so, and its class's sound plays.
pub(super) fn taken(scene: &mut Scene, id: usize, item: &Entity) {
    let class = item.class();
    let output = if class.starts_with("item_") {
        "OnPlayerTouch"
    } else {
        "OnPlayerPickup"
    };
    scene.fire(id, output, usize::MAX);
    scene.states[id].killed = true;
    scene.states[id].visible = false;
    // CHealthKit/CHealthVial::MyTouch and CHL2_Player::ApplyBattery each emit their own
    // installed sound.
    scene.sounds.push(match class {
        "item_healthkit" => "HealthKit.Touch".into(),
        "item_healthvial" => "HealthVial.Touch".into(),
        "item_battery" => "ItemBattery.Touch".into(),
        "item_suit" => suit_logon(item),
        _ => "BaseCombatCharacter.AmmoPickup".into(),
    });
}

/// CItemSuit::MyTouch plays the suit logon sentence (UTIL_EmitSoundSuit, suitvolume 0.25):
/// !HEV_A0 with SF_SUIT_SHORTLOGON (1), else !HEV_AAx (owned sentences.txt comments HEV_A0 out, so
/// the short logon is silent).
fn suit_logon(suit: &Entity) -> SoundRequest {
    let flags = suit.get("spawnflags").and_then(|v| v.parse::<u32>().ok());
    let short = flags.unwrap_or(0) & 0x10000 != 0;
    let sentence = if short { "!HEV_A0" } else { "!HEV_AAx" };
    SoundRequest {
        volume: Some(0.25),
        ..sentence.into()
    }
}
