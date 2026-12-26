//! The filters of triggers, microphones and damage (SDK filters.cpp): by name, by class, by the
//! kind of damage, and several of them together.

use super::{glob, Scene};
use crate::projectiles::{Attacker, FROM_MISSILE};
use modkit_core::{Entity, World};

/// A filter_multi that names itself in a circle ends here.
const DEEPEST: usize = 8;
const FILTERS: [&str; 5] = ["Filter01", "Filter02", "Filter03", "Filter04", "Filter05"];

/// Whom a filter judges (an entity may be a combine ball, which no list of the map's entities
/// holds), and the kind of damage they do when it is a damage filter.
#[derive(Clone, Copy)]
struct Judged {
    who: Attacker,
    damage: Option<u32>,
}

fn ball(who: Attacker) -> Option<usize> {
    match who {
        Attacker::Entity(id) if crate::physics::is_projectile_entity(id) => Some(id),
        _ => None,
    }
}

/// A key's text without its blanks, None when nothing is left of it.
fn text<'a>(entity: &'a Entity, key: &str) -> Option<&'a str> {
    entity
        .get(key)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// atoi, as FIELD_BOOLEAN and FIELD_INTEGER read a key: Hammer's "Allow entities that match
/// criteria" is 0.
fn whole(entity: &Entity, key: &str) -> i32 {
    let value = text(entity, key).and_then(|value| value.parse().ok());
    value.unwrap_or(0)
}

impl Scene {
    /// The damage filter of an entity: its key, or what SetDamageFilter made of it.
    fn damage_filter<'a>(&'a self, world: &'a World, id: usize) -> Option<&'a str> {
        let set = self.keyvalue_overrides.get(&(id, "damagefilter".into()));
        match set {
            Some(name) => Some(name.trim()).filter(|name| !name.is_empty()),
            None => text(world.entities.get(id)?, "damagefilter"),
        }
    }

    /// CBaseFilter::PassesFilter for triggers and microphones (`other` usize::MAX is the player);
    /// a filter that is not there lets everybody pass.
    pub(crate) fn passes_filter(&self, world: &World, filter: &str, other: usize) -> bool {
        let who = match other {
            usize::MAX => Attacker::Player,
            id => Attacker::Entity(id),
        };
        self.judge(world, filter, Judged { who, damage: None }, 0)
    }

    /// CBaseEntity::PassesDamageFilter.
    pub fn passes_damage_filter(&self, world: &World, id: usize, by: Attacker, kind: u32) -> bool {
        let judged = Judged {
            who: by,
            damage: Some(kind & !FROM_MISSILE),
        };
        (self.damage_filter(world, id)).is_none_or(|filter| self.judge(world, filter, judged, 0))
    }

    /// The player's own damage filter, which maps give him with `SetDamageFilter` (the van ride of
    /// ep1_citadel_00). Who hurts him is not known here.
    pub fn player_takes(&self, world: &World, kind: u32) -> bool {
        self.passes_damage_filter(world, usize::MAX, Attacker::None, kind)
    }

    fn filter_named<'a>(&self, world: &'a World, name: &str) -> Option<&'a Entity> {
        let mut entities = world.entities.iter().enumerate();
        let found = entities.find(|(id, e)| {
            e.is_named(name) && e.class().starts_with("filter_") && !self.states[*id].killed
        });
        found.map(|(_, filter)| filter)
    }

    fn judge(&self, world: &World, filter: &str, judged: Judged, depth: usize) -> bool {
        let filter = self.filter_named(world, filter);
        let Some(filter) = filter.filter(|_| depth < DEEPEST) else {
            return true;
        };
        let passes = match filter.class() {
            "filter_activator_name" => self.name_matches(world, filter, judged.who),
            "filter_activator_class" => self.class_matches(world, filter, judged.who),
            "filter_combineball_type" => {
                let kind = whole(filter, "balltype");
                ball(judged.who).is_some_and(|id| self.ball_is_type(id, kind))
            }
            "filter_damage_type" => {
                let kind = whole(filter, "damagetype") as u32;
                judged.damage.is_none_or(|damage| damage == kind)
            }
            "filter_multi" => {
                let any = whole(filter, "FilterType") == 1;
                let names = FILTERS.iter().filter_map(|key| text(filter, key));
                let mut known = names.filter(|name| self.filter_named(world, name).is_some());
                let mut passes = |name| self.judge(world, name, judged, depth + 1);
                if any {
                    known.any(&mut passes)
                } else {
                    known.all(&mut passes)
                }
            }
            _ => return true,
        };
        passes != (whole(filter, "Negated") != 0)
    }

    fn name_matches(&self, world: &World, filter: &Entity, who: Attacker) -> bool {
        let Some(name) = text(filter, "filtername") else {
            return false;
        };
        if name.eq_ignore_ascii_case("!player") {
            return who == Attacker::Player;
        }
        let Attacker::Entity(id) = who else {
            return false;
        };
        if ball(who).is_some() {
            return false;
        }
        let theirs = self.ent(world, id).get("targetname");
        theirs.is_some_and(|theirs| !theirs.is_empty() && glob(name, theirs))
    }

    fn class_matches(&self, world: &World, filter: &Entity, who: Attacker) -> bool {
        let class = match who {
            Attacker::Player => "player",
            Attacker::Entity(_) if ball(who).is_some() => crate::combine_balls::CLASS,
            Attacker::Entity(id) => self.ent(world, id).class(),
            Attacker::None => return false,
        };
        // The sensor under a chopper is no entity of its own here: the chopper sets off the
        // triggers that tell it where to drop its bombs.
        let wanted = text(filter, "filterclass");
        wanted.is_some_and(|wanted| {
            glob(wanted, class) || wanted == "npc_helicoptersensor" && class == "npc_helicopter"
        })
    }
}
