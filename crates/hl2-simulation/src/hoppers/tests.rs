use super::{
    hop_speed, is_hopper, Command, Facts, Hand, Hopper, Nearest, Phase, Rest, Touch, BLUE, GREEN,
    HOOK_RANGE, RED, YELLOW,
};
use glam::Vec3;
use modkit_core::Entity;

fn mine(keys: &[(&str, &str)]) -> Hopper {
    let mut properties = vec![("classname".to_string(), "combine_mine".to_string())];
    properties.extend(keys.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    Hopper::new(&Entity { properties }, 3, 0.)
}
fn facts(now: f64) -> Facts {
    Facts {
        now,
        carried: false,
        asleep: true,
        up: Vec3::Z,
        mass: 30.,
        rest: Some(Rest {
            mass: None,
            breakable: false,
        }),
        avoid: None,
        near_player: true,
        nearest: None,
        hop_velocity: None,
        headroom: Some(500.),
        gravity: 600.,
    }
}
fn at(distance: f32, friend: bool) -> Option<Nearest> {
    Some(Nearest {
        id: 8,
        distance,
        friend,
    })
}
fn think(m: &mut Hopper, f: Facts) -> Vec<Command> {
    let mut out = Vec::new();
    assert!(m.due(f.now), "nothing due at {}", f.now);
    m.think(&f, &mut out);
    out
}
fn armed() -> Hopper {
    let mut m = mine(&[]);
    think(&mut m, facts(0.1));
    assert_eq!(m.phase, Phase::Armed);
    m
}
fn sounds(out: &[Command]) -> Vec<&'static str> {
    let named = out.iter().filter_map(|c| match c {
        Command::Sound(name) => Some(*name),
        _ => None,
    });
    named.collect()
}

