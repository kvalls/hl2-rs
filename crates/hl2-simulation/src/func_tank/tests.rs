//! Mounted guns in small worlds.

use super::*;

fn entity(pairs: &[(&str, &str)]) -> Entity {
    Entity {
        properties: (pairs.iter())
            .map(|(key, value)| ((*key).into(), (*value).into()))
            .collect(),
    }
}

/// A gun at the origin that looks along X and turns 60 degrees to every side.
fn gun(more: &[(&str, &str)]) -> Entity {
    let mut e = entity(&[
        ("classname", "func_tank"),
        ("targetname", "gun"),
        ("origin", "0 0 0"),
        ("yawrate", "200"),
        ("yawrange", "60"),
        ("yawtolerance", "15"),
        ("pitchrate", "120"),
        ("pitchrange", "60"),
        ("pitchtolerance", "15"),
        ("barrel", "31"),
        ("barrelz", "8"),
        ("maxRange", "2500"),
        ("firerate", "15"),
        ("firespread", "0"),
        ("bullet", "3"),
        ("bullet_damage", "20"),
        ("bullet_damage_vs_player", "5"),
        ("persistence", "1"),
        ("effecthandling", "1"),
        ("spawnflags", "1"),
        ("control_volume", "controls"),
    ]);
    for (key, value) in more {
        e.properties.retain(|(k, _)| k != key);
        e.properties.push(((*key).into(), (*value).into()));
    }
    e
}

/// A gun, a mark to aim at and a volume of 16 units around (-60, 0, 0) to work the gun from.
fn world(gun: Entity, mark: &str) -> World {
    let planes = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    let volume = modkit_core::BrushModel {
        id: 1,
        brushes: vec![modkit_core::Brush {
            planes: (planes.into_iter())
                .map(|normal| modkit_core::Plane {
                    normal,
                    distance: 8.,
                })
                .collect(),
            contents: 1,
        }],
        mins: Vec3::splat(-8.),
        maxs: Vec3::splat(8.),
        ..Default::default()
    };
    World {
        entities: vec![
            gun,
            entity(&[
                ("classname", "info_target"),
                ("targetname", "mark"),
                ("origin", mark),
            ]),
            entity(&[
                ("classname", "trigger_multiple"),
                ("targetname", "controls"),
                ("model", "*1"),
                ("spawnflags", "1"),
                ("origin", "-60 0 0"),
            ]),
            entity(&[("classname", "npc_zombie"), ("origin", "500 6 -30")]),
        ],
        brush_models: vec![volume],
        ..World::default()
    }
}

struct Range {
    world: World,
    scene: Scene,
    physics: Physics,
    player: Operator,
}

impl Range {
    fn new(gun: Entity, mark: &str) -> Self {
        let world = world(gun, mark);
        Self {
            scene: Scene::new(&world),
            physics: Physics::new(&world),
            player: Operator {
                feet: Vec3::new(0., 900., 0.),
                direction: Vec3::X,
                ..Operator::default()
            },
            world,
        }
    }

    fn run(&mut self, seconds: f32) -> Vec<NpcShot> {
        for _ in 0..(seconds / TICK).round() as usize {
            self.scene.tick(&self.world, self.player.feet, TICK);
            tick(&self.world, &mut self.scene, &self.physics, self.player);
        }
        std::mem::take(&mut self.scene.tanks.out.shots)
    }

    fn tank(&self) -> &FuncTank {
        &self.scene.tanks.all[&0]
    }

    fn input(&mut self, input: &str, parameter: &str) {
        assert!(self.scene.tank_input(&self.world, 0, input, parameter));
    }

    fn forward(&self) -> Vec3 {
        self.scene.states[0].rotation * Vec3::X
    }
}

#[test]
fn the_barrel_and_not_the_pivot_points_at_the_target() {
    let mount = Mount {
        barrel: Vec3::new(31., 0., 8.),
        ..Mount::default()
    };
    let target = Vec3::new(300., -120., 60.);
    let (pitch, yaw) = mount.aim_at(target);
    let turned = aim::rotation(pitch, yaw);
    let along = turned * Vec3::X;
    let to = target - turned * mount.barrel;
    let off = to - along * to.dot(along);
    assert!(off.length() < 0.5, "{off}");
    // Nearer than the barrel is long: it stays as it is.
    assert_eq!(mount.aim_at(Vec3::X * 10.), (0., 0.));
}

