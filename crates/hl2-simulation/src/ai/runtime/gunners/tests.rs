//! Guns that call NPCs, in a small world.

use super::*;
use crate::npc::Controller;
use modkit_core::Entity;

fn entity(pairs: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: pairs.iter().map(own).collect(),
    }
}

const GUN: usize = 0;
const COP: usize = 2;
const OTHER: usize = 3;

/// A gun that looks along X, its place, two cops (one stands there, the other a long way off)
/// and the global that lets the player be.
fn world(flags: &str, precriminal: bool) -> World {
    let cop = |name: &str, origin: &str| {
        entity(&[
            ("classname", "npc_metropolice"),
            ("targetname", name),
            ("origin", origin),
            ("additionalequipment", "weapon_pistol"),
            ("squadname", name),
        ])
    };
    World {
        entities: vec![
            entity(&[
                ("classname", "func_tank"),
                ("targetname", "gun"),
                ("origin", "40 0 40"),
                ("yawrate", "200"),
                ("yawrange", "60"),
                ("yawtolerance", "15"),
                ("pitchrate", "120"),
                ("pitchrange", "60"),
                ("pitchtolerance", "15"),
                ("barrel", "30"),
                ("maxRange", "2000"),
                ("firerate", "15"),
                ("bullet", "3"),
                ("bullet_damage", "20"),
                ("bullet_damage_vs_player", "5"),
                ("effecthandling", "1"),
                ("playerlocktimebeforefire", "0.3"),
                ("npc_man_point", "place"),
                ("spawnflags", flags),
                ("OnGotController", "x,Trigger,,0,-1"),
            ]),
            entity(&[
                ("classname", "info_target"),
                ("targetname", "place"),
                ("origin", "0 0 16"),
            ]),
            cop("cop", "4 0 0"),
            cop("other", "0 900 0"),
            entity(&[
                ("classname", "env_global"),
                ("globalstate", "gordon_precriminal"),
                ("initialstate", if precriminal { "1" } else { "0" }),
                ("spawnflags", "1"),
            ]),
        ],
        ..Default::default()
    }
}

struct Rig {
    world: World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
    ai: AiRuntime,
    player: PlayerState,
}

impl Rig {
    fn new(flags: &str, precriminal: bool) -> Self {
        let world = world(flags, precriminal);
        let mut ai = AiRuntime::new(&world, None);
        ai.enabled = true;
        Self {
            scene: Scene::new(&world),
            physics: Physics::new(&world),
            controller: Controller::new(None, Default::default()),
            ai,
            player: PlayerState {
                feet: Vec3::new(-3000., 0., 0.),
                facing: Vec3::X,
                on_ground: true,
                ..PlayerState::default()
            },
            world,
        }
    }

    /// The bullets of that time.
    fn run(&mut self, seconds: f64) -> Vec<crate::npc_weapons::NpcShot> {
        for _ in 0..(seconds / 0.015).round() as usize {
            let Self { world, scene, .. } = self;
            scene.tick(world, self.player.feet, 0.015);
            let operator = Operator::default();
            func_tank::tick(world, scene, &self.physics, operator);
            self.ai.tick(
                world,
                scene,
                &mut self.controller,
                &self.physics,
                &[],
                self.player,
            );
        }
        std::mem::take(&mut self.scene.tanks.out.shots)
    }

    fn tank(&self) -> &FuncTank {
        &self.scene.tanks.all[&GUN]
    }

    fn gunner(&self, npc: usize) -> &Gunner {
        self.ai.actors[&npc].class.gunner().unwrap()
    }

    fn send(&mut self, input: &str, parameter: &str) {
        assert!(self.scene.tank_input(&self.world, GUN, input, parameter));
    }
}

