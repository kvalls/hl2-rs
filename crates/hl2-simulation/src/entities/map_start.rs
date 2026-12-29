//! What a map starts for, and CLogicAuto's think 0.2 s after that (SDK 2013 logicauto.cpp;
//! gameinterface.cpp LevelInit sets the reason).
use super::{number, Scene};
use crate::player_damage::{ScreenFade, FFADE_IN, FFADE_OUT, FFADE_PURGE, FFADE_STAYOUT};
use modkit_core::World;

/// CLogicAuto::Activate: SetNextThink(curtime + 0.2).
const LOGIC_AUTO_THINK: f64 = 0.2;
/// SF_AUTO_FIREONCE.
const FIRE_ONCE: u32 = 1;

/// The load reason for logic_auto (SDK gpGlobals->eLoadType).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapLoad {
    #[default]
    NewGame,
    /// The player came over from another map.
    Transition,
    /// The level behind the main menu.
    Background,
    /// Only a staged snapshot uses this reason. There is no live load command yet.
    SavedGame,
}
impl MapLoad {
    fn output(self) -> &'static str {
        match self {
            Self::NewGame => "OnNewGame",
            Self::Transition => "OnMapTransition",
            Self::Background => "OnBackgroundMap",
            Self::SavedGame => "OnLoadGame",
        }
    }
}

impl Scene {
    /// A staged scene already has the spawn hold. Reset only the reason and
    /// deadline after validating and installing the saved state.
    pub(super) fn arm_logic_autos(&mut self, load: MapLoad) {
        self.logic_auto_at = Some((self.time + LOGIC_AUTO_THINK, load));
    }

