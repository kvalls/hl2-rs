//! ai_ally_manager (SDK hl2/ai_allymanager.cpp): counts the citizens that can fight with the
//! player, tells when the last one is gone and has the missing ones spawned.
use super::AiRuntime;
use crate::ai::relationships::Class;
use crate::ai::state::NpcState;
use crate::entities::{number, Scene};
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// SF_CITIZEN_NOT_COMMANDABLE and SF_CITIZEN_MEDIC.
const NOT_COMMANDABLE: u32 = 1 << 20;
const MEDIC: u32 = 1 << 17;
/// The most of either kind that one Replenish spawns (MAX_ALLIES).
const MOST: i32 = 10;
/// WatchCounts' interval.
const WATCH_EVERY: f64 = 1.;
/// An ally out of the player's sight counts only this near: 150*12 is compared with the squared
/// distance, so it is about 42 units and not 150 feet.
const NEAR_SQUARED: f32 = 150. * 12.;
const NEAR_HEIGHT: f32 = 192.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Count {
    allies: i32,
    medics: i32,
}
/// The map's managers: how many each one wants (`maxallies`, `maxmedics`), and the last count.
#[derive(Clone, Debug, Default)]
pub(super) struct AllyManagers {
    read: bool,
    wanted: BTreeMap<usize, Count>,
    last: Count,
    next_look: f64,
}
impl AllyManagers {
    fn read(&mut self, world: &World, now: f64) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        self.next_look = now + WATCH_EVERY;
        let managers = world.entities.iter().enumerate();
        self.wanted = (managers.filter(|(_, e)| e.class() == "ai_ally_manager"))
            .map(|(id, e)| {
                let allies = number(e, "maxallies", 0.) as i32;
                let medics = number(e, "maxmedics", 0.) as i32;
                (id, Count { allies, medics })
            })
            .collect();
    }
}

impl AiRuntime {
    /// Replenish, SetMaxAllies and SetMaxMedics.
    pub(super) fn ally_manager_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        manager: usize,
        (input, parameter): (&str, &str),
        player: Vec3,
    ) {
        self.map_goals.ally_managers.read(world, scene.time);
        let Some(wanted) = self.map_goals.ally_managers.wanted.get_mut(&manager) else {
            return;
        };
        let value = parameter.trim().parse().unwrap_or(0);
        match input {
            "setmaxallies" => wanted.allies = value,
            "setmaxmedics" => wanted.medics = value,
            _ => {
                let wanted = *wanted;
                let here = self.count_allies(world, scene, player);
                replenish(scene, manager, wanted, here);
            }
        }
    }

    /// CAI_AllyManager::WatchCounts.
    pub(super) fn think_ally_managers(&mut self, world: &World, scene: &mut Scene, player: Vec3) {
        self.map_goals.ally_managers.read(world, scene.time);
        let managers = &mut self.map_goals.ally_managers;
        if managers.wanted.is_empty() || scene.time < managers.next_look {
            return;
        }
        managers.next_look = scene.time + WATCH_EVERY;
        let here = self.count_allies(world, scene, player);
        let before = std::mem::replace(&mut self.map_goals.ally_managers.last, here);
        for &manager in self.map_goals.ally_managers.wanted.keys() {
            if scene.states[manager].killed {
                continue;
            }
            if here.allies == 0 && before.allies > 0 {
                scene.fire(manager, "OnZeroAllies", manager);
            }
            if here.medics == 0 && before.medics > 0 {
                scene.fire(manager, "OnZeroMedicAllies", manager);
            }
        }
    }

    /// CountAllies: living, commandable friends of the player who are not vital to the story, in
    /// his squad or where he can see them.
    fn count_allies(&self, world: &World, scene: &Scene, player: Vec3) -> Count {
        let precriminal = scene.globals.is_on("gordon_precriminal");
        let mut count = Count::default();
        for (&id, actor) in &self.actors {
            let (e, state) = (&world.entities[id], &scene.states[id]);
            let flags = number(e, "spawnflags", 0.) as u32;
            let vital = self.npc_class(world, id, precriminal) == Class::PlayerAllyVital;
            if state.killed
                || !state.visible
                || vital
                || flags & NOT_COMMANDABLE != 0
                || !self.follows_player(world, scene, id)
            {
                continue;
            }
            let led = actor.squad.as_deref() == Some("player_squad");
            let away = state.origin - player;
            let near = away.length_squared() <= NEAR_SQUARED && away.z.abs() <= NEAR_HEIGHT;
            if !led && !scene.look_targets.in_pvs(id) && !near {
                continue;
            }
            if e.class() == "npc_citizen" {
                // CanJoinPlayerSquad.
                if actor.npc.state == NpcState::Script {
                    continue;
                }
                count.medics += i32::from(flags & MEDIC != 0);
            }
            count.allies += 1;
        }
        count
    }
}

