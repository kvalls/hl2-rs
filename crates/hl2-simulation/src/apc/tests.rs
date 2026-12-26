use super::missile::{lead, Guidance, Laser, Mark, Steering};
use super::*;
use crate::player_damage::DMG_BULLET;

const LIMITS: GunLimits = GunLimits {
    yaw: Reach {
        low: 60.,
        high: 120.,
    },
    pitch: Reach {
        low: -30.,
        high: 10.,
    },
};

/// An enemy `distance` ahead of an APC at the origin that faces +Y.
fn facts(now: f64, distance: f32) -> Facts {
    Facts {
        now,
        forward: Vec3::Y,
        gun_base: Mat4::from_translation(Vec3::Z * 100.),
        muzzle: Vec3::new(40., 0., 0.),
        limits: LIMITS,
        enemy: Some((distance, Vec3::new(0., distance, 100.))),
        visible: true,
        remembered: true,
        carried: false,
    }
}

/// The driver's thinks for `seconds`: when it fired a round and when a rocket.
fn watch(driver: &mut Driver, distance: f32, seconds: f64) -> (Vec<f64>, Vec<f64>) {
    let mut apc = Apc::new(750., Arc::default());
    let (mut rounds, mut rockets) = (Vec::new(), Vec::new());
    let mut now = 10.;
    while now < 10. + seconds {
        let mut out = Vec::new();
        driver.think(&mut apc, &facts(now, distance), &mut || 0., &mut out);
        rounds.extend(out.contains(&Order::Round).then_some(now - 10.));
        let rocket = out.iter().any(|o| matches!(o, Order::Rocket(_)));
        rockets.extend(rocket.then_some(now - 10.));
        now += THINK;
    }
    (rounds, rockets)
}

fn hit(amount: f32, kind: u32, attacker: Attacker) -> Hit {
    Hit {
        amount,
        kind,
        at: Vec3::X,
        attacker,
    }
}

#[test]
fn the_gun_fires_bursts_of_ten_and_rests_two_seconds() {
    let (rounds, rockets) = watch(&mut Driver::new(0), 800., 6.);
    assert!(rockets.is_empty(), "rockets need 1250 units");
    assert!(
        (rounds[9] - rounds[0] - 9. * THINK).abs() < 1e-6,
        "{rounds:?}"
    );
    let pause = rounds[10] - rounds[9];
    assert!(
        (BURST_PAUSE..BURST_PAUSE + THINK).contains(&pause),
        "{pause}"
    );
}

#[test]
fn rockets_leave_in_fives_and_only_between_1250_and_5500_units() {
    let (rounds, rockets) = watch(&mut Driver::new(0), 3000., 12.);
    assert!(rounds.is_empty(), "the gun reaches 1250 units");
    let gaps: Vec<f64> = rockets.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(
        gaps[..4].iter().all(|g| (1.5..1.61).contains(g)),
        "{gaps:?}"
    );
    assert!((3.0..3.11).contains(&gaps[4]), "{gaps:?}");
    assert_eq!(watch(&mut Driver::new(0), 5600., 5.), (vec![], vec![]));
}

#[test]
fn the_drivers_flags_and_input_keep_its_weapons_silent() {
    let silent = (vec![], vec![]);
    assert_eq!(watch(&mut Driver::new(NO_ROCKETS), 3000., 5.), silent);
    assert_eq!(watch(&mut Driver::new(NO_GUN), 800., 5.), silent);
    let mut driver = Driver::new(0);
    driver.holds_fire = true;
    assert_eq!(watch(&mut driver, 3000., 5.), silent);
}

#[test]
fn it_shoots_four_seconds_longer_at_a_player_it_lost() {
    let mut driver = Driver::new(0);
    let mut seen = facts(10., 3000.);
    assert!(driver.sees(&seen));
    seen.visible = false;
    seen.now = 13.9;
    assert!(driver.sees(&seen));
    seen.now = 14.1;
    assert!(!driver.sees(&seen));
    seen.now = 10.5;
    seen.remembered = false;
    assert!(!driver.sees(&seen), "other enemies are forgotten at once");
}