#[test]
fn a_gun_turns_at_its_rate_and_stops_at_its_range() {
    let axis = |rate| Axis {
        rate,
        range: 60.,
        tolerance: 15.,
        ..Axis::default()
    };
    let mut mount = Mount {
        yaw: axis(200.),
        pitch: axis(120.),
        ..Mount::default()
    };
    let (_, left, limited) = mount.head_for((0., 50.));
    assert!((left - 50.).abs() < 1e-3 && !limited);
    assert_eq!(mount.yaw.speed, 200.);
    mount.advance(0.1);
    assert!((mount.yaw.angle - 20.).abs() < 1e-3);
    // Ten times what is left, once that is less than the rate.
    mount.yaw.angle = 45.;
    mount.head_for((0., 50.));
    assert!((mount.yaw.speed - 50.).abs() < 1e-3);
    // Within the tolerance it turns past its range, beyond it stops there.
    assert!(mount.reaches((0., 74.)) && !mount.reaches((0., 76.)));
    mount.yaw.angle = 0.;
    let (_, left, limited) = mount.head_for((0., 100.));
    assert!(limited && (left - 60.).abs() < 1e-3);
}

#[test]
fn an_active_gun_turns_to_its_target_and_fires_at_its_rate() {
    let mut r = Range::new(gun(&[]), "400 300 0");
    // Without a target it does nothing.
    assert!(r.run(2.).is_empty());
    r.input("settargetentityname", "mark");
    let shots = r.run(3.);
    let to = Vec3::new(400., 300., 0.).normalize();
    assert!(r.forward().dot(to) > 0.999, "{}", r.forward());
    // 15 a second in whole bullets every tenth of a second: one each time.
    let bullets: usize = shots.iter().map(|s| s.directions.len()).sum();
    assert!((24..=29).contains(&bullets), "{bullets}");
    let gun = shots[0].gun.unwrap();
    assert_eq!((shots[0].damage, gun.player_damage), (20., 5.));
    assert_eq!((shots[0].attacker, shots[0].ammo_type.as_str()), (0, "AR2"));
    let heard = r.scene.sounds.iter();
    assert!(heard.clone().any(|s| s.name == "Weapon_functank.Single"));
    r.input("deactivate", "");
    assert!(r.run(2.).is_empty());
}

#[test]
fn a_target_out_of_range_or_behind_the_gun_is_not_shot_at() {
    for origin in ["3000 0 0", "-400 0 0"] {
        let mut r = Range::new(gun(&[]), origin);
        r.input("settargetentityname", "mark");
        r.run(0.1);
        assert!(r.run(4.).is_empty(), "{origin}");
    }
}

#[test]
fn a_position_to_aim_at_needs_no_entity() {
    let mut r = Range::new(gun(&[]), "0 0 0");
    r.input("settargetposition", "500 -500 0");
    assert!(!r.run(2.).is_empty());
    assert!(r.forward().dot(Vec3::new(1., -1., 0.).normalize()) > 0.999);
    r.input("cleartargetentity", "");
    r.run(0.2);
    assert!(r.run(3.).is_empty());
}

#[test]
fn a_gunner_fires_bursts_of_about_a_second() {
    let mut tank = FuncTank::for_entity(0, &gun(&[])).unwrap();
    // An NPC thinks ten times a second and fires one bullet each time.
    let mut times = Vec::new();
    for think in 0..300 {
        let now = 10. + f64::from(think) * 0.1;
        if tank.npc_shot_due(now) {
            times.push(now);
            assert!(!tank.npc_shot_done(now));
        }
    }
    let gaps: Vec<f64> = times.windows(2).map(|t| t[1] - t[0]).collect();
    let mut bursts = vec![1];
    for gap in &gaps {
        match gap {
            gap if *gap < 0.15 => *bursts.last_mut().unwrap() += 1,
            gap => {
                // What a sixth to a third of a second of bullets leaves of its second.
                assert!((0.4..0.9).contains(gap), "{gap}");
                bursts.push(1);
            }
        }
    }
    let whole = &bursts[..bursts.len() - 1];
    assert!(whole.iter().all(|n| (13..=17).contains(n)), "{bursts:?}");
    assert!((12..=16).contains(&bursts.len()), "{bursts:?}");
}

#[test]
fn a_spent_gun_can_no_longer_be_used() {
    let spawn = |ammo| {
        let keys = [("ammo_count", ammo), ("spawnflags", "32")];
        FuncTank::for_entity(0, &gun(&keys)).unwrap()
    };
    let mut two = spawn("2");
    assert!(!two.spend() && two.controllable());
    assert!(two.spend() && !two.controllable());
    assert!(!spawn("-1").spend());
}

