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
    ]);
    for (key, value) in more {
        e.properties.retain(|(k, _)| k != key);
        e.properties.push(((*key).into(), (*value).into()));
    }
    e
}

fn world(entities: Vec<Entity>) -> World {
    World {
        entities,
        ..World::default()
    }
}

fn run(world: &World, scene: &mut Scene, seconds: f32) -> Vec<TankShot> {
    let physics = Physics::new(world);
    let mut shots = Vec::new();
    for _ in 0..(seconds / 0.015) as usize {
        scene.time += 0.015;
        tick(world, scene, &physics, Operator::default(), 0.015);
        shots.append(&mut scene.tanks.shots);
    }
    shots
}

#[test]
fn the_barrel_and_not_the_pivot_points_at_the_target() {
    let mount = Mount {
        barrel: Vec3::new(31., 4., 8.),
        ..Mount::default()
    };
    let target = Vec3::new(300., -120., 60.);
    let (pitch, yaw) = mount.aim_at(target);
    let turned = aim::rotation(pitch, yaw);
    let start = turned * mount.barrel;
    let along = turned * Vec3::X;
    let to = target - start;
    let off = to - along * to.dot(along);
    assert!(off.length() < 1.5, "{off}");
    // Nearer than the barrel is long: it stays as it is.
    assert_eq!(mount.aim_at(Vec3::X * 10.), (0., 0.));
}

#[test]
fn a_gun_turns_at_its_rate_and_stops_at_its_range() {
    let mut mount = Mount {
        yaw: Axis {
            rate: 200.,
            range: 60.,
            tolerance: 15.,
            ..Axis::default()
        },
        pitch: Axis {
            rate: 120.,
            range: 60.,
            tolerance: 15.,
            ..Axis::default()
        },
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
    let world = world(vec![
        gun(&[("OnFire", "x,Kill,,0,-1")]),
        entity(&[
            ("classname", "info_target"),
            ("targetname", "mark"),
            ("origin", "400 300 0"),
        ]),
    ]);
    let mut scene = Scene::new(&world);
    // Without a target it does nothing.
    assert!(run(&world, &mut scene, 2.).is_empty());
    assert!(scene.tank_input(&world, 0, "settargetentityname", "mark"));
    let shots = run(&world, &mut scene, 3.);
    let forward = scene.states[0].rotation * Vec3::X;
    let to = Vec3::new(400., 300., 0.).normalize();
    assert!(forward.dot(to) > 0.999, "{forward}");
    let bullets: usize = shots.iter().map(|s| s.shot.directions.len()).sum();
    assert!((30..=46).contains(&bullets), "{bullets}");
    assert_eq!(shots[0].shot.ammo_type, "AR2");
    assert_eq!((shots[0].shot.damage, shots[0].player_damage), (20., 5.));
    assert!(scene.sounds.iter().any(|s| s.name == "Weapon_functank.Single"));
    // Deactivate ends it.
    assert!(scene.tank_input(&world, 0, "deactivate", ""));
    assert!(run(&world, &mut scene, 2.).is_empty());
}

#[test]
fn a_target_out_of_range_or_behind_the_gun_is_not_shot_at() {
    for origin in ["3000 0 0", "-400 0 0"] {
        let world = world(vec![
            gun(&[]),
            entity(&[
                ("classname", "info_target"),
                ("targetname", "mark"),
                ("origin", origin),
            ]),
        ]);
        let mut scene = Scene::new(&world);
        scene.tank_input(&world, 0, "settargetentityname", "mark");
        run(&world, &mut scene, 0.1);
        assert!(run(&world, &mut scene, 4.).is_empty(), "{origin}");
    }
}

#[test]
fn a_gunner_fires_bursts_of_about_a_second() {
    let mut tank = FuncTank::for_entity(0, &gun(&[])).unwrap();
    let (mut now, mut times) = (10f64, Vec::new());
    while now < 20. {
        if tank.npc_shot_due(now) {
            times.push(now);
            assert!(!tank.npc_shot_done(now));
        }
        now += 0.01;
    }
    // 13 to 17 bullets, a sixtieth to a thirtieth of a second apart, once a second.
    assert!((130..=170).contains(&times.len()), "{}", times.len());
    let gaps: Vec<f64> = times.windows(2).map(|t| t[1] - t[0]).collect();
    let pauses = gaps.iter().filter(|gap| **gap > 0.1).count();
    assert!((8..=10).contains(&pauses), "{pauses}");
}

#[test]
fn a_spent_gun_can_no_longer_be_used() {
    let mut tank = FuncTank::for_entity(0, &gun(&[("ammo_count", "2"), ("spawnflags", "32")]))
        .unwrap();
    assert!(!tank.spend() && tank.controllable());
    assert!(tank.spend() && !tank.controllable());
    let mut endless = FuncTank::for_entity(0, &gun(&[("ammo_count", "-1")])).unwrap();
    assert!(!endless.spend());
}
