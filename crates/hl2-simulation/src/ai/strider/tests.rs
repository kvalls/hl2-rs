use super::damage::{self, Hit};
use super::minigun::{self, Minigun, Target};
use super::posture::{Posture, MAX_HEIGHT, MIN_HEIGHT};
use super::walk::{self, Gait, Walk};
use super::{Command, Event, Facts, Strider, THINK};
use crate::player_damage::{DMG_BLAST, DMG_BULLET};
use glam::{Mat4, Vec3};

const DT: f32 = 0.1;

fn someone(entity: usize, player: bool, at: Vec3) -> Target {
    let center = at + Vec3::Z * 36.;
    Target {
        entity,
        player,
        origin: at,
        center,
        aim: center,
        eye: at + Vec3::Z * 64.,
        // He looks back at the strider, which stands at the origin.
        look: -at.normalize_or_zero(),
        right: Vec3::Y,
        clear: true,
    }
}

fn gun_facts(now: f64, enemy: Option<Target>) -> minigun::Facts {
    minigun::Facts {
        now,
        dt: DT,
        mount: Mat4::IDENTITY,
        eye: Vec3::ZERO,
        facing: Vec3::X,
        enemy,
        ordered: None,
    }
}

/// The times of the rounds that `seconds` of thinking fire.
fn rounds(gun: &mut Minigun, enemy: Option<Target>, seconds: f64) -> Vec<(f64, Vec3)> {
    let mut fired = Vec::new();
    let mut roll = || 0.5;
    for think in 0..(seconds / THINK).round() as usize {
        let now = think as f64 * THINK;
        if let Some(at) = gun.think(&gun_facts(now, enemy), &mut roll) {
            fired.push((now, at));
        }
    }
    fired
}

#[test]
fn the_body_moves_to_its_height_without_passing_it_and_stops_there() {
    let mut posture = Posture::default();
    posture.set_ideal(MIN_HEIGHT);
    let (mut lowest, mut fastest) = (posture.height, 0f32);
    for _ in 0..60 {
        let before = posture.height;
        posture.step(DT);
        fastest = fastest.max((before - posture.height) / DT);
        lowest = lowest.min(posture.height);
    }
    assert!((posture.height - MIN_HEIGHT).abs() < 0.1, "{posture:?}");
    assert!(lowest >= MIN_HEIGHT - 1e-3);
    assert!((200.0..=300.).contains(&fastest), "{fastest}");
}

#[test]
fn heights_stay_between_a_crouch_and_full_height() {
    let mut posture = Posture::default();
    posture.set_ideal(20.);
    assert_eq!(posture.ideal(), MIN_HEIGHT);
    assert!(posture.crouched());
    posture.set_ideal(500.);
    assert_eq!(posture.ideal(), MAX_HEIGHT);
    assert!(!posture.crouched());
    assert_eq!(posture.sag(), 10.);
}

#[test]
fn a_burst_is_led_onto_its_target_and_a_second_of_rest_follows() {
    let enemy = someone(7, false, Vec3::new(1000., 0., 0.));
    let mut gun = Minigun::new(0.);
    let fired = rounds(&mut gun, Some(enemy), 6.);
    // The midpoint roll gives a three-second burst, including the round at its end.
    let burst: Vec<_> = fired.iter().filter(|(at, _)| *at < 3.2).collect();
    let times: Vec<_> = burst.iter().map(|round| round.0).collect();
    let expected: Vec<_> = (0..=30).step_by(2).map(|i| f64::from(i) * THINK).collect();
    assert_eq!(times, expected);
    let off = |(_, at): &(f64, Vec3)| at.distance(enemy.aim);
    assert!(off(burst[0]) > 100., "{}", off(burst[0]));
    assert!(burst.windows(2).all(|w| off(w[1]) <= off(w[0]) + 1e-3));
    assert!(off(burst[burst.len() - 1]) < 1e-3);
    let gap = fired.windows(2).map(|w| w[1].0 - w[0].0).fold(0., f64::max);
    assert!((0.9..=1.4).contains(&gap), "{gap}");
}

#[test]
fn a_round_waits_for_its_deadline_and_a_late_think_starts_a_fresh_interval() {
    let enemy = someone(7, false, Vec3::new(1000., 0., 0.));
    let mut gun = Minigun::new(0.);
    let mut fires = |now| {
        gun.think(&gun_facts(now, Some(enemy)), &mut || 0.5)
            .is_some()
    };
    assert!(fires(0.));
    assert!(!fires(0.2_f64.next_down()));
    assert!(fires(0.2));
    // The 0.4 think was missed. One shot at 0.5 defers the next until 0.7.
    assert!(fires(0.5));
    assert!(!fires(0.6));
    assert!(fires(0.7));
}

#[test]
fn no_burst_begins_to_the_side_or_without_a_clear_line() {
    let beside = someone(7, false, Vec3::new(100., 1000., 0.));
    assert!(rounds(&mut Minigun::new(0.), Some(beside), 2.).is_empty());
    let hidden = Target {
        clear: false,
        ..someone(7, false, Vec3::new(1000., 0., 0.))
    };
    assert!(rounds(&mut Minigun::new(0.), Some(hidden), 2.).is_empty());
}