#[test]
fn the_player_takes_the_gun_from_its_controls_and_lets_go_when_he_leaves_them() {
    let flags = [("spawnflags", "1312")];
    let mut r = Range::new(gun(&flags), "0 0 0");
    r.run(0.1);
    // From anywhere else his Use does nothing.
    r.scene.use_tank(&r.world, 0);
    assert_eq!(r.scene.tanks.player_gun(), None);
    r.player.feet = Vec3::new(-60., 0., -4.);
    r.player.eye = r.player.feet + Vec3::Z * 64.;
    r.run(0.1);
    r.scene.use_tank(&r.world, 0);
    assert_eq!(r.scene.tanks.player_gun(), Some(0));
    // It follows his view and fires while he holds the key, at its rate in whole ticks.
    r.player.direction = Vec3::new(1., 0.5, 0.).normalize();
    assert!(r.run(1.).is_empty());
    let aim = r.forward();
    assert!(aim.dot(r.player.direction) > 0.99, "{aim}");
    r.player.attack = true;
    let shots = r.run(3.);
    assert!((38..=41).contains(&shots.len()), "{}", shots.len());
    assert!(shots.iter().all(|s| s.attacker == usize::MAX));
    // He walks away: the gun is free.
    r.player.feet = Vec3::new(-200., 0., 0.);
    assert!(r.run(0.1).len() < 2);
    assert_eq!(r.scene.tanks.player_gun(), None);
    // So does the key, and his death.
    r.player.attack = false;
    r.player.feet = Vec3::new(-60., 0., -4.);
    for dies in [false, true] {
        r.run(0.1);
        r.scene.use_tank(&r.world, 0);
        assert_eq!(r.scene.tanks.player_gun(), Some(0));
        r.player.dead = dies;
        if !dies {
            assert!(r.scene.leave_tank());
        }
        r.run(0.1);
        assert_eq!(r.scene.tanks.player_gun(), None);
    }
}

#[test]
fn the_players_shot_near_an_npc_goes_to_the_middle_of_him() {
    let mut r = Range::new(gun(&[("spawnflags", "1312")]), "0 0 0");
    r.player.feet = Vec3::new(-60., 0., -4.);
    r.player.eye = Vec3::new(-60., 0., 30.);
    r.player.attack = true;
    r.run(0.1);
    r.scene.use_tank(&r.world, 0);
    let shots = r.run(1.5);
    let shot = shots.last().unwrap();
    let middle = Vec3::new(500., 6., -30.) + Vec3::Z * crate::ai_hull::center_height("npc_zombie");
    let to = (middle - shot.origin).normalize();
    assert!(shot.directions[0].dot(to) > 0.99999, "{shot:?}");
    // Without the flag it goes where the barrel points.
    let mut plain = Range::new(gun(&[("spawnflags", "32")]), "0 0 0");
    plain.player = r.player;
    plain.run(0.1);
    plain.scene.use_tank(&plain.world, 0);
    let shots = plain.run(1.5);
    let along = plain.forward();
    assert!(shots.last().unwrap().directions[0].dot(along) > 0.99999);
}

#[test]
fn a_friend_in_front_of_the_barrel_holds_its_fire() {
    let from = Vec3::new(0., 0., 50.);
    let blocks = |friend| fire::in_line_of_fire(from, Vec3::X, friend, 0.025);
    assert!(blocks(Vec3::new(300., 90., 36.)));
    assert!(!blocks(Vec3::new(300., 100., 36.)));
    assert!(!blocks(Vec3::new(-300., 0., 36.)));
    assert!(!blocks(Vec3::new(2100., 0., 36.)));
}

#[test]
fn bullets_pass_the_gun_and_its_model() {
    let mut tank = FuncTank::for_entity(0, &gun(&[])).unwrap();
    tank.hold.parent = Some(4);
    tank.crew.gunner = Some(Gunner::Npc(9));
    tank.crew.manned = true;
    let world = world(gun(&[]), "0 0 0");
    let (mut scene, mut out) = (Scene::new(&world), Orders::default());
    tank.fire((0, 1), (Mat4::IDENTITY, Vec3::X), &mut scene, &mut out);
    assert_eq!(out.shots[0].passes(), [9, 0, 4]);
}
