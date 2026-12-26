use super::*;
use crate::ai::runtime::PlayerState;
use crate::npc::Controller;
use crate::physics::Physics;
use modkit_core::animation::{Rig, Sequence};
use modkit_core::{Entity, ModelInstance};

fn entity(pairs: &[(&str, &str)]) -> Entity {
    Entity {
        properties: (pairs.iter())
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }
}
/// Two cops of a squad and a citizen, a goal for the cops and a line for their squad.
fn world() -> World {
    let npc = |class: &str, name: &str, origin: &str| {
        entity(&[
            ("classname", class),
            ("targetname", name),
            ("origin", origin),
            ("squadname", if name == "rebel" { "" } else { "guards" }),
            ("additionalequipment", "weapon_smg1"),
        ])
    };
    let mut world = World {
        entities: vec![
            npc("npc_metropolice", "guard_1", "0 0 0"),
            npc("npc_metropolice", "guard_2", "0 100 0"),
            npc("npc_citizen", "rebel", "0 -300 0"),
            entity(&[
                ("classname", "ai_goal_standoff"),
                ("targetname", "stand"),
                ("actor", "guard_*"),
                ("Aggressiveness", "2"),
                ("HintGroupChangeReaction", "1"),
                ("AbandonIfEnemyHides", "1"),
            ]),
            entity(&[
                ("classname", "ai_battle_line"),
                ("targetname", "line"),
                ("actor", "Guards"),
                ("origin", "200 0 0"),
                ("angles", "0 90 0"),
                ("Active", "0"),
            ]),
        ],
        ..Default::default()
    };
    let crouch = Sequence::new("crouch_idle", "ACT_COVER_SMG1_LOW", 1, 0);
    let rig = Rig {
        sequences: vec![crouch],
        ..Default::default()
    };
    for id in 0..3 {
        let instance = ModelInstance {
            background: false,
            model: "models/fighter.mdl".into(),
            origin: world.entities[id].origin(),
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "npc".into(),
            solid: false,
            solid_mode: None,
            look: Default::default(),
            entity: Some(id),
        };
        world.rigs.insert(instance.asset_key(), rig.clone());
        world.model_instances.push(instance);
    }
    world
}
struct Test {
    world: World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
    ai: AiRuntime,
    player: PlayerState,
}
impl Test {
    fn new(world: World) -> Self {
        let scene = Scene::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        ai.enabled = true;
        Self {
            physics: Physics::new(&world),
            controller: Controller::new(None, Default::default()),
            scene,
            ai,
            world,
            player: PlayerState {
                feet: Vec3::new(500., 0., 0.),
                on_ground: true,
                noclip: true,
                ..Default::default()
            },
        }
    }
    fn run(&mut self, seconds: f64) {
        let until = self.scene.time + seconds;
        while self.scene.time < until {
            self.scene.time += 0.015;
            self.ai.tick(
                &self.world,
                &mut self.scene,
                &mut self.controller,
                &self.physics,
                &[],
                self.player,
            );
        }
    }
    fn input(&mut self, target: usize, input: &str) {
        let message = (target, input.to_owned(), String::new(), usize::MAX);
        self.scene.ai_inputs.push(message);
        self.run(0.15);
    }
    fn standoff(&self, id: usize) -> Option<&Standoff> {
        self.ai.actors[&id].class.standoff()
    }
    fn stands(&self, id: usize) -> bool {
        self.standoff(id).is_some_and(|s| s.active)
    }
}
const GOAL: usize = 3;
const LINE: usize = 4;

#[test]
fn a_goal_takes_in_whom_it_names_also_those_that_come_later() {
    let mut t = Test::new(world());
    t.scene.states[1].killed = true;
    t.run(0.1);
    assert!(!t.stands(0), "the goal does not start active");
    t.input(GOAL, "activate");
    assert!(t.stands(0) && !t.stands(1) && !t.stands(2));
    t.scene.states[1].killed = false;
    t.run(0.2);
    assert!(t.stands(1), "a cop that a maker brings");
    t.input(GOAL, "deactivate");
    assert!(!t.stands(0) && !t.stands(1));
}