    pub(super) fn schedule_logic_autos(&mut self, load: MapLoad) {
        self.arm_logic_autos(load);
        // The client draws nothing of the map before that think's outputs have run (the
        // owner saw d1_trainstation_01's G-Man, in front of the master player start, for
        // the 0.2 s before OnNewGame's viewcontrol_black and intro fade): black until it.
        self.screen_fades.push(ScreenFade::new(
            [0, 0, 0, 255],
            0.,
            0.,
            FFADE_OUT | FFADE_STAYOUT,
        ));
    }
    /// CLogicAuto::Think once its time has come: the output for what the map was loaded for, then
    /// OnMapSpawn. One whose global state is not on fires neither, now or later.
    pub(super) fn think_logic_autos(&mut self, world: &World) {
        let Some((at, load)) = self.logic_auto_at else {
            return;
        };
        if self.time + 1e-6 < at {
            return;
        }
        self.logic_auto_at = None;
        for (id, entity) in world.entities.iter().enumerate() {
            if entity.class() != "logic_auto" || self.states[id].killed {
                continue;
            }
            let global = entity.get("globalstate").map_or("", str::trim);
            if !global.is_empty() && !self.globals.is_on(global) {
                continue;
            }
            self.fire(id, load.output(), usize::MAX);
            self.fire(id, "OnMapSpawn", usize::MAX);
            if number(entity, "spawnflags", 0.) as u32 & FIRE_ONCE != 0 {
                self.remove_entity(id);
            }
        }
        // Lift the spawn hold; the outputs just fired are delivered in this same tick.
        self.screen_fades.push(ScreenFade::new(
            [0, 0, 0, 0],
            0.,
            0.,
            FFADE_IN | FFADE_PURGE,
        ));
    }
    /// The map's first logic_auto think has not run yet (nothing of the map is drawn).
    pub fn logic_autos_pending(&self) -> bool {
        self.logic_auto_at.is_some()
    }
    /// The logic_auto think at once: a background level's first frame is drawn through the
    /// camera its spawn outputs enable, before any time passes (no flash of the spawn view).
    pub fn think_logic_autos_now(&mut self, world: &World) {
        if let Some((at, _)) = self.logic_auto_at.as_mut() {
            *at = self.time;
        }
        self.think_logic_autos(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::IoTrace;
    use glam::Vec3;
    use modkit_core::Entity;

    #[test]
    fn the_map_stays_black_until_the_logic_auto_think() {
        let world = World::default();
        let mut scene = Scene::new(&world);
        let hold = std::mem::take(&mut scene.screen_fades);
        assert_eq!(hold.len(), 1);
        assert_eq!(hold[0].color, [0, 0, 0, 255]);
        assert_eq!(hold[0].flags, FFADE_OUT | FFADE_STAYOUT);
        for _ in 0..13 {
            scene.tick(&world, Vec3::ZERO, 0.015);
        }
        assert!(scene.screen_fades.is_empty());
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert_eq!(scene.screen_fades.len(), 1);
        assert_ne!(scene.screen_fades[0].flags & FFADE_PURGE, 0);
        // A background level thinks at once: the hold and its purge arrive together.
        let mut background = Scene::new(&world);
        background.think_logic_autos_now(&world);
        let flags: Vec<_> = background.screen_fades.iter().map(|f| f.flags).collect();
        assert_eq!(flags.len(), 2);
        assert_ne!(flags[1] & FFADE_PURGE, 0);
    }

    fn auto(name: &str, keys: &[(&str, &str)]) -> Entity {
        let own = [("classname", "logic_auto"), ("targetname", name)];
        let pairs = own.iter().chain(keys);
        Entity {
            properties: pairs
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }
    /// The connections a map's logic_autos fire at their think, `name>target` each.
    fn fired(world: &World, load: MapLoad, on: &[&str]) -> Vec<String> {
        let mut scene = Scene::with_campaign(world, load);
        for global in on {
            let set = Entity {
                properties: vec![("globalstate".to_owned(), (*global).to_owned())],
            };
            scene.globals.input(&set, "turnon", "");
        }
        scene.io_trace = Some(IoTrace::default());
        let mut lines = Vec::new();
        for _ in 0..40 {
            scene.tick(world, Vec3::ZERO, 0.015);
            lines.extend(scene.io_trace.as_mut().unwrap().take_lines(world));
        }
        let output = lines.iter().filter(|l| l.contains(" output: "));
        output
            .map(|l| {
                let name = l.split(['(', ')']).nth(3).unwrap_or("");
                let target = l.split(['(', ')']).nth(5).unwrap_or("");
                let part = |s: &str, n| s.split(',').nth(n).unwrap_or("").to_owned();
                format!("{}>{}", part(name, 1), part(target, 0))
            })
            .collect()
    }

    #[test]
    fn the_reason_for_the_load_comes_before_the_spawn_and_each_list_backwards() {
        // d1_canals_01a's tone mapping (retail: max, bloom, rate, min, then bloom, rate, min, max).
        let world = World {
            entities: vec![auto(
                "a",
                &[
                    ("OnMapTransition", "t1,Trigger,,0,-1"),
                    ("OnMapSpawn", "s1,Trigger,,0,-1"),
                    ("OnMapTransition", "t2,Trigger,,0,-1"),
                    ("OnMapSpawn", "s2,Trigger,,0,-1"),
                    ("OnNewGame", "n1,Trigger,,0,-1"),
                    ("OnBackgroundMap", "b1,Trigger,,0,-1"),
                ],
            )],
            ..Default::default()
        };
        let walked = ["a>t2", "a>t1", "a>s2", "a>s1"];
        assert_eq!(fired(&world, MapLoad::Transition, &[]), walked);
        let new = ["a>n1", "a>s2", "a>s1"];
        assert_eq!(fired(&world, MapLoad::NewGame, &[]), new);
        let behind = ["a>b1", "a>s2", "a>s1"];
        assert_eq!(fired(&world, MapLoad::Background, &[]), behind);
    }

    #[test]
    fn only_a_successful_restore_changes_the_load_reason_and_deadline() {
        use crate::entities::saves::EntitySnapshot;
        use crate::globals::GlobalState;
        let load = ("OnLoadGame", "load,Trigger,,0,-1");
        let world = World {
            name: "test".into(),
            entities: vec![
                auto(
                    "enabled",
                    &[
                        ("globalstate", "ready"),
                        load,
                        ("OnNewGame", "new,Trigger,,0,-1"),
                        ("OnMapSpawn", "spawn,Trigger,,0,-1"),
                    ],
                ),
                auto("disabled", &[("globalstate", "later"), load]),
                auto("removed", &[load]),
            ],
            ..Default::default()
        };
        let mut before = Scene::new(&world);
        before.globals.set_state("ready", GlobalState::On);
        before.remove_entity(2);
        let saved = EntitySnapshot::capture(&world, &before, "test", 0, 3).unwrap();
        let mut after = Scene::new(&world);
        after.time = 10.;
        let original = after.logic_auto_at;
        assert!(saved
            .restore_into(&world, &mut after, "other", &[0, 1, 2])
            .is_err());
        assert_eq!(after.logic_auto_at, original);
        saved
            .restore_into(&world, &mut after, "test", &[0, 1, 2])
            .unwrap();
        assert_eq!(after.screen_fades.len(), 1);
        after.time = 10.195;
        after.think_logic_autos(&world);
        assert!(after.queue.is_empty());
        after.time = 10.21;
        after.think_logic_autos(&world);
        after.think_logic_autos(&world);
        let targets: Vec<_> = after.queue.iter().map(|p| p.target.as_str()).collect();
        assert_eq!(targets, ["load", "spawn"]);
    }

    #[test]
    fn a_global_state_that_is_off_silences_its_auto() {
        let spawn = ("OnMapSpawn", "x,Trigger,,0,-1");
        let world = World {
            entities: vec![
                auto("gated", &[("globalstate", "suit_no_sprint"), spawn]),
                auto("free", &[("globalstate", ""), ("spawnflags", "1"), spawn]),
            ],
            ..Default::default()
        };
        assert_eq!(fired(&world, MapLoad::NewGame, &[]), ["free>x"]);
        let on = fired(&world, MapLoad::NewGame, &["suit_no_sprint"]);
        assert_eq!(on, ["gated>x", "free>x"]);
        let mut scene = Scene::new(&world);
        scene.think_logic_autos_now(&world);
        // SF_AUTO_FIREONCE takes it out of the map.
        assert!(scene.states[1].killed && !scene.states[0].killed);
    }
}
