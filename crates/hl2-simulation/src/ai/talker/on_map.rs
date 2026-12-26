//! Which answers a map can hear: rules that ask for another map, class, name or context than it
//! has stay silent there, so their scenes and sounds need no loading.
use super::{CriteriaSet, ResponseKind, Rule, Talker};
use crate::entities::contexts;
use modkit_core::World;
use std::collections::BTreeSet;

/// Set by the maps' env_globals, and carried from map to map.
const GLOBAL_STATES: [&str; 1] = ["gordon_precriminal"];

/// What the rules can find on a map.
pub struct OnMap<'a> {
    world: &'a World,
    classes: BTreeSet<&'a str>,
    names: BTreeSet<&'a str>,
    /// Lowercase names of the contexts that its characters start with or are given.
    contexts: BTreeSet<String>,
    /// The concepts that InterjectResponse outputs ask its scenes for.
    pub interjections: BTreeSet<String>,
}

impl<'a> OnMap<'a> {
    pub fn new(world: &'a World) -> Self {
        let (mut contexts, mut interjections) = (BTreeSet::new(), BTreeSet::new());
        for (key, value) in world.entities.iter().flat_map(|e| &e.properties) {
            let mut fields = value.split([',', '\u{1b}']);
            let input = fields.nth(1).unwrap_or("");
            let given = if key.eq_ignore_ascii_case("ResponseContext") {
                Some(value.as_str())
            } else if input.eq_ignore_ascii_case("AddContext") {
                fields.next()
            } else {
                if input.eq_ignore_ascii_case("InterjectResponse") {
                    interjections.extend(fields.next().map(|c| c.trim().to_owned()));
                }
                None
            };
            let names = given.into_iter().flat_map(contexts::names);
            contexts.extend(names.map(str::to_ascii_lowercase));
        }
        Self {
            world,
            classes: world.entities.iter().map(|e| e.class()).collect(),
            names: (world.entities.iter())
                .filter_map(|e| e.get("targetname"))
                .collect(),
            contexts,
            interjections,
        }
    }

    /// The state of global `name` on this map, when nothing but its spawn decides it.
    fn fixed_global(&self, name: &str) -> Option<&str> {
        let of = |e: &&modkit_core::Entity| {
            e.class() == "env_global"
                && (e.get("globalstate")).is_some_and(|g| g.eq_ignore_ascii_case(name))
        };
        let mut found = self.world.entities.iter().filter(of);
        let only = found.next().filter(|_| found.next().is_none())?;
        let set = only.get("spawnflags").and_then(|f| f.parse::<u32>().ok());
        (set.is_some_and(|f| f & 1 != 0) && only.get("targetname").is_none())
            .then(|| only.get("initialstate").unwrap_or("0"))
    }
}

impl Talker {
    /// [`Self::responses_for_concepts`] of the rules that `map` has a character for. `known`
    /// are the criteria a speaker always brings along.
    pub fn responses_on_map(
        &self,
        concepts: &[&str],
        map: &OnMap,
        known: &CriteriaSet,
    ) -> Vec<(ResponseKind, String)> {
        let applied: BTreeSet<String> = (self.rules.iter())
            .filter_map(|rule| rule.context.as_deref())
            .flat_map(contexts::names)
            .map(str::to_ascii_lowercase)
            .collect();
        let possible = |rule: &Rule| {
            let mut criteria = rule.criteria.iter();
            criteria.all(|&c| self.possible(c, map, known, &applied))
        };
        self.responses_where(concepts, &possible)
    }

    fn possible(
        &self,
        index: usize,
        map: &OnMap,
        known: &CriteriaSet,
        applied: &BTreeSet<String>,
    ) -> bool {
        let c = &self.criteria[index];
        if !c.required {
            return true;
        }
        if !c.sub.is_empty() {
            return (c.sub.iter())
                .any(|&s| !self.criteria[s].required || self.possible(s, map, known, applied));
        }
        let any = |values: &BTreeSet<&str>| values.iter().any(|v| self.compare(v, &c.matcher));
        let given = |key: &str| map.contexts.contains(key) || applied.contains(key);
        match c.key.as_str() {
            "classname" => any(&map.classes),
            "name" => any(&map.names),
            "map" => self.compare(&map.world.name, &c.matcher),
            key if GLOBAL_STATES.contains(&key) => {
                (map.fixed_global(key)).is_none_or(|state| self.compare(state, &c.matcher))
            }
            key => {
                known.get(key).is_some()
                    || given(key)
                    || key.strip_prefix("world").is_some_and(given)
                    || self.compare("", &c.matcher)
            }
        }
    }
}