#[test]
fn it_grips_the_ground_once_it_lies_still() {
    let mut m = mine(&[]);
    assert_eq!((m.phase, m.hooks), (Phase::Deploy, HOOK_RANGE));
    assert_eq!(m.light, Some(BLUE));
    let awake = Facts {
        asleep: false,
        ..facts(0.1)
    };
    assert!(think(&mut m, awake).is_empty());
    let out = think(&mut m, facts(0.1 + 0.05));
    assert_eq!(sounds(&out), ["NPC_CombineMine.CloseHooks"]);
    assert!(out.contains(&Command::Grip) && m.gripping);
    assert_eq!((m.phase, m.hooks, m.light), (Phase::Armed, 0., None));
}
#[test]
fn lock_silently_is_for_the_first_time_only() {
    let mut m = mine(&[("LockSilently", "1")]);
    assert!(sounds(&think(&mut m, facts(0.1))).is_empty());
    m.enter(Phase::Deploy, 1., &mut Vec::new());
    let again = think(&mut m, facts(1.1));
    assert_eq!(sounds(&again), ["NPC_CombineMine.CloseHooks"]);
}
#[test]
fn a_disarmed_one_sleeps_until_a_hand_takes_it() {
    let mut m = mine(&[("StartDisarmed", "1")]);
    assert_eq!((m.phase, m.light), (Phase::Dormant, None));
    assert!(!m.due(100.));
    m.handle(Hand::Pickup, 5., &mut Vec::new());
    assert_eq!(m.phase, Phase::Deploy);
    m.handle(Hand::Drop, 6., &mut Vec::new());
    assert!(m.placed_by_player);
    think(&mut m, facts(6.1));
    assert_eq!(m.phase, Phase::Armed);
}
#[test]
fn upside_down_it_flips_and_gives_up_after_six_tries() {
    let mut m = mine(&[]);
    let over = |now| Facts {
        up: -Vec3::Z,
        ..facts(now)
    };
    let mut now = 0.1;
    for _ in 0..6 {
        let out = think(&mut m, over(now));
        now += 0.05;
        assert_eq!(sounds(&out), ["NPC_CombineMine.FlipOver"]);
        assert!(out.contains(&Command::Push {
            force: Vec3::Z * 2500.,
            torque: Vec3::X * 60.,
        }));
    }
    assert!(think(&mut m, over(1.)).is_empty());
    assert!(!m.due(100.), "it tries no more");
}
#[test]
fn it_jumps_off_light_bodies_and_away_from_other_mines() {
    let mut m = mine(&[]);
    let on_crate = Facts {
        rest: Some(Rest {
            mass: Some(40.),
            breakable: false,
        }),
        ..facts(0.1)
    };
    let out = think(&mut m, on_crate);
    assert!(matches!(out[1], Command::Push { force, .. } if force.z == 2500.));
    let beside = Facts {
        avoid: Some((Vec3::new(10., 0., 7.), 60.)),
        ..facts(0.2)
    };
    let out = think(&mut m, beside);
    let expected = Vec3::new(60. * 30., 0., 200. * 30.);
    assert!(matches!(out[1], Command::Push { force, .. } if force.distance(expected) < 0.01));
    assert_eq!(m.phase, Phase::Deploy);
}
#[test]
fn a_foe_wakes_it_and_a_close_one_makes_it_hop() {
    let mut m = armed();
    let mut near = facts(0.2);
    near.nearest = at(240., false);
    let out = think(&mut m, near);
    assert!(m.awake && m.light == Some(RED));
    assert_eq!(sounds(&out), ["NPC_CombineMine.TurnOn"]);
    let mut close = facts(0.2 + 0.1);
    close.nearest = at(99., false);
    let out = think(&mut m, close);
    assert_eq!(m.phase, Phase::Triggered);
    assert!(out.contains(&Command::Danger) && out.contains(&Command::Release));
    // The nudge now, the hop half a second later.
    assert!(!m.due(0.79) && m.due(0.81));
    let mut hop = facts(0.81);
    hop.headroom = Some(500.);
    let out = think(&mut m, hop);
    // The 24 unit body leaves 176 units to climb under gravity 600.
    let Command::Push { force, .. } = out[0] else {
        panic!("{out:?}");
    };
    assert!((force.z / 30. - 459.6).abs() < 0.5, "{force}");
    assert_eq!(sounds(&out), ["NPC_CombineMine.Hop"]);
}
#[test]
fn a_friend_lights_it_green_and_never_sets_it_off() {
    let mut m = armed();
    let mut near = facts(0.2);
    near.nearest = at(50., true);
    let out = think(&mut m, near);
    assert_eq!((m.light, m.phase), (Some(GREEN), Phase::Armed));
    assert!(sounds(&out).is_empty(), "no warning for a friend");
    let mut gone = facts(0.2 + 0.1);
    gone.nearest = at(246., true);
    think(&mut m, gone);
    assert!(!m.awake && m.light.is_none());
}
#[test]
fn a_low_ceiling_shortens_the_hop() {
    assert!((hop_speed(176., 600.) - 459.56).abs() < 0.1);
    let mut m = armed();
    m.enter(Phase::Triggered, 1., &mut Vec::new());
    let mut low = facts(1.5);
    low.headroom = Some(74.);
    let out = think(&mut m, low);
    let Command::Push { force, .. } = out[0] else {
        panic!("{out:?}");
    };
    assert!((force.z / 30. - hop_speed(50., 600.)).abs() < 0.1);
}
#[test]
fn the_gun_pries_it_off_after_a_second() {
    let mut m = armed();
    let mut out = Vec::new();
    m.handle(Hand::Pickup, 1., &mut out);
    assert_eq!(m.light, Some(YELLOW));
    assert!(out.contains(&Command::Strain) && out.contains(&Command::MoveAway));
    assert!(!think(&mut m, facts(1.9)).contains(&Command::PulledUp));
    let out = think(&mut m, facts(2.));
    assert!(out.contains(&Command::PulledUp));
    assert_eq!((m.phase, m.gripping), (Phase::Captive, false));
    // After release it deploys again on the player's side.
    m.handle(Hand::Drop, 3., &mut Vec::new());
    assert!(m.phase == Phase::Deploy && m.placed_by_player);
}
#[test]
fn let_go_too_early_it_keeps_its_grip_and_its_side() {
    let mut m = armed();
    m.handle(Hand::Pickup, 1., &mut Vec::new());
    m.handle(Hand::Drop, 1.5, &mut Vec::new());
    assert_eq!((m.phase, m.gripping), (Phase::Armed, true));
    assert!(!m.placed_by_player && m.light.is_none());
    think(&mut m, facts(3.));
    assert_eq!(m.phase, Phase::Armed);
}
#[test]
fn thrown_it_blows_up_at_the_first_touch_and_the_blast_is_the_players() {
    let mut m = armed();
    m.handle(Hand::Pickup, 1., &mut Vec::new());
    think(&mut m, facts(2.));
    m.handle(Hand::Launch, 2.5, &mut Vec::new());
    assert_eq!((m.phase, m.light), (Phase::Launched, Some(RED)));
    assert!(m.touched(Touch::Solid, 2.6));
    assert!(m.thrown_by_player(3.));
    assert!(!m.thrown_by_player(3.0_f64.next_up()));
    assert!(!m.touched(Touch::Trigger, 2.6));
}
#[test]
fn only_a_body_sets_it_off_before_it_is_in_the_air() {
    let mut m = armed();
    m.enter(Phase::Triggered, 1., &mut Vec::new());
    assert!(!m.touched(Touch::Solid, 2.0_f64.next_down()));
    assert!(m.touched(Touch::Character, 1.1));
    assert!(m.touched(Touch::Solid, 2.));
}
#[test]
fn disarm_reaches_only_an_armed_mine_that_is_not_the_players() {
    let mut m = armed();
    m.disarm(1., &mut Vec::new());
    assert_eq!((m.phase, m.gripping), (Phase::Dormant, false));
    let mut own = armed();
    own.placed_by_player = true;
    own.disarm(1., &mut Vec::new());
    assert_eq!(own.phase, Phase::Armed);
}
#[test]
fn a_punt_leaves_a_gripping_one_alone_and_makes_a_loose_one_the_players() {
    let mut m = armed();
    m.handle(Hand::Punt, 1., &mut Vec::new());
    assert!(m.phase == Phase::Armed && !m.placed_by_player);
    let mut loose = mine(&[("StartDisarmed", "1")]);
    loose.handle(Hand::Punt, 1., &mut Vec::new());
    assert!(loose.placed_by_player && loose.due(1.1));
}
#[test]
fn the_citizens_mine_blows_up_a_third_of_a_second_after_its_hop() {
    let mut m = mine(&[("Modification", "1")]);
    assert!(m.placed_by_player);
    m.enter(Phase::Triggered, 1., &mut Vec::new());
    think(&mut m, facts(1.16));
    assert!(!m.due(1.48));
    assert_eq!(think(&mut m, facts(1.5)), [Command::Explode]);
    assert!(!m.due(3.));
}

