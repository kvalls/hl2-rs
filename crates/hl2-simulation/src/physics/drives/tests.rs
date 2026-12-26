use super::*;
use crate::physics::constraints::tests::Map;

/// Degrees/s around an axis.
fn spin(map: &mut Map, axis: Vec3) -> f32 {
    map.body(0).angvel().dot(axis).to_degrees()
}

/// d1_canals_03's stirrer: a motor with a hinge of its own that runs from the start.
#[test]
fn a_motor_turns_its_object_up_to_its_speed() {
    let mut map = Map::new(&[
        ("classname", "phys_motor"),
        ("attach1", "load"),
        ("origin", "0 0 100"),
        ("axis", "0 0 77"),
        ("speed", "-30"),
        ("spinup", "1"),
        ("inertiafactor", "50"),
        // Starts on, with a hinge.
        ("spawnflags", "5"),
    ]);
    map.run(20);
    let early = spin(&mut map, Vec3::Z);
    map.run(200);
    let (late, at) = (spin(&mut map, Vec3::Z), map.at(0));
    assert!(early > 5. && early < 15., "a third of its spin-up: {early}");
    // The axis points down.
    assert!((late - 30.).abs() < 1.5, "{late}");
    assert!(
        at.distance(Vec3::Z * 100.) < 0.5,
        "its hinge holds it: {at}"
    );
}

/// d1_town_01's propeller traps: a motor on an object that hangs on its own hinge.
#[test]
fn a_motor_takes_turn_on_set_speed_and_turn_off() {
    let hinge: &[(&str, &str)] = &[
        ("classname", "phys_hinge"),
        ("attach1", "load"),
        ("origin", "0 0 100"),
        ("hingeaxis", "0 0 120"),
    ];
    let motor = [
        ("classname", "phys_motor"),
        ("attach1", "load"),
        ("origin", "0 0 100"),
        ("axis", "0 0 120"),
        ("speed", "1200"),
        ("spinup", "1"),
        ("inertiafactor", "5"),
    ];
    let mut map = Map::with(&motor, &[hinge]);
    map.run(50);
    assert_eq!(spin(&mut map, Vec3::Z), 0.);
    map.scene.send(2, "TurnOn", "");
    map.run(200);
    let fast = spin(&mut map, Vec3::Z);
    assert!((fast - 1200.).abs() < 60., "{fast}");
    map.scene.send(2, "SetSpeed", "600");
    map.run(200);
    let slower = spin(&mut map, Vec3::Z);
    assert!((slower - 600.).abs() < 40., "{slower}");
    map.scene.send(2, "TurnOff", "");
    map.run(1);
    let off = spin(&mut map, Vec3::Z);
    map.run(50);
    let later = spin(&mut map, Vec3::Z);
    assert!(
        (off - later).abs() < 40.,
        "nothing drives it: {off} {later}"
    );
}

/// d1_canals_07's gate: 4000 units/s^2 whatever the mass, for a tenth of a second.
#[test]
fn a_thruster_pushes_for_its_time() {
    let mut map = Map::new(&[
        ("classname", "phys_thruster"),
        ("attach1", "load"),
        ("origin", "0 0 100"),
        ("angles", "0 90 0"),
        ("force", "4000"),
        ("forcetime", "0.1"),
        // Force, torque, whatever the mass.
        ("spawnflags", "22"),
    ]);
    map.run(5);
    assert!(map.body(0).linvel().y.abs() < 1e-3);
    map.scene.send(2, "Activate", "");
    map.run(40);
    let speed = map.body(0).linvel().y / SCALE;
    assert!((380. ..480.).contains(&speed), "{speed}");
    map.scene.send(2, "Activate", "");
    map.run(3);
    map.scene.send(2, "Deactivate", "");
    map.run(1);
    let stopped = map.body(0).linvel().y / SCALE;
    map.run(10);
    let later = map.body(0).linvel().y / SCALE;
    assert!(
        stopped > speed + 50. && (later - stopped).abs() < 1.,
        "{stopped} {later}"
    );
}

