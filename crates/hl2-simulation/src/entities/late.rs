//! Entities that come and go after the map loaded because the map's own content changed (an
//! editor's new version of it), as opposed to ones the game creates.
use super::Scene;
use modkit_core::World;

impl Scene {
    /// Removes entity `id` and its children now, as their `Kill` input would on the next tick.
    pub fn remove_now(&mut self, id: usize) {
        if self.states.get(id).is_some_and(|s| !s.killed) {
            self.remove_entity(id);
        }
    }

    /// After `removed` entities went and `added` ones were spawned (`spawn_entity`), gives the
    /// new ones what the map's start gives its own: parents, dynamic lights and ladders.
    pub fn follow_map_entities(&mut self, world: &World, removed: &[usize], added: &[usize]) {
        for &id in added {
            self.setup_parent_for(world, id);
            self.dynamic_lights.spawn_one(world, id, self.time);
        }
        let ladder = |id: &usize| {
            matches!(
                world.entities[*id].class(),
                "func_useableladder" | "func_ladderendpoint" | "info_ladder_dismount"
            )
        };
        if removed.iter().chain(added).any(ladder) {
            let states = &self.states;
            let live = |id: usize| !states[id].killed;
            self.trains.player_ladders.respawn(&world.entities, live);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Scene, World};
    use modkit_core::Entity;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        let own = pairs.iter().map(|&(k, v)| (k.into(), v.into()));
        Entity {
            properties: own.collect(),
        }
    }

    /// A door replaced by one of the same name: its glass goes with it, the new glass rides
    /// the new door, and lights and ladders follow the entities that are there now.
    #[test]
    fn replaced_entities_get_what_the_maps_start_gives() {
        let sash = entity(&[("classname", "func_door_rotating"), ("targetname", "sash")]);
        let glass = entity(&[("classname", "func_breakable"), ("parentname", "sash")]);
        let ladder = |x: &str| {
            entity(&[
                ("classname", "func_useableladder"),
                ("point0", &format!("{x} 0 128")),
                ("point1", &format!("{x} 0 0")),
            ])
        };
        let mut world = World {
            entities: vec![sash.clone(), glass.clone(), ladder("0"), ladder("64")],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.trains.player_ladders.input(3, "disable"));
        for id in [0, 2] {
            scene.remove_now(id);
        }
        assert!(scene.states[1].killed, "the child goes with its parent");
        let light = entity(&[("classname", "light_dynamic"), ("brightness", "1")]);
        let added = [glass, sash, light, ladder("128")];
        let added = added.map(|e| scene.spawn_entity(&mut world, e));
        scene.follow_map_entities(&world, &[0, 1, 2], &added);
        let parent = scene.states[added[0]].parent.as_ref().unwrap();
        assert_eq!(parent.entity, added[1], "not the door that went");
        assert!(scene.dynamic_lights.input(added[2], "turnoff"));
        let ladders = &mut scene.trains.player_ladders;
        assert_eq!(ladders.lines(), [(3, false), (added[3], true)]);
    }
}