#[test]
fn a_cop_the_map_names_takes_the_gun_and_fires_it_at_the_player() {
    let mut r = Rig::new("1312", false);
    r.run(0.5);
    r.send("findnpctomantank", "cop");
    assert!(r.run(1.5).is_empty());
    let expected = Some(func_tank::Gunner::Npc(COP));
    assert_eq!(r.tank().crew.gunner, expected);
    assert!(r.tank().crew.manned && r.gunner(COP).mounted);
    // His weapon is put away, and his arms hold the gun.
    assert_eq!(r.ai.weapon_world_model(COP), None);
    assert!(r.scene.parts.guns.contains_key(&COP));
    // Without an enemy he turns it about.
    let before = r.scene.states[GUN].rotation;
    assert!(r.run(6.).is_empty());
    assert!(r.scene.states[GUN].rotation.angle_between(before) > 0.02);
    // The player stands in front of it.
    r.player.feet = Vec3::new(600., 150., 0.);
    let shots = r.run(4.);
    assert!((14..=36).contains(&shots.len()), "{}", shots.len());
    assert!(shots.iter().all(|s| s.attacker == COP));
    let last = shots.last().unwrap();
    let to = (r.player.eye() - last.origin).normalize();
    assert!(last.directions[0].dot(to) > 0.998, "{last:?}");
    // Out of its arc he is no enemy for a gunner.
    r.player.feet = Vec3::new(-100., 800., 0.);
    r.run(4.5);
    assert!(r.run(1.).is_empty());
    assert_eq!(r.ai.actors[&COP].npc.enemy, None);
}

#[test]
fn a_gunner_leaves_when_called_off_and_when_he_dies() {
    let mut r = Rig::new("1312", true);
    r.run(0.5);
    r.send("findnpctomantank", "cop");
    r.run(1.);
    assert!(r.tank().crew.manned);
    r.send("forcenpcoff", "");
    r.run(0.3);
    assert_eq!(r.tank().crew.gunner, None);
    assert!(!r.gunner(COP).mounted && r.gunner(COP).tank.is_none());
    assert!(r.ai.weapon_world_model(COP).is_some() || r.ai.weapon_defs.is_empty());
    assert!(!r.scene.parts.guns.contains_key(&COP));
    // Busy for ten seconds: the gun that calls whoever is near finds only the other.
    r.run(8.);
    assert_eq!(r.tank().crew.npc(), Some(OTHER));
    r.scene.states[OTHER].killed = true;
    r.run(0.1);
    assert_eq!(r.tank().crew.gunner, None);
    // He is free again: the gun takes him back.
    r.run(12.);
    assert_eq!(r.tank().crew.npc(), Some(COP));
}

#[test]
fn a_gun_for_named_npcs_only_calls_nobody_by_itself() {
    let mut r = Rig::new("2336", true);
    r.run(9.);
    assert_eq!(r.tank().crew.gunner, None);
    r.send("findnpctomantank", "nobody");
    r.run(0.1);
    assert_eq!(r.tank().crew.gunner, None);
    r.send("findnpctomantank", "cop");
    r.run(0.1);
    assert_eq!(r.tank().crew.npc(), Some(COP));
    // One without the flags is not for NPCs at all; a plain one finds the nearest after five
    // seconds, unless it was told to stop.
    let mut never = Rig::new("32", true);
    never.send("findnpctomantank", "cop");
    never.run(9.);
    assert_eq!(never.tank().crew.gunner, None);
    let mut plain = Rig::new("1056", true);
    plain.run(4.5);
    assert_eq!(plain.tank().crew.gunner, None);
    plain.run(3.);
    assert_eq!(plain.tank().crew.npc(), Some(COP));
    let mut told = Rig::new("1056", true);
    told.send("stopfindingnpcs", "");
    told.run(9.);
    assert_eq!(told.tank().crew.gunner, None);
}

#[test]
fn a_gunner_hurt_by_a_player_behind_him_leaves_the_gun() {
    let mut r = Rig::new("1312", false);
    r.run(0.5);
    r.send("findnpctomantank", "cop");
    r.run(1.);
    assert!(r.gunner(COP).mounted);
    let mut hurt = |r: &mut Rig, feet: Vec3| {
        r.player.feet = feet;
        r.scene.npc_damage.push(crate::entities::NpcDamage {
            victim: COP,
            damage: 2.,
            by_player: true,
            ..Default::default()
        });
        r.run(0.3);
        r.gunner(COP).mounted
    };
    assert!(hurt(&mut r, Vec3::new(700., 100., 0.)));
    assert!(!hurt(&mut r, Vec3::new(-300., 0., 0.)));
}