#[test]
fn a_battle_line_holds_for_the_squad_while_it_is_active() {
    let mut t = Test::new(world());
    t.input(GOAL, "activate");
    let fronts = |t: &Test, id| t.standoff(id).unwrap().facts.tactics.fronts.clone();
    assert!(fronts(&t, 0).is_empty());
    t.input(LINE, "activate");
    let front = fronts(&t, 0)[0];
    assert_eq!(front.point, Vec3::X * 200.);
    assert!(front.ahead.distance(Vec3::Y) < 1e-3, "{front:?}");
    assert_eq!(t.standoff(1).unwrap().facts.line, Some(Vec3::X * 200.));
    t.input(LINE, "deactivate");
    assert!(fronts(&t, 1).is_empty());
}

#[test]
fn a_line_that_moves_away_is_a_new_constraint() {
    let mut t = Test::new(world());
    t.input(GOAL, "activate");
    t.input(LINE, "activate");
    let mark = |t: &Test| t.ai.map_goals.standoffs.lines[&LINE].mark;
    t.scene.states[LINE].origin.y = 50.;
    t.run(0.2);
    assert_eq!(mark(&t).y, 0.);
    t.scene.states[LINE].origin.y = 70.;
    t.run(0.2);
    assert_eq!(mark(&t).y, 70.);
}

#[test]
fn companions_stay_behind_a_line_ahead_of_the_player() {
    let mut world = world();
    world.entities[GOAL] = entity(&[
        ("classname", "ai_goal_standoff"),
        ("actor", "npc_citizen"),
        ("SearchType", "1"),
        ("StartActive", "1"),
    ]);
    let mut t = Test::new(world);
    t.player.feet = Vec3::new(0., -200., 0.);
    t.run(0.3);
    assert!(t.stands(2), "StartActive, by class name");
    assert_eq!(t.standoff(2).unwrap().facts.leader, Some(t.player.feet));
    let citizen = t.ai.actors.get_mut(&2).unwrap();
    citizen.npc.enemy = Some(0);
    let player = t.player.feet;
    t.ai.prepare_standoff(&t.world, &t.scene, 2, player);
    let front = t.standoff(2).unwrap().facts.tactics.fronts[0];
    assert_eq!(front.ahead, Vec3::Y, "toward the enemy");
    assert_eq!(front.point, player + Vec3::Y * PLAYER_LINE_AHEAD);
}

#[test]
fn a_squad_gives_up_when_nobody_knows_where_the_enemy_is() {
    let mut t = Test::new(world());
    t.input(GOAL, "activate");
    let lost = |t: &mut Test, id: usize, lost: bool| {
        let class = &mut t.ai.actors.get_mut(&id).unwrap().class;
        class.standoff_mut().unwrap().as_mut().unwrap().enemy_lost = lost;
    };
    lost(&mut t, 0, true);
    t.ai.give_up_standoff(&t.scene, 0);
    assert!(t.stands(0), "guard_2 still sees him");
    lost(&mut t, 1, true);
    t.ai.give_up_standoff(&t.scene, 0);
    assert!(!t.stands(0) && !t.stands(1));
}

#[test]
fn an_attacked_cop_takes_cover_first() {
    let mut t = Test::new(world());
    t.scene.states[0].rotation = glam::Quat::IDENTITY;
    t.player.noclip = false;
    t.input(GOAL, "activate");
    t.run(2.);
    let cop = &t.ai.actors[&0];
    assert!(cop.npc.enemy.is_some(), "{:?}", cop.npc.state);
    let standoff = t.standoff(0).unwrap();
    assert!(standoff.running, "{:?}", cop.npc.schedule);
    let regulator = cop.npc.shot_regulator.as_ref().unwrap();
    assert_eq!((regulator.min_burst, regulator.max_burst), (3, 6));
    assert_eq!((regulator.min_rest, regulator.max_rest), (0.6, 2.5));
    t.input(GOAL, "deactivate");
    t.run(1.);
    let cop = &t.ai.actors[&0];
    assert!(!cop.class.standoff().unwrap().running);
    let regulator = cop.npc.shot_regulator.as_ref().unwrap();
    assert_ne!((regulator.min_burst, regulator.max_burst), (3, 6));
}

