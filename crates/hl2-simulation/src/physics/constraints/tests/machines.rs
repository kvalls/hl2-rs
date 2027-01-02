//! Pulleys: two loads on ropes that belong together.

use super::*;

/// "load" hangs at 0 0 100 under a wheel at 200, "other" at 40 0 100 under its own.
fn pulley(more: &[(&'static str, &'static str)]) -> Map {
    let mut keys = vec![
        ("classname", "phys_pulleyconstraint"),
        ("attach1", "load"),
        ("attach2", "other"),
        ("origin", "0 0 200"),
        ("position2", "40 0 200"),
        ("gearratio", "1"),
    ];
    keys.retain(|(key, _)| more.iter().all(|(own, _)| own != key));
    keys.extend_from_slice(more);
    let map = Map::new(&keys);
    assert_eq!(map.physics.constraint_errors, Vec::<String>::new());
    map
}

/// d1_canals_08's baskets: equal loads hang still, a push moves one down as far as the other goes
/// up, and Break drops both.
#[test]
fn equal_loads_balance_and_move_against_each_other() {
    let mut map = pulley(&[]);
    map.run(200);
    for id in [0, 1] {
        assert!((map.at(id).z - 100.).abs() < 0.5, "{}", map.at(id));
    }
    map.body(0).set_linvel(Vec3::Z * -0.5, true);
    map.run(60);
    let (down, up) = (100. - map.at(0).z, map.at(1).z - 100.);
    assert!(down > 3., "{down}");
    assert!((down - up).abs() < 0.5, "{down} {up}");
    map.scene.send(2, "Break", "");
    map.run(60);
    assert!(map.at(0).z < 50. && map.at(1).z < 50. && map.told());
}

/// With a gear ratio of 3 the second rope pulls three times as hard and moves a third as far.
#[test]
fn a_gear_ratio_trades_force_for_way() {
    let mut map = pulley(&[("gearratio", "3")]);
    map.run(30);
    let (up, down) = (map.at(0).z - 100., 100. - map.at(1).z);
    assert!(
        up < -3.,
        "the first load is too heavy for the second's rope: {up}"
    );
    assert!((up + -3. * down).abs() < 1., "{up} {down}");
}

/// What else holds one side (a slide's end, a hinge, the floor) holds the other through the ropes.
#[test]
fn a_blocked_side_holds_the_other() {
    let slide: &[(&str, &str)] = &[
        ("classname", "phys_slideconstraint"),
        ("attach2", "other"),
        ("origin", "40 0 100"),
        ("slideaxis", "40 0 60"),
        // SF_SLIDE_LIMIT_ENDS.
        ("spawnflags", "2"),
    ];
    let keys = [
        ("classname", "phys_pulleyconstraint"),
        ("attach1", "load"),
        ("attach2", "other"),
        ("origin", "0 0 200"),
        ("position2", "40 0 200"),
        ("gearratio", "0.2"),
    ];
    // The other side is lifted with a fifth of the load's weight only, so that it runs down to
    // the slide's end, and the ropes stop the load there.
    let mut map = Map::with(&keys, &[slide]);
    map.run(400);
    let (load, other) = (map.at(0).z, map.at(1).z);
    assert!(
        (other - 60.).abs() < 1.5 || (other - 100.).abs() < 1.5,
        "{other}"
    );
    let ropes = (200. - load) + 0.2 * (200. - other);
    assert!((ropes - 120.).abs() < 2., "{ropes}");
    let before = map.at(0);
    map.run(200);
    assert!(map.at(0).distance(before) < 0.5, "it hangs still");
}

/// d1_canals_06's crate hangs on an info_constraint_anchor of its own: the rope is tied there.
#[test]
fn a_rope_is_tied_to_the_anchor() {
    let anchor: &[(&str, &str)] = &[
        ("classname", "info_constraint_anchor"),
        ("targetname", "hook"),
        ("parentname", "load"),
        ("origin", "0 0 120"),
    ];
    let keys = [
        ("classname", "phys_pulleyconstraint"),
        ("attach1", "hook"),
        ("attach2", "other"),
        ("origin", "0 0 200"),
        ("position2", "40 0 200"),
        ("gearratio", "1"),
    ];
    let mut map = Map::with(&keys, &[anchor]);
    map.run(100);
    assert!((map.at(0).z - 100.).abs() < 0.5, "{}", map.at(0));
    // Tied above its middle it swings back; tied at the middle it would turn on.
    map.body(0).set_angvel(Vec3::X * 2., true);
    let mut most = 0f32;
    for _ in 0..100 {
        map.run(1);
        let up = *map.body(0).rotation() * Vec3::Z;
        most = most.max(up.angle_between(Vec3::Z).to_degrees());
    }
    assert!((1. ..30.).contains(&most), "{most}");
}

/// What lands in both loads at once slows them down as if something held them. The ropes must not
/// pull harder for it: d1_canals_08's baskets flew up at 600 units/s as they caught their cans.
#[test]
fn what_lands_on_both_loads_does_not_make_the_ropes_jerk() {
    let mut map = pulley(&[]);
    map.run(20);
    for _ in 0..8 {
        for id in [0, 1] {
            let body = map.body(id);
            body.set_linvel(body.linvel() - Vec3::Z * 0.3, true);
        }
        map.run(1);
    }
    let mut fastest = 0f32;
    for _ in 0..40 {
        map.run(1);
        for id in [0, 1] {
            fastest = fastest.max(map.body(id).linvel().length());
        }
    }
    assert!(fastest < 1.5, "{fastest}");
}