/// CAI_AllyManager::InputReplenish: the medics first; they count among the missing allies.
fn replenish(scene: &mut Scene, manager: usize, wanted: Count, here: Count) {
    let mut allies = wanted.allies - here.allies;
    let medics = (wanted.medics - here.medics).min(allies);
    if wanted.medics > 0 {
        if medics > MOST {
            return;
        }
        for _ in 0..medics {
            scene.fire(manager, "SpawnMedicAlly", manager);
            allies -= 1;
        }
    }
    for ally in 0..allies.min(MOST) {
        scene.fire(manager, &format!("SpawnAlly{ally}"), manager);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }
    const MANAGER: usize = 4;
    const FIRST_COUNTER: usize = 5;
    /// A fighter, a medic, one who takes no orders and Alyx; counters for the outputs.
    fn world() -> World {
        let npc = |class: &str, flags: &str| {
            entity(&[
                ("classname", class),
                ("origin", "1000 0 0"),
                ("spawnflags", flags),
            ])
        };
        let mut manager = vec![
            ("classname".to_owned(), "ai_ally_manager".to_owned()),
            ("maxallies".to_owned(), "4".to_owned()),
            ("maxmedics".to_owned(), "2".to_owned()),
        ];
        let outputs = ["SpawnMedicAlly", "SpawnAlly0", "SpawnAlly1", "OnZeroAllies"];
        for output in outputs {
            manager.push((output.to_owned(), format!("{output},Add,1,0,-1")));
        }
        let mut entities = vec![
            npc("npc_citizen", "0"),
            npc("npc_citizen", "131072"),
            npc("npc_citizen", "1048576"),
            npc("npc_alyx", "0"),
            Entity {
                properties: manager,
            },
        ];
        entities.extend(
            outputs.map(|name| entity(&[("classname", "math_counter"), ("targetname", name)])),
        );
        World {
            entities,
            ..Default::default()
        }
    }
    fn counted(scene: &mut Scene, world: &World) -> [f32; 4] {
        for _ in 0..3 {
            scene.tick(world, Vec3::ZERO, 0.015);
        }
        [0, 1, 2, 3].map(|n| scene.states[FIRST_COUNTER + n].value)
    }

    #[test]
    fn a_manager_spawns_the_missing_medics_first() {
        let world = world();
        let mut scene = Scene::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        scene.look_targets.set_pvs((0..4).collect(), 0.);
        let here = ai.count_allies(&world, &scene, Vec3::ZERO);
        let (allies, medics) = (2, 1);
        assert_eq!(here, Count { allies, medics });
        let ask = |ai: &mut AiRuntime, scene: &mut Scene, input, parameter| {
            let message = (input, parameter);
            ai.ally_manager_input(&world, scene, MANAGER, message, Vec3::ZERO);
        };
        ask(&mut ai, &mut scene, "replenish", "");
        assert_eq!(counted(&mut scene, &world), [1., 1., 0., 0.]);
        // Out of the player's sight they do not count.
        scene.look_targets.set_pvs(Default::default(), 0.);
        ask(&mut ai, &mut scene, "setmaxmedics", "0");
        ask(&mut ai, &mut scene, "setmaxallies", "2");
        ask(&mut ai, &mut scene, "replenish", "");
        assert_eq!(counted(&mut scene, &world), [1., 2., 1., 0.]);
    }

    #[test]
    fn it_tells_when_the_last_ally_is_gone() {
        let world = world();
        let mut scene = Scene::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        scene.look_targets.set_pvs((0..4).collect(), 0.);
        for second in 0..4 {
            scene.time = f64::from(second) * 1.1;
            ai.think_ally_managers(&world, &mut scene, Vec3::ZERO);
        }
        assert_eq!(counted(&mut scene, &world)[3], 0.);
        (scene.states[0].killed, scene.states[1].killed) = (true, true);
        for second in 5..8 {
            scene.time = f64::from(second) * 1.1;
            ai.think_ally_managers(&world, &mut scene, Vec3::ZERO);
        }
        assert_eq!(counted(&mut scene, &world)[3], 1.);
    }
}