/// The muzzle sits 5 above the pivot: its line still meets the target. To the side the game adds
/// the angle where it should take it away, but there the model's muzzle is only 0.1 off.
#[test]
fn the_barrel_above_its_pivot_points_at_the_target() {
    let base = Mat4::from_translation(Vec3::new(5., 6., 7.));
    let muzzle = Vec3::new(52.7, 0.1, 5.);
    let target = Vec3::new(305., 206., -93.);
    let aim = GunAim::at(base, muzzle, target).unwrap();
    let (yaw, pitch) = (aim.yaw.to_radians(), aim.pitch.to_radians());
    let turn = glam::Quat::from_rotation_z(yaw) * glam::Quat::from_rotation_y(pitch);
    let start = Vec3::new(5., 6., 7.) + turn * muzzle;
    let miss = (target - start).cross(turn * Vec3::X).length();
    // The two joints are solved apart, which is off by little at a steep pitch.
    assert!(miss < 6., "{miss}");
    assert_eq!(GunAim::at(base, muzzle, Vec3::new(10., 6., 7.)), None);
}

#[test]
fn the_gun_waits_for_whom_it_cannot_turn_to() {
    let (_, reached) = GunAim {
        yaw: 90.,
        pitch: 5.,
    }
    .within(&LIMITS);
    assert!(reached);
    let (aim, reached) = GunAim {
        yaw: 150.,
        pitch: 5.,
    }
    .within(&LIMITS);
    assert_eq!((aim.yaw, reached), (120., false));
    let mut apc = Apc::new(750., Arc::default());
    let mut driver = Driver::new(0);
    let mut beside = facts(10., 800.);
    beside.enemy = Some((800., Vec3::new(800., 0., 100.)));
    let mut out = Vec::new();
    for _ in 0..5 {
        driver.think(&mut apc, &beside, &mut || 0., &mut out);
        beside.now += THINK;
    }
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn only_blasts_and_the_airboats_gun_hurt_it() {
    let mut apc = Apc::new(750., Arc::default());
    let mut out = Vec::new();
    apc.hurt(&hit(100., DMG_BULLET, Attacker::Player), 1., &mut out);
    let told = [
        Order::Output("OnDamaged", Attacker::Player),
        Order::Output("OnDamagedByPlayer", Attacker::Player),
    ];
    assert_eq!((out.as_slice(), apc.health), (told.as_slice(), 750.));
    out.clear();
    apc.hurt(&hit(100.5, DMG_BLAST, Attacker::None), 1., &mut out);
    assert_eq!(apc.health, 649.);
    apc.hurt(&hit(100., DMG_AIRBOAT, Attacker::None), 1., &mut out);
    assert_eq!(apc.health, 549.);
    let chunks = out.iter().filter(|o| matches!(o, Order::Chunk(_))).count();
    assert_eq!(
        chunks, 2,
        "750 to 649 leaves the full quarter, 549 the third"
    );
}

/// Four rockets fly off the burning car, then its parts take its place; without a driver
/// (nobody thinks for it) it only burns.
#[test]
fn a_destroyed_apc_fires_its_last_rockets_and_falls_apart() {
    let mut apc = Apc::new(750., Arc::default());
    let mut driver = Driver::new(0);
    let mut out = Vec::new();
    apc.destroy(10., &mut out);
    assert_eq!(apc.life, Life::Dying);
    assert!(out.contains(&Order::Output("OnDeath", Attacker::None)));
    assert!(out.contains(&Order::BlowUp));
    out.clear();
    apc.destroy(10., &mut out);
    assert!(out.is_empty(), "it dies once");
    let mut now = 10.;
    let mut roll = 0.05;
    while apc.life == Life::Dying && now < 13. {
        let mut rolls = || {
            roll = (roll * 7.31 + 0.137_f32).fract();
            roll
        };
        driver.think(&mut apc, &facts(now, 800.), &mut rolls, &mut out);
        now += THINK;
    }
    let rockets: Vec<_> = (out.iter())
        .filter_map(|o| match o {
            Order::Rocket(launch) => Some(launch),
            _ => None,
        })
        .collect();
    assert_eq!(rockets.len(), 4);
    for launch in rockets {
        assert!(launch.velocity.z >= 0. && launch.plan != Plan::Homes);
        assert!((599. ..=1001.).contains(&launch.velocity.length()));
    }
    assert_eq!(out.last(), Some(&Order::Wreck));
}

fn mark(at: Vec3, velocity: Vec3) -> Mark {
    Mark {
        body: at,
        center: at,
        velocity,
        bullseye: false,
    }
}

fn launch(plan: Plan, hints: &[Hint]) -> Launch {
    Launch {
        velocity: Vec3::new(0.7, 0., 0.7).normalize() * ROCKET_SPEED,
        plan,
        target: None,
        hints: hints.into(),
    }
}

/// Flies a rocket from the origin until it is within 60 of `mark` or 8 s passed.
fn fly(rocket: &Launch, mark: Mark, other: Option<Mark>) -> Option<f64> {
    let mut guide = Guidance::new(rocket, 0.);
    let (mut at, mut velocity) = (Vec3::ZERO, rocket.velocity);
    let laser = Laser {
        mark,
        shooter: Vec3::ZERO,
    };
    let goal = other.unwrap_or(mark).center;
    let dt = 0.015;
    for tick in 0..534 {
        let now = f64::from(tick) * 0.015;
        let steps = guide.steer(
            (at, velocity),
            Some(&laser),
            &|_| other,
            now,
            dt,
            &mut || 0.5,
        );
        match steps {
            Steering::Turn(next) => velocity = next,
            Steering::Explode => return None,
            Steering::Keep => {}
        }
        at += velocity * dt;
        if at.distance(goal) < 60. {
            return Some(now);
        }
    }
    None
}

#[test]
fn a_rocket_rises_and_comes_down_on_a_standing_target() {
    let arrived = fly(
        &launch(Plan::Homes, &[]),
        mark(Vec3::Y * 3000., Vec3::ZERO),
        None,
    );
    assert!(arrived.is_some_and(|t| t > 3.), "{arrived:?}");
    let ahead = lead(
        Vec3::ZERO,
        800.,
        &mark(Vec3::Y * 800., Vec3::new(300., 0., 90.)),
    );
    assert!(
        (ahead.length() / 800. - ahead.x / 300.).abs() < 1e-3,
        "{ahead}"
    );
    assert_eq!(ahead.y, 800., "level: a jump does not count");
}

/// d1_canals_07's hints: the car shooter's rockets go for a bullseye when the player is about to
/// cross the box.
#[test]
fn a_hint_sends_the_rocket_to_its_target() {
    let hint = Hint {
        mins: Vec3::new(-400., 2700., -200.),
        maxs: Vec3::new(400., 3300., 200.),
        target: 7,
    };
    let bullseye = Mark {
        bullseye: true,
        ..mark(Vec3::new(300., 3000., 0.), Vec3::ZERO)
    };
    let rocket = launch(Plan::Homes, &[hint]);
    let runs = mark(Vec3::new(-1700., 3000., 0.), Vec3::X * 450.);
    let mut guide = Guidance::new(&rocket, 0.);
    let laser = Laser {
        mark: runs,
        shooter: Vec3::ZERO,
    };
    let turn = |guide: &mut Guidance| {
        let from = (Vec3::new(0., 1200., 300.), Vec3::Y * ROCKET_SPEED);
        guide.steer(
            from,
            Some(&laser),
            &|_| Some(bullseye),
            1.,
            0.015,
            &mut || 0.5,
        )
    };
    turn(&mut guide);
    assert_eq!(guide.target, None, "too far beside the enemy");
    let near = mark(Vec3::new(-600., 3000., 0.), Vec3::X * 300.);
    let laser = Laser {
        mark: near,
        shooter: Vec3::ZERO,
    };
    let from = (Vec3::new(0., 1200., 300.), Vec3::Y * ROCKET_SPEED);
    guide.steer(
        from,
        Some(&laser),
        &|_| Some(bullseye),
        1.,
        0.015,
        &mut || 0.5,
    );
    assert_eq!(guide.target, Some(7));
}

#[test]
fn the_airboats_gun_sends_a_rocket_spinning_and_bullets_do_not() {
    let mut guide = Guidance::new(&launch(Plan::Homes, &[]), 0.);
    assert!(!guide.hurt(500., DMG_BULLET, 1.));
    assert!(!guide.hurt(20., DMG_AIRBOAT, 1.));
    assert!(guide.hurt(5., DMG_AIRBOAT, 1.), "25 of its 100");
    assert!(guide.spins() && !guide.hurt(5., DMG_AIRBOAT, 1.));
    let state = (Vec3::ZERO, Vec3::X * 800.);
    let Steering::Turn(next) = guide.steer(state, None, &|_| None, 1., 0.015, &mut || 1.) else {
        panic!("it lurches at once");
    };
    assert!(
        (next.length() - 1000.).abs() < 0.1 && next.y > 300.,
        "{next}"
    );
    let end = guide.steer(state, None, &|_| None, 2.6, 0.015, &mut || 0.5);
    assert_eq!(end, Steering::Explode);
}

#[test]
fn a_rocket_without_a_laser_flies_straight_on() {
    let mut guide = Guidance::new(&launch(Plan::Homes, &[]), 0.);
    let state = (Vec3::ZERO, Vec3::X * 700.);
    let mut steer = |now| guide.steer(state, None, &|_| None, now, 0.015, &mut || 0.5);
    assert_eq!(steer(0.2), Steering::Keep);
    assert_eq!(steer(0.3), Steering::Turn(Vec3::X * 800.));
    assert_eq!(steer(0.5), Steering::Keep);
}