#[test]
fn aliases_exclude_roller_mines() {
    for class in ["combine_mine", "combine_bouncemine", "bounce_bomb"] {
        assert!(is_hopper(class));
    }
    assert!(!is_hopper("npc_rollermine"));
}

#[test]
fn only_modification_one_selects_the_cavern_hop() {
    for value in ["0", "1", "2", "-1", "NaN", ""] {
        let mut m = mine(&[("Modification", value)]);
        let cavern = value == "1";
        assert_eq!(m.placed_by_player, cavern);
        m.enter(Phase::Triggered, 1., &mut Vec::new());
        let deadline: f64 = if cavern { 1.15 } else { 1.5 };
        assert!(!m.due(deadline.next_down()));
        assert!(m.due(deadline));
    }
}

#[test]
fn fixed_warning_and_trigger_distances_include_the_boundary() {
    let mut m = mine(&[
        ("WarnRadius", "90"),
        ("DetonateRadius", "65"),
        ("Bounce", "0"),
    ]);
    think(&mut m, facts(0.1));
    let search = |m: &mut Hopper, now, distance| {
        think(
            m,
            Facts {
                nearest: at(distance, false),
                ..facts(now)
            },
        )
    };
    assert!(search(&mut m, 0.2, 245.0_f32.next_up()).is_empty());
    assert_eq!(m.light, None);
    let warning = search(&mut m, 0.4, 245.);
    assert!(warning.contains(&Command::Warn {
        volume: 1.,
        seconds: 0.1
    }));
    assert_eq!(m.light, Some(RED));
    assert!(search(&mut m, 0.6, 100.0_f32.next_up()).is_empty());
    assert_eq!(m.phase, Phase::Armed);
    let trigger = search(&mut m, 0.8, 100.);
    assert!(trigger.contains(&Command::Danger));
    assert!(trigger.contains(&Command::Warn {
        volume: 0.,
        seconds: 0.2
    }));
    assert_eq!(m.phase, Phase::Triggered);
}

#[test]
fn an_absent_client_delays_search_even_with_a_close_enemy() {
    let mut m = armed();
    let mut f = facts(0.25);
    f.near_player = false;
    f.nearest = at(75., false);
    assert!(think(&mut m, f).is_empty());
    assert!(m.searches() && !m.due(0.75_f64.next_down()));
    f.near_player = true;
    f.now = 0.74;
    let mut out = Vec::new();
    m.think(&f, &mut out);
    assert!(out.is_empty() && m.phase == Phase::Armed);
    f.now = 0.75;
    assert!(think(&mut m, f).contains(&Command::Danger));
}

