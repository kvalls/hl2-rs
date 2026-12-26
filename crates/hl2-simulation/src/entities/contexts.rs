//! Response contexts: what a map or an earlier answer says about a character ("terminal_pacer:1"),
//! which the talker rules ask for (SDK baseentity.cpp AddContext, AppendContextToCriteria and
//! ai_criteria's SplitContext).
use super::Scene;
use modkit_core::World;
use std::collections::BTreeMap;

/// The world's own contexts are those of its first entity.
const WORLDSPAWN: usize = 0;

#[derive(Clone, Debug, PartialEq)]
struct Context {
    name: String,
    value: String,
    until: Option<f64>,
}

/// Every entity's contexts, from its ResponseContext key on.
#[derive(Clone, Debug, Default)]
pub(super) struct Contexts(BTreeMap<usize, Vec<Context>>);

/// "name:value" or "name:value:seconds", several with commas between them.
fn split(text: &str) -> impl Iterator<Item = (&str, &str, f64)> {
    text.split(',').filter_map(|one| {
        let (name, rest) = one.split_once(':')?;
        let (value, seconds) = rest.split_once(':').unwrap_or((rest, ""));
        Some((name.trim(), value, seconds.trim().parse().unwrap_or(0.)))
    })
}

/// The names of the contexts `text` sets.
pub(crate) fn names(text: &str) -> impl Iterator<Item = &str> {
    split(text).map(|(name, ..)| name)
}

impl Scene {
    /// AddContext, RemoveContext and ClearContext.
    pub(super) fn context_input(&mut self, world: &World, id: usize, input: &str, text: &str) {
        match input {
            "addcontext" => self.add_context(world, id, text),
            "removecontext" => {
                let list = self.contexts_of(world, id);
                list.retain(|c| !c.name.eq_ignore_ascii_case(text));
            }
            _ => self.contexts_of(world, id).clear(),
        }
    }

    pub(crate) fn add_context(&mut self, world: &World, id: usize, text: &str) {
        let now = self.time;
        set(self.contexts_of(world, id), text, now);
    }

    /// An answer's context for the whole world ("applycontexttoworld").
    pub(crate) fn add_world_context(&mut self, world: &World, text: &str) {
        self.add_context(world, WORLDSPAWN, text);
    }

    fn contexts_of(&mut self, world: &World, id: usize) -> &mut Vec<Context> {
        self.contexts.0.entry(id).or_insert_with(|| {
            let mut list = Vec::new();
            if let Some(text) = world
                .entities
                .get(id)
                .and_then(|e| e.get("responsecontext"))
            {
                set(&mut list, text, 0.);
            }
            list
        })
    }

    /// What the rules may ask about `id` besides what he himself knows: the global states, his
    /// contexts, and the world's with "world" before their names.
    pub(crate) fn response_facts(&mut self, world: &World, id: usize) -> Vec<(String, String)> {
        let mut facts: Vec<(String, String)> = (self.globals.states())
            .map(|(name, state)| (name.to_owned(), (state as i32).to_string()))
            .collect();
        let now = self.time;
        for (of, prefix) in [(id, ""), (WORLDSPAWN, "world")] {
            let list = self.contexts_of(world, of);
            list.retain(|c| c.until.is_none_or(|until| until > now));
            facts.extend(
                list.iter()
                    .map(|c| (format!("{prefix}{}", c.name), c.value.clone())),
            );
        }
        facts
    }
}

fn set(list: &mut Vec<Context>, text: &str, now: f64) {
    for (name, value, seconds) in split(text) {
        let context = Context {
            name: name.to_owned(),
            value: value.to_owned(),
            until: (seconds != 0.).then_some(now + seconds),
        };
        match list.iter_mut().find(|c| c.name.eq_ignore_ascii_case(name)) {
            Some(old) => *old = context,
            None => list.push(context),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    fn entity(class: &str, keys: &[(&str, &str)]) -> Entity {
        let mut properties = vec![("classname".to_owned(), class.to_owned())];
        properties.extend(keys.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
        Entity { properties }
    }

    #[test]
    fn contexts_come_from_the_key_the_inputs_and_the_world_and_run_out() {
        let send = |target: &str, input: &str, text: &str| {
            entity(
                "logic_auto",
                &[("OnMapSpawn", &format!("{target},{input},{text},0,-1"))],
            )
        };
        let world = World {
            entities: vec![
                entity("worldspawn", &[("targetname", "world")]),
                entity(
                    "npc_citizen",
                    &[
                        ("targetname", "man"),
                        ("ResponseContext", "customs_queue:1"),
                    ],
                ),
                send("man", "AddContext", "terminal_pacer:1:2"),
                send("man", "AddContext", "customs_queue:0"),
                send("world", "AddContext", "breencast:1"),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let fact = |facts: &[(String, String)], name: &str| {
            let found = facts.iter().find(|(n, _)| n == name);
            found.map(|(_, value)| value.clone())
        };
        let before = scene.response_facts(&world, 1);
        assert_eq!(fact(&before, "customs_queue").as_deref(), Some("1"));
        for _ in 0..20 {
            scene.tick(&world, glam::Vec3::splat(9000.), 0.015);
        }
        let facts = scene.response_facts(&world, 1);
        assert_eq!(fact(&facts, "customs_queue").as_deref(), Some("0"));
        assert_eq!(fact(&facts, "terminal_pacer").as_deref(), Some("1"));
        assert_eq!(fact(&facts, "worldbreencast").as_deref(), Some("1"));
        scene.time += 3.;
        let later = scene.response_facts(&world, 1);
        assert_eq!(fact(&later, "terminal_pacer"), None, "for two seconds");
        scene.context_input(&world, 1, "removecontext", "Customs_Queue");
        let facts = scene.response_facts(&world, 1);
        assert_eq!(fact(&facts, "customs_queue"), None);
        scene.context_input(&world, 0, "clearcontext", "");
        assert!(scene.response_facts(&world, 1).is_empty());
    }
}
