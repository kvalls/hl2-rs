//! Entity and damage filters (`filter_activator_name`, `filter_activator_class`,
//! `filter_damage_type`, `filter_multi`).

use super::{glob, Scene};
use crate::projectiles::Attacker;
use modkit_core::{Entity, World};

const MAX_FILTER_DEPTH: usize = 8;

#[derive(Clone, Copy)]
enum FilterActivator {
    Player,
    Entity(usize),
    /// A combine ball, which no list of the map's entities holds.
    Ball(usize),
    None,
}

impl FilterActivator {
    fn from_other(other: usize) -> Self {
        if other == usize::MAX {
            Self::Player
        } else if crate::physics::is_projectile_entity(other) {
            Self::Ball(other)
        } else {
            Self::Entity(other)
        }
    }

    fn from_attacker(attacker: Attacker) -> Self {
        match attacker {
            Attacker::Player => Self::Player,
            Attacker::Entity(id) => Self::Entity(id),
            Attacker::None => Self::None,
        }
    }
}

impl Scene {
    /// Current `damagefilter` targetname on `id`, honoring `SetDamageFilter` overrides.
    pub fn effective_damage_filter<'a>(&'a self, world: &'a World, id: usize) -> Option<&'a str> {
        if let Some(override_val) = self
            .keyvalue_overrides
            .get(&(id, "damagefilter".to_string()))
        {
            let trimmed = override_val.trim();
            return (!trimmed.is_empty()).then_some(trimmed);
        }
        world
            .entities
            .get(id)?
            .get("damagefilter")
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// CBaseFilter::PassesFilter for triggers and microphones (`other` `usize::MAX` is the player).
    pub(crate) fn passes_filter(&self, world: &World, filter: &str, other: usize) -> bool {
        self.eval_filter(world, filter, FilterActivator::from_other(other), None, 0)
    }

    /// CBaseEntity::PassesDamageFilter for incoming damage from `attacker` of `damage_kind`.
    pub fn passes_damage_filter(
        &self,
        world: &World,
        target: usize,
        attacker: Attacker,
        damage_kind: u32,
    ) -> bool {
        let Some(filter) = self.effective_damage_filter(world, target) else {
            return true;
        };
        self.eval_filter(
            world,
            filter,
            FilterActivator::from_attacker(attacker),
            Some(damage_kind),
            0,
        )
    }

    /// The player's own damage filter, which maps give him with `SetDamageFilter` (the van ride of
    /// ep1_citadel_00). Who hurts him is not known here.
    pub fn player_takes(&self, world: &World, damage_kind: u32) -> bool {
        self.passes_damage_filter(world, usize::MAX, Attacker::None, damage_kind)
    }

    fn resolve_filter<'a>(&'a self, world: &'a World, filter: &str) -> Option<&'a Entity> {
        world.entities.iter().enumerate().find_map(|(i, x)| {
            (!self.states[i].killed
                && x.class().starts_with("filter_")
                && x.get("targetname")
                    .is_some_and(|n| n.eq_ignore_ascii_case(filter)))
            .then_some(x)
        })
    }

    fn eval_filter(
        &self,
        world: &World,
        filter: &str,
        activator: FilterActivator,
        damage_kind: Option<u32>,
        depth: usize,
    ) -> bool {
        if depth >= MAX_FILTER_DEPTH {
            return true;
        }
        let Some(f) = self.resolve_filter(world, filter) else {
            return true;
        };
        // FIELD_BOOLEAN: atoi, so Hammer's "Allow entities that match criteria" parses as 0.
        let negated = f
            .get("Negated")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .unwrap_or(0)
            != 0;
        let matched = match f.class() {
            "filter_activator_name" => self.eval_activator_name(world, f, activator),
            "filter_activator_class" => self.eval_activator_class(world, f, activator),
            "filter_combineball_type" => {
                let kind = super::number(f, "balltype", 0.) as i32;
                matches!(activator, FilterActivator::Ball(id) if self.ball_is_type(id, kind))
            }
            "filter_damage_type" => eval_damage_type(f, damage_kind),
            "filter_multi" => self.eval_multi(world, f, activator, damage_kind, depth),
            _ => return true,
        };
        matched != negated
    }

    fn eval_activator_name(&self, world: &World, f: &Entity, activator: FilterActivator) -> bool {
        let Some(expected) = f.get("filtername").map(str::trim).filter(|s| !s.is_empty()) else {
            return false;
        };
        if expected.eq_ignore_ascii_case("!player") {
            return matches!(activator, FilterActivator::Player);
        }
        match activator {
            FilterActivator::Entity(id) => self
                .ent(world, id)
                .get("targetname")
                .is_some_and(|n| !n.is_empty() && glob(expected, n)),
            FilterActivator::Player | FilterActivator::Ball(_) | FilterActivator::None => false,
        }
    }

    fn eval_activator_class(&self, world: &World, f: &Entity, activator: FilterActivator) -> bool {
        let Some(expected) = f
            .get("filterclass")
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return false;
        };
        let class = match activator {
            FilterActivator::Player => "player",
            FilterActivator::Entity(id) => self.ent(world, id).class(),
            FilterActivator::Ball(_) => crate::combine_balls::CLASS,
            FilterActivator::None => return false,
        };
        // The sensor under a chopper is no entity of its own here: the chopper sets off the
        // triggers that tell it where to drop its bombs.
        glob(expected, class) || expected == "npc_helicoptersensor" && class == "npc_helicopter"
    }

    fn eval_multi(
        &self,
        world: &World,
        f: &Entity,
        activator: FilterActivator,
        damage_kind: Option<u32>,
        depth: usize,
    ) -> bool {
        let filter_or = f
            .get("FilterType")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .unwrap_or(0)
            == 1;
        let sub_keys = ["Filter01", "Filter02", "Filter03", "Filter04", "Filter05"];
        for key in sub_keys {
            let Some(sub) = f.get(key).map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            if self.resolve_filter(world, sub).is_none() {
                continue;
            }
            let passes = self.eval_filter(world, sub, activator, damage_kind, depth + 1);
            if filter_or && passes {
                return true;
            }
            if !filter_or && !passes {
                return false;
            }
        }
        !filter_or
    }
}

fn eval_damage_type(f: &Entity, damage_kind: Option<u32>) -> bool {
    let Some(kind) = damage_kind else {
        return true;
    };
    let expected = f
        .get("damagetype")
        .and_then(|v| v.trim().parse::<i32>().ok())
        .unwrap_or(0) as u32;
    kind == expected
}