#[test]
fn support_mass_and_tilt_must_both_clear_the_limit() {
    for (mass, up_z, grip) in [
        (1000., 1., false),
        (1001., 0.8, false),
        (1000.0_f32.next_up(), 0.8_f32.next_up(), true),
    ] {
        let mut m = mine(&[]);
        let mut f = facts(0.1);
        f.rest.as_mut().unwrap().mass = Some(mass);
        f.up.z = up_z;
        let out = think(&mut m, f);
        assert_eq!(out.contains(&Command::Grip), grip);
        assert_eq!(m.gripping, grip);
    }
}

#[test]
fn the_hop_uses_the_triggering_characters_velocity_at_takeoff() {
    for (variant, multiplier) in [("0", 10.), ("1", 30. * 0.65)] {
        for velocity in [Some(Vec3::X * 50.), None] {
            let mut m = mine(&[("Modification", variant)]);
            think(&mut m, facts(0.1));
            let mut f = facts(0.2);
            f.nearest = at(40., false);
            think(&mut m, f);
            assert_eq!(m.hop_target, Some(8));
            let mut hop = facts(0.8);
            hop.hop_velocity = velocity;
            let out = think(&mut m, hop);
            let Command::Push { force, .. } = out[0] else {
                panic!("{out:?}");
            };
            assert!((force.x - velocity.unwrap_or_default().x * multiplier).abs() < 0.001);
            assert_eq!(m.hop_target, None);
        }
    }
}

#[test]
fn a_low_brush_limits_the_hop_while_a_body_gets_the_full_impulse() {
    for (room, height) in [(Some(18.), 0.1), (None, 200.)] {
        let mut m = armed();
        m.enter(Phase::Triggered, 1., &mut Vec::new());
        let mut hop = facts(1.5);
        hop.headroom = room;
        let out = think(&mut m, hop);
        let Command::Push { force, .. } = out[0] else {
            panic!("{out:?}");
        };
        assert!((force.z / hop.mass - hop_speed(height, hop.gravity)).abs() < 0.01);
    }
}

#[test]
fn debris_only_triggers_a_stationary_mine_in_episodic_mode() {
    let mut m = armed();
    m.enter(Phase::Triggered, 1., &mut Vec::new());
    for (episodic, mine_at_rest, explode) in [
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        assert_eq!(
            m.touched(
                Touch::Debris {
                    episodic,
                    mine_at_rest
                },
                2.
            ),
            explode
        );
    }
    m.handle(Hand::Pickup, 2., &mut Vec::new());
    assert!(!m.touched(Touch::Character, 2.1));
}

#[test]
fn releasing_a_triggered_mine_cancels_the_pending_hop() {
    for (release, phase) in [(Hand::Drop, Phase::Deploy), (Hand::Launch, Phase::Launched)] {
        let mut m = armed();
        let mut close = facts(0.25);
        close.nearest = at(75., false);
        think(&mut m, close);
        assert_eq!(m.hop_target, Some(8));
        m.handle(Hand::Pickup, 0.3, &mut Vec::new());
        assert!(!m.touched(Touch::Character, 0.4));
        m.handle(release, 0.5, &mut Vec::new());
        assert_eq!((m.phase, m.hop_target), (phase, None));
        assert_eq!(m.touched(Touch::Character, 0.6), release == Hand::Launch);
        let mut out = Vec::new();
        m.think(&facts(0.75), &mut out);
        assert!(!out.iter().any(|c| matches!(c, Command::Push { .. })));
    }
}

#[test]
fn a_carried_mine_waits_and_a_breakable_support_forces_a_flip() {
    let mut m = mine(&[]);
    let mut f = facts(0.1);
    f.carried = true;
    assert!(think(&mut m, f).is_empty());
    f.now = 0.2;
    f.carried = false;
    f.rest = Some(Rest {
        mass: Some(2000.),
        breakable: true,
    });
    let out = think(&mut m, f);
    assert_eq!(sounds(&out), ["NPC_CombineMine.FlipOver"]);
    assert!(!m.gripping);
}

#[test]
fn changing_the_nearest_character_changes_the_light_without_restarting_the_loop() {
    let mut m = armed();
    for (now, friend, color) in [(0.2, false, RED), (0.4, true, GREEN), (0.6, false, RED)] {
        let mut f = facts(now);
        f.nearest = at(125., friend);
        let already_awake = m.awake;
        let out = think(&mut m, f);
        assert_eq!(m.light, Some(color));
        if already_awake {
            assert!(out.is_empty());
        }
    }
    let out = think(&mut m, facts(0.8));
    assert_eq!(sounds(&out), ["NPC_CombineMine.TurnOff"]);
    assert!(out.contains(&Command::Warn {
        volume: 0.,
        seconds: 0.1
    }));
    assert_eq!(m.light, None);
}