/// Off the middle it turns the object as well; with only the torque flag it does nothing else.
#[test]
fn a_thruster_off_the_middle_turns() {
    let keys = [
        ("classname", "phys_thruster"),
        ("attach1", "load"),
        ("origin", "6 0 100"),
        ("angles", "0 90 0"),
        ("force", "200"),
    ];
    let run = |flags: &'static str| {
        let mut all = keys.to_vec();
        all.push(("spawnflags", flags));
        let mut map = Map::new(&all);
        map.run(20);
        let (speed, spin) = (map.body(0).linvel(), map.body(0).angvel());
        (speed.y / SCALE, spin.z.to_degrees())
    };
    let ((push, turn), (none, only_turn)) = (run("23"), run("21"));
    assert!(push > 30. && turn > 100., "{push} {turn}");
    assert!(
        none.abs() < 1e-3 && (only_turn - turn).abs() < 1.,
        "{none} {only_turn}"
    );
}

#[test]
fn a_torque_turns_by_its_force_in_degrees() {
    let mut map = Map::new(&[
        ("classname", "phys_torque"),
        ("attach1", "load"),
        ("origin", "0 0 100"),
        ("axis", "0 0 120"),
        ("force", "100"),
        ("spawnflags", "1"),
    ]);
    map.run(20);
    let spin = spin(&mut map, Vec3::Z);
    // 100 degrees/s^2 for 0.3 s.
    assert!((spin - 30.).abs() < 2., "{spin}");
}

/// d1_canals_03's floating spools: whatever tips one, it comes back upright, but it may turn
/// around its own axis.
#[test]
fn an_upright_keeper_sets_its_object_up_again() {
    let mut map = Map::new(&[
        ("classname", "phys_keepupright"),
        ("attach1", "load"),
        ("origin", "0 0 100"),
        ("angles", "0 0 0"),
        ("angularlimit", "50"),
    ]);
    map.body(0).set_angvel(Vec3::new(3., 0., 1.), true);
    map.run(60);
    let up = *map.body(0).rotation() * Vec3::Z;
    assert!(up.z > 0.999, "{up}");
    assert!(map.body(0).angvel().z > 0.5);
    map.scene.send(2, "TurnOff", "");
    map.run(2);
    map.body(0).set_angvel(Vec3::X * 3., true);
    map.run(20);
    let up = *map.body(0).rotation() * Vec3::Z;
    assert!(up.z < 0.9, "nothing holds it: {up}");
}

/// d1_canals_06's gear: the sensor tells the map once the gear has turned fast enough for a while.
#[test]
fn a_sensor_tells_when_the_motor_is_fast_enough() {
    let sensor: &[(&str, &str)] = &[
        ("classname", "point_angularvelocitysensor"),
        ("target", "load"),
        ("threshold", "400"),
        ("fireinterval", "0.2"),
        ("OnGreaterThanOrEqualTo", "seen,Enable,,0,1"),
    ];
    let motor = [
        ("classname", "phys_motor"),
        ("attach1", "load"),
        ("origin", "0 0 100"),
        ("axis", "0 0 120"),
        ("speed", "720"),
        ("spinup", "1"),
        ("inertiafactor", "1"),
        ("spawnflags", "4"),
    ];
    let mut map = Map::with(&motor, &[sensor]);
    map.run(60);
    assert!(!map.told());
    map.scene.send(2, "TurnOn", "");
    let mut passed = None;
    for tick in 0..300 {
        map.run(1);
        if passed.is_none() && spin(&mut map, Vec3::Z) > 400. {
            passed = Some(tick);
        }
        if map.told() {
            // Two tenths of a second later, and an output's own tick.
            let after = tick - passed.unwrap();
            assert!((13..=18).contains(&after), "{after} ticks");
            return;
        }
    }
    panic!("never told: {passed:?}");
}