/// The cops, soldiers and citizens of the game can crouch with every gun they stand off with.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_fighters_crouch_with_their_guns() {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let guns: [(&str, &[&str]); 3] = [
        ("npc_metropolice", &["weapon_pistol", "weapon_smg1"]),
        ("npc_combine_s", &["weapon_smg1", "weapon_ar2"]),
        ("npc_citizen", &["weapon_smg1", "weapon_ar2"]),
    ];
    let model = |class: &str| match class {
        "npc_combine_s" => "models/combine_soldier.mdl",
        "npc_citizen" => "models/humans/group03/male_07.mdl",
        _ => "models/police.mdl",
    };
    for (class, weapons) in guns {
        let mut world = World {
            entities: vec![entity(&[
                ("classname", class),
                ("origin", "0 0 0"),
                ("model", model(class)),
            ])],
            ..Default::default()
        };
        source_assets::models::append_models(&mut world, &vfs);
        let scene = Scene::new(&world);
        for weapon in weapons {
            let crouches = crouches(&world, &scene, 0, Some(weapon));
            assert_eq!(crouches, Some(true), "{class} with {weapon}");
        }
    }
}

/// An installed map whose named NPCs are in the world, with the player at `feet`.
fn owned_map(name: &str, present: &[&str], feet: Vec3) -> Test {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
    let mut world = (source_assets::bsp::Bsp::parse(&data).unwrap())
        .world(name)
        .unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    let guns = crate::npc_weapons::definitions(&vfs).unwrap();
    let guns: Vec<String> = guns.into_values().map(|gun| gun.world_model).collect();
    source_assets::models::append_rigs(&mut world, &vfs, &guns);
    let mut scene = Scene::new(&world);
    for (id, e) in world.entities.iter().enumerate() {
        if present.iter().any(|name| e.is_named(name)) {
            (scene.states[id].killed, scene.states[id].visible) = (false, true);
        }
    }
    let revision = u32::from_le_bytes(data[1032..1036].try_into().unwrap());
    let controller = crate::actors::prepare_npcs(&mut world, &vfs, name, revision, &scene);
    let mut ai = AiRuntime::new(&world, Some(&vfs));
    ai.enabled = true;
    Test {
        physics: Physics::new(&world),
        controller,
        scene,
        ai,
        world,
        player: PlayerState {
            feet,
            on_ground: true,
            suit: true,
            ..Default::default()
        },
    }
}
impl Test {
    /// Whole ticks of the NPC stage, with `each` after every one of them.
    fn play(&mut self, seconds: f64, mut each: impl FnMut(&mut Self)) {
        let body = modkit_core::movement::Player::new(self.player.feet + Vec3::Z * 64.);
        for _ in 0..(seconds / 0.015) as usize {
            self.scene.tick(&self.world, self.player.feet, 0.015);
            for (id, s) in self.scene.states.iter().enumerate() {
                (self.physics).set_entity(id, s.origin, s.rotation, s.collides());
            }
            crate::posed_colliders::pose(&self.world, &self.scene, &mut self.physics);
            self.physics.refresh_queries();
            self.ai.tick(
                &self.world,
                &mut self.scene,
                &mut self.controller,
                &self.physics,
                &[],
                self.player,
            );
            crate::actors::tick_npcs(
                &mut self.controller,
                &mut self.scene,
                &self.world,
                &mut self.physics,
                &body,
                false,
            );
            each(self);
        }
    }
    fn named(&self, name: &str) -> usize {
        let mut entities = self.world.entities.iter();
        entities.position(|e| e.is_named(name)).unwrap()
    }
}

