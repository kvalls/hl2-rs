//! SetRelationship: d1_canals_01a's APC hates the player once the gun room is gone.

use super::{AiRuntime, Disposition, PLAYER};
use crate::entities::glob;
use modkit_core::World;

impl AiRuntime {
    /// CBaseCombatCharacter::AddRelationship: "who D_HT 99 who D_LI 0 ...", each a targetname, the
    /// player or a class. The priorities are not modeled: the last word stands.
    pub(super) fn set_relationship(&mut self, world: &World, subject: usize, parameter: &str) {
        let mut words = parameter.split_whitespace();
        while let (Some(who), Some(how)) = (words.next(), words.next()) {
            let disposition = match how.to_ascii_uppercase().as_str() {
                "D_HT" => Disposition::HT,
                "D_FR" => Disposition::FR,
                "D_LI" => Disposition::LI,
                "D_NU" => Disposition::NU,
                _ => return,
            };
            words.next();
            for target in whom(world, who) {
                (self.relationship_overrides).insert((subject, target), disposition);
            }
        }
    }
}

fn whom(world: &World, who: &str) -> Vec<usize> {
    let all = |matches: &dyn Fn(&modkit_core::Entity) -> bool| -> Vec<usize> {
        let entities = world.entities.iter().enumerate();
        let matching = entities.filter(|(_, entity)| matches(entity));
        matching.map(|(id, _)| id).collect()
    };
    let named = all(&|entity| entity.get("targetname").is_some_and(|name| glob(who, name)));
    if !named.is_empty() {
        return named;
    }
    if who.eq_ignore_ascii_case("player") || who.eq_ignore_ascii_case("!player") {
        return vec![PLAYER];
    }
    all(&|entity| entity.class().eq_ignore_ascii_case(who))
}
