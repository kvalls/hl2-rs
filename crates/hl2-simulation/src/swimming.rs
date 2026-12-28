//! What is heard of the player in the water: going in and out (`CBasePlayer::UpdateUnderwaterState`,
//! the end of `CGameMovement::FullWalkMove`), his strokes, and the water around his ears.

use crate::sounds::{PatchOp, SoundRequest};
use modkit_core::movement::{water, Player};
use modkit_core::Liquid;

const WADE: &str = "Player.Wade";
const SWIM: &str = "Player.Swim";
const UNDER_WATER: &str = "Player.AmbientUnderWater";
/// All a player in the water can be heard with.
pub const SOUNDS: [&str; 5] = [
    WADE,
    SWIM,
    UNDER_WATER,
    "Player.DrownStart",
    "Player.DrownContinue",
];

#[derive(Debug, Default)]
pub struct Wet {
    /// FL_INWATER.
    wading: bool,
    /// m_bPlayerUnderwater.
    pub under: bool,
}

impl Wet {
    /// On the next map: he is as wet as he was (FL_INWATER is saved), but the sound of the water
    /// over his ears ended with the old map and starts anew.
    pub fn carried(self) -> Self {
        Self {
            under: false,
            ..self
        }
    }
    /// PreThink: where the last move left him.
    pub fn before_move(&mut self, player: &Player, sounds: &mut Vec<SoundRequest>) {
        let under = player.water == water::EYES;
        if std::mem::replace(&mut self.under, under) != under {
            let patch = if under {
                PatchOp::Play {
                    volume: 0.22,
                    pitch: 100.,
                }
            } else {
                PatchOp::Destroy
            };
            let player = crate::sounds::weapon_emitter("player");
            sounds.push(SoundRequest::patch(UNDER_WATER, player, patch));
        }
        let wading = player.water != 0;
        if under || std::mem::replace(&mut self.wading, wading) == wading {
            return;
        }
        if player.liquid != Some(Liquid::Slime) && !player.dead {
            sounds.push(WADE.into());
        }
    }

    /// `depth`: how deep he was before the move that is just done.
    pub fn after_move(&self, depth: u8, player: &Player, sounds: &mut Vec<SoundRequest>) {
        if player.stroke || (depth == 0) != (player.water == 0) {
            sounds.push(SWIM.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn every_way_in_and_out_is_heard_once() {
        let mut player = Player::new(Vec3::Z * 64.);
        let mut wet = Wet::default();
        let mut heard = |depth: u8, stroke: bool| {
            let mut sounds = Vec::new();
            let before = std::mem::replace(&mut player.water, depth);
            player.liquid = (depth > 0).then_some(Liquid::Water);
            player.stroke = stroke;
            wet.after_move(before, &player, &mut sounds);
            wet.before_move(&player, &mut sounds);
            let name = |sound: SoundRequest| (sound.name, sound.patch.is_some());
            sounds.into_iter().map(name).collect::<Vec<_>>()
        };
        let sound = |name: &str| (name.to_owned(), name == UNDER_WATER);
        assert_eq!(heard(0, false), []);
        assert_eq!(heard(1, false), [sound(SWIM), sound(WADE)]);
        assert_eq!(heard(2, false), []);
        assert_eq!(heard(3, true), [sound(SWIM), sound(UNDER_WATER)]);
        assert_eq!(heard(2, false), [sound(UNDER_WATER)]);
        assert_eq!(heard(0, false), [sound(SWIM), sound(WADE)]);
    }
}