#[test]
fn without_a_target_the_gun_looks_around_inside_its_arc() {
    let mut gun = Minigun::new(0.);
    let mut state = 1u32;
    let mut roll = || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (state >> 16) as f32 / 65536.
    };
    let (mut low, mut high) = (0f32, 0f32);
    for think in 0..200 {
        let facts = gun_facts(f64::from(think) * THINK, None);
        assert_eq!(gun.think(&facts, &mut roll), None);
        let (yaw, pitch) = gun.aim();
        assert!(yaw.abs() <= 90. && pitch.abs() <= 45.);
        (low, high) = (low.min(yaw), high.max(yaw));
    }
    assert!(low < -20. && high > 20., "{low} {high}");
}

#[test]
fn a_map_can_order_a_target_for_a_time_and_the_gun_then_returns_to_its_enemy() {
    let mut roll = || 0.5;
    let mark = someone(9, false, Vec3::new(800., 0., 0.));
    let mut gun = Minigun::new(0.);
    gun.shoot_at(&mark, 1., 0., &mut roll);
    assert_eq!(gun.order(), Some(9));
    let mut fired = 0;
    for think in 0..13 {
        let facts = minigun::Facts {
            ordered: Some(mark),
            ..gun_facts(f64::from(think) * THINK, None)
        };
        if let Some(at) = gun.think(&facts, &mut roll) {
            assert_eq!(at, mark.origin);
            fired += 1;
        }
    }
    assert_eq!(fired, 6);
    assert_eq!((gun.order(), gun.shooting), (None, false));
}

#[test]
fn a_lost_order_does_not_leak_to_another_target_or_reset_a_hold() {
    let mut roll = || 0.5;
    let first = someone(9, false, Vec3::X * 800.);
    let other = someone(10, false, Vec3::X * 600.);
    let mut gun = Minigun::new(0.);
    gun.shoot_at(&first, 1., 0., &mut roll);
    let stale = minigun::Facts {
        ordered: Some(other),
        ..gun_facts(0., None)
    };
    assert_eq!(gun.think(&stale, &mut roll), None);
    assert_eq!((gun.order(), gun.shooting), (None, false));

    gun.shoot_at(&first, 1., 2., &mut roll);
    gun.hold(2.1, 3., &mut roll);
    assert_eq!(gun.think(&gun_facts(2.2, None), &mut roll), None);
    assert_eq!(gun.target(), None);
    assert_eq!(gun.think(&gun_facts(4., Some(other)), &mut roll), None);
    assert_eq!(gun.target(), Some(other.entity));
    assert!(!gun.shooting);
}

#[test]
fn it_gives_a_lone_player_a_break_after_three_rounds_on_him() {
    let mut strider = Strider::new(0.);
    let player = someone(usize::MAX, true, Vec3::new(1000., 0., 0.));
    let mut roll = || 0.5;
    let (mut most, mut held) = (0, false);
    for think in 0..40 {
        let facts = Facts {
            gun: gun_facts(f64::from(think) * THINK, Some(player)),
            finished: true,
            scripted: false,
        };
        strider.think(&facts, &mut roll);
        held |= most >= 3 && strider.gun.on_target == 0;
        most = most.max(strider.gun.on_target);
    }
    assert_eq!((most, held), (3, true));
}

#[test]
fn a_script_keeps_the_pose_and_defers_autonomous_fire() {
    let mut strider = Strider::new(0.);
    let target = someone(7, false, Vec3::new(1000., 0., 0.));
    let mut tick = |now, scripted| {
        let facts = Facts {
            gun: gun_facts(now, Some(target)),
            finished: true,
            scripted,
        };
        strider.think(&facts, &mut || 0.5)
    };
    let during = tick(0., true);
    assert!(!during
        .iter()
        .any(|c| matches!(c, Command::Play(_) | Command::Shoot(_))));
    let after = tick(THINK, false);
    assert!(after.contains(&Command::Play("ACT_IDLE")));
    assert!(after.iter().any(|c| matches!(c, Command::Shoot(_))));
}

#[test]
fn rockets_kill_it_by_their_number_and_not_by_their_damage() {
    let skill = |_: &str, default: f32| default;
    let body = (Vec3::ZERO, Vec3::splat(20.));
    let hit = |damage, by_player, at| Hit {
        kind: DMG_BLAST,
        damage,
        at,
        by_player,
    };
    let near = Vec3::new(100., 0., 0.);
    let taken = |hit: Hit, flags, level| damage::blast(&hit, body, flags, level, &skill);
    assert_eq!(taken(hit(200., true, near), 0, 1), 100.);
    assert_eq!(taken(hit(200., true, near), 0, 2), 71.);
    assert_eq!(taken(hit(1000., true, near), 0, 3), 71.);
    assert_eq!((damage::HEALTH / 71.).ceil(), 5.);
    assert_eq!(taken(hit(200., false, near), 0, 2), 20.);
    assert_eq!(taken(hit(200., false, near), 0x20000, 2), 1.);
    // Too weak, too far, or no blast.
    assert_eq!(taken(hit(50., true, near), 0, 2), 0.);
    // Measure the 200-unit limit from the hull's surface, not its center.
    assert_eq!(taken(hit(200., true, Vec3::X * 219.), 0, 2), 71.);
    assert_eq!(taken(hit(200., true, Vec3::X * 220.), 0, 2), 0.);
    let bullet = Hit {
        kind: DMG_BULLET,
        ..hit(200., true, near)
    };
    assert_eq!(taken(bullet, 0, 2), 0.);
}

