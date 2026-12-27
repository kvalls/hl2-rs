//! A maker's settings from its keys, and the makers of a map that changes while it runs.

use super::{flags, number, Maker, NpcMakers, SF_NPCMAKER_INF_CHILD};
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

impl Maker {
    pub(super) fn read(id: usize, e: &Entity, templates: &BTreeMap<String, usize>) -> Self {
        let disabled = number(e, "StartDisabled", 0.) != 0.;
        let template = e
            .get("TemplateName")
            .and_then(|n| templates.get(&n.to_lowercase()).copied());
        Maker {
            id,
            template,
            template_used: false,
            plain: None,
            disabled,
            // CBaseNPCMaker::Spawn: MakerThink 0.1 s after spawn when enabled.
            next_think: (!disabled).then_some(0.1),
            max_npcs: number(e, "MaxNPCCount", 0.) as i32,
            max_live: number(e, "MaxLiveChildren", 0.) as i32,
            frequency: number(e, "SpawnFrequency", 0.),
            // Infinite makers force corpse fading (SF_NPCMAKER_FADE).
            flags: flags(e)
                | if flags(e) & SF_NPCMAKER_INF_CHILD != 0 {
                    16
                } else {
                    0
                },
            radius: number(e, "Radius", number(e, "radius", 0.)),
            destination_group: e.get("DestinationGroup").unwrap_or("").to_owned(),
            criterion_visibility: number(e, "CriterionVisibility", 2.) as i32,
            criterion_distance: number(e, "CriterionDistance", 2.) as i32,
            min_spawn_distance: number(e, "MinSpawnDistance", 0.),
            live: Vec::new(),
        }
    }
}

impl NpcMakers {
    /// Entity `id`, which said `before`, is a maker or stopped being one at `now`. One that
    /// stays keeps what it did in play; one that comes starts as at the map's start.
    pub(crate) fn follow(&mut self, world: &World, id: usize, before: &Entity, now: f64) {
        let e = &world.entities[id];
        let had = self.makers.remove(&id);
        if e.class() != "npc_template_maker" {
            return;
        }
        let mut maker = Maker::read(id, e, &self.templates);
        match had {
            Some(had) => {
                maker.template_used = had.template_used;
                maker.disabled = had.disabled;
                maker.next_think = had.next_think;
                maker.live = had.live;
                if before.get("MaxNPCCount") == e.get("MaxNPCCount") {
                    maker.max_npcs = had.max_npcs;
                }
            }
            None => {
                maker.next_think = maker.next_think.map(|wait| now + wait);
                maker.template_used = maker.template.is_some_and(|t| !self.held.contains(&t));
            }
        }
        self.makers.insert(id, maker);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn a_maker_of_a_running_map_goes_comes_back_and_takes_new_keys() {
        let maker = entity(&[("classname", "npc_template_maker"), ("MaxNPCCount", "1")]);
        let none = entity(&[("classname", "info_null")]);
        let mut world = World {
            entities: vec![none.clone()],
            ..Default::default()
        };
        let mut makers = NpcMakers::default();
        world.entities[0] = maker.clone();
        makers.follow(&world, 0, &none, 10.);
        assert_eq!(makers.makers[&0].next_think, Some(10. + 0.1));
        makers.makers.get_mut(&0).unwrap().max_npcs = 0;
        world.entities[0]
            .properties
            .push(("spawnflags".into(), "16".into()));
        makers.follow(&world, 0, &maker, 20.);
        assert_eq!(
            (makers.makers[&0].max_npcs, makers.makers[&0].flags),
            (0, 16)
        );
        world.entities[0] = none;
        makers.follow(&world, 0, &maker, 30.);
        assert!(makers.makers.is_empty());
    }
}