/// d1_canals_07's generator room: its goal keeps the cops at the hints of their group, where they
/// shoot in bursts and hide in between.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_generator_room_cops_fight_from_their_groups_hints() {
    let cops = [
        "canals_npc_gatehousecop1",
        "canals_npc_gatehousecop2",
        "canals_npc_gatehousecop3",
    ];
    let mut t = owned_map("d1_canals_07", &cops, Vec3::new(7440., 1856., -383.));
    let ids = cops.map(|name| t.named(name));
    let goal = t.named("standoff_genroom");
    let start = (goal, "activate".to_owned(), String::new(), usize::MAX);
    (t.scene.ai_inputs).push(start);
    let hints: Vec<Vec3> = (t.world.entities.iter())
        .filter(|e| e.get("Group") == Some("nodes_hint_generatorroomcops"))
        .map(|e| e.origin())
        .collect();
    let mut shots = [(); 3].map(|()| Vec::new());
    let mut hides = [0; 3];
    t.play(30., |t| {
        for shot in std::mem::take(&mut t.ai.shots) {
            let cop = ids.iter().position(|&id| id == shot.attacker).unwrap();
            shots[cop].push(t.scene.time);
        }
        for (cop, &id) in ids.iter().enumerate() {
            let actor = &t.ai.actors[&id];
            let hides_now = actor.npc.schedule.as_deref() == Some("SCHED_TAKE_COVER_FROM_ENEMY");
            let settled = actor.npc.activity == "ACT_IDLE" && t.scene.time > 5.;
            if hides_now && settled {
                hides[cop] += 1;
                let at = t.scene.states[id].origin.truncate();
                let near = |h: &Vec3| h.truncate().distance(at) < 24.;
                assert!(hints.iter().any(near), "cop {cop} hides at {at}");
            }
        }
    });
    for (cop, times) in shots.iter().enumerate() {
        assert!(hides[cop] > 0, "cop {cop} hid at a hint");
        // Bursts end with a rest of 0.6 to 2.5 s; shots within one follow at once.
        let times: Vec<f64> = times.iter().copied().filter(|&at| at > 1.).collect();
        let mut bursts = vec![1];
        for pair in times.windows(2) {
            if pair[1] - pair[0] > 0.6 {
                bursts.push(0);
            }
            *bursts.last_mut().unwrap() += 1;
        }
        println!("cop {cop}: {bursts:?}");
        assert!(bursts.len() > 3, "{times:?}");
        assert!(bursts.iter().all(|&shots| shots <= 6), "{bursts:?}");
    }
}

/// The last cops of d1_canals_03 have two low barriers: who hides there crouches, and stands up
/// for his shots.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_last_cops_of_the_canal_crouch_behind_their_barriers() {
    let cops = [
        "underground_npc_mc_droppers03",
        "underground_npc_mc_droppers04",
    ];
    let mut t = owned_map("d1_canals_03", &cops, Vec3::new(100., -780., -950.));
    let ids = cops.map(|name| t.named(name));
    for (id, x) in ids.into_iter().zip([250., 40.]) {
        t.scene.states[id].origin = Vec3::new(x, -1380., -930.);
    }
    let goal = t.named("end_cops_standoff");
    let start = (goal, "activate".to_owned(), String::new(), usize::MAX);
    (t.scene.ai_inputs).push(start);
    let mut last = [(); 2].map(|()| String::new());
    t.play(30., |t| {
        t.ai.shots.clear();
        for (cop, &id) in ids.iter().enumerate() {
            let (actor, state) = (&t.ai.actors[&id], &t.scene.states[id]);
            let s = actor.class.standoff();
            let line = format!(
                "{} {:?} {} {:?} low={}",
                actor.npc.schedule.as_deref().unwrap_or("-"),
                actor.npc.state,
                state.animation,
                s.map(|s| s.posture),
                s.is_some_and(|s| s.low_hint),
            );
            if line != last[cop] {
                println!("{:.2} cop{cop} {line} at {:.0}", t.scene.time, state.origin);
                last[cop] = line;
            }
        }
    });
}