#[test]
fn balls_smoke_and_half_health() {
    assert_eq!(damage::ball(true, 1.), 25.);
    assert_eq!(damage::ball(false, 1.), 167.);
    assert!(!damage::smokes(176., 350.) && damage::smokes(175., 350.));
    assert!(!damage::half_health(251.) && damage::half_health(250.));
}

#[test]
fn it_picks_up_speed_over_a_second_turns_slowly_and_stops_at_the_last_corner() {
    let walk = Walk {
        corner: 3,
        goal: Vec3::new(1000., 0., 490.),
        goes_on: false,
    };
    let (mut gait, mut at, mut yaw) = (Gait::default(), Vec3::Z * 490., 90.);
    let free = (200., f32::INFINITY);
    let (next, turned, there) = walk::step(&walk, &mut gait, (at, yaw), free, 0.015);
    assert!(gait.speed < 4. && !there);
    assert!((turned - 88.5).abs() < 1e-3, "{turned}");
    (at, yaw) = (next, turned);
    let mut fastest = 0f32;
    let mut arrived = false;
    for _ in 0..1000 {
        (at, yaw, arrived) = walk::step(&walk, &mut gait, (at, yaw), free, 0.015);
        fastest = fastest.max(gait.speed);
        if arrived {
            break;
        }
    }
    assert!(arrived && (at.x - 1000.).abs() <= 10., "{at}");
    assert!((fastest - 200.).abs() < 1e-3 && yaw.abs() < 1e-3);
    assert_eq!(gait.speed, 0.);
}

/// The first time it stands for a second, later until its next look, every four seconds.
#[test]
fn somebody_in_its_way_holds_it_up_until_it_looks_for_its_way_again() {
    let (mut halt, free) = (walk::Halt::default(), f32::INFINITY);
    assert!(halt.walks(0., free) && halt.walks(1., 5.));
    assert!(!halt.walks(1.1, 0.) && !halt.walks(2., free));
    assert!(halt.walks(2.2, free));
    assert!(!halt.walks(3., 0.) && !halt.walks(6., free));
    assert!(halt.walks(6.3, free) && halt.walks(20., free));
}

#[test]
fn cancelling_a_path_drops_its_momentum_and_blocked_retry() {
    let mut actor = Strider::new(0.);
    actor.walk = Some(Walk {
        corner: 1,
        goal: Vec3::X * 100.,
        goes_on: false,
    });
    actor.gait.speed = 80.;
    assert!(actor.input("cleartargetpath", "", 0., &mut || 0.5));
    assert_eq!(actor.walk, None);
    assert_eq!(actor.gait, Gait::default());

    assert!(!actor.halt.walks(1., 0.));
    actor.path = Some("next".into());
    assert!(actor.input("cleartargetpath", "", 1., &mut || 0.5));
    assert_eq!(actor.path, None);
    assert_eq!(actor.halt, walk::Halt::default());
}

#[test]
fn a_crouch_plays_its_animation_then_keeps_the_body_down_until_told_to_stand() {
    let mut strider = Strider::new(0.);
    let mut roll = || 0.5;
    assert!(strider.input("crouch", "", 0., &mut roll));
    let mut think = |strider: &mut Strider, now, finished| {
        let facts = Facts {
            gun: gun_facts(now, None),
            finished,
            scripted: false,
        };
        strider.think(&facts, &mut roll)
    };
    let orders = think(&mut strider, 0., false);
    assert!(orders.contains(&Command::Play("ACT_CROUCH")));
    assert!(think(&mut strider, 0.1, false).is_empty());
    think(&mut strider, 0.2, true);
    assert_eq!(strider.posture.height, MIN_HEIGHT);
    assert!(strider.posture.locked);
    assert!(strider.input("stand", "", 0.3, &mut || 0.5));
    let orders = think(&mut strider, 0.3, false);
    assert!(orders.contains(&Command::Play("ACT_STAND")));
    assert!(!strider.posture.locked);
}

#[test]
fn studio_events_name_the_foot() {
    assert_eq!(Event::new(1), Some(Event::Footstep(0)));
    assert_eq!(Event::new(5), Some(Event::Footstep(1)));
    assert_eq!(Event::new(9), Some(Event::Footstep(2)));
    assert_eq!(Event::new(12), Some(Event::Whoosh(1)));
    assert_eq!(Event::new(23), Some(Event::Creak(2)));
    assert_eq!(Event::new(100), None);
}
