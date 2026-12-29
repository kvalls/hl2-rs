use super::{
    mark, near_laser, shrugs_off, Command, Enemy, Facts, Mark, Range, Sniper, Step, HEALTH,
};
use glam::Vec3;
use modkit_core::Entity;
use std::collections::BTreeMap;

const TICK: f64 = 0.015;

/// On an open field the laser lands 2000 units out.
#[derive(Default)]
struct Field {
    marks: BTreeMap<usize, Mark>,
    decoy: Option<Vec3>,
}
impl Range for Field {
    fn lands(&self, from: Vec3, direction: Vec3) -> Vec3 {
        from + direction * 2000.
    }
    fn beside(&self, _: &mut dyn FnMut() -> f32) -> Vec3 {
        Vec3::new(2000., 90., 0.)
    }
    fn decoy(&self, _: f32, _: &mut dyn FnMut() -> f32) -> Option<Vec3> {
        self.decoy
    }
    fn mark(&self, id: usize) -> Option<Mark> {
        self.marks.get(&id).copied()
    }
    fn remains(&self, _: bool, _: &mut dyn FnMut() -> f32) -> Vec3 {
        Vec3::new(2000., 0., 0.)
    }
}

fn sniper(keys: &[(&str, &str)]) -> Sniper {
    let mut properties = vec![("classname".to_owned(), "npc_sniper".to_owned())];
    properties.extend(keys.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    Sniper::for_entity(&Entity { properties }, Vec3::ZERO, Vec3::X).expect("a sniper")
}

/// The player at 2000 units, in plain sight.
fn player() -> Enemy {
    Enemy {
        entity: usize::MAX,
        player: true,
        bullseye: false,
        warned: false,
        dead: false,
        seen: true,
        occluded: false,
        clear: true,
        body: Vec3::new(2000., 0., 0.),
        eye: Vec3::new(2000., 0., 28.),
        forward: -Vec3::X,
        velocity: Vec3::ZERO,
        speed: 0.,
        distance: 2000.,
    }
}
fn hidden() -> Enemy {
    Enemy {
        seen: false,
        occluded: true,
        ..player()
    }
}
fn facts(now: f64, enemy: Option<Enemy>) -> Facts {
    Facts {
        now,
        muzzle: Vec3::ZERO,
        enemy,
        danger: None,
        player_dead: false,
    }
}

/// Record each command and its timestamp for the requested interval.
fn run(
    sniper: &mut Sniper,
    field: &Field,
    (from, seconds): (f64, f64),
    see: impl Fn(f64) -> Facts,
) -> Vec<(f64, Command)> {
    let mut all = Vec::new();
    for tick in 0..(seconds / TICK).round() as u32 {
        let now = from + f64::from(tick) * TICK;
        if sniper.due(now) {
            let mut out = Vec::new();
            sniper.think(&see(now), field, &mut || 0.5, &mut out);
            all.extend(out.into_iter().map(|c| (now, c)));
        }
    }
    all
}
fn shots(orders: &[(f64, Command)]) -> Vec<(f64, Vec3, bool)> {
    orders
        .iter()
        .filter_map(|(at, c)| match c {
            Command::Fire { toward, direct } => Some((*at, *toward, *direct)),
            _ => None,
        })
        .collect()
}

#[test]
fn he_paints_the_player_for_a_second_and_then_for_less_after_each_reload() {
    let mut s = sniper(&[]);
    let see = |now| facts(now, Some(player()));
    let fired = shots(&run(&mut s, &Field::default(), (10., 6.), see));
    assert!((11. ..11.1).contains(&fired[0].0), "{fired:?}");
    assert_eq!(fired[0].1, player().body);
    // A second of reloading, then 0.4 s of painting.
    let gap = fired[1].0 - fired[0].0;
    assert!((1.4..1.7).contains(&gap), "{gap}");
}

#[test]
fn his_laser_starts_before_the_players_eyes_and_ends_on_him() {
    let mut s = sniper(&[]);
    let field = Field::default();
    let see = |now| facts(now, Some(player()));
    run(&mut s, &field, (10., 0.03), see);
    let first = s.laser().expect("lit").end;
    // At first the laser aims 300 units in front of the eye, within 16 units.
    assert!(first.z > 20., "{first}");
    run(&mut s, &field, (10.03, 0.93), see);
    let last = s.laser().expect("lit").end;
    assert!(last.distance(player().body) < 3., "{last}");
}

#[test]
fn he_aims_ahead_of_a_running_man() {
    let mut s = sniper(&[]);
    let runner = Enemy {
        velocity: Vec3::new(0., 300., 0.),
        ..player()
    };
    let see = |now| facts(now, Some(runner));
    let fired = shots(&run(&mut s, &Field::default(), (10., 1.3), see));
    // The flight takes one third of a second.
    assert!((fired[0].1.y - 100.).abs() < 0.1, "{fired:?}");
    let mut fast = sniper(&[("spawnflags", "1048576")]);
    let fired = shots(&run(&mut fast, &Field::default(), (10., 1.3), see));
    assert!((fired[0].1.y - 40.).abs() < 0.1, "{fired:?}");
}

#[test]
fn a_patient_sniper_waits_for_the_first_target_to_come_near() {
    let mut s = sniper(&[("radius", "1000")]);
    let see = |now| facts(now, Some(player()));
    let field = Field::default();
    assert!(shots(&run(&mut s, &field, (10., 5.), see)).is_empty());
    let near = |now| {
        let distance = 900.;
        facts(
            now,
            Some(Enemy {
                distance,
                ..player()
            }),
        )
    };
    assert_eq!(shots(&run(&mut s, &field, (15., 1.3), near)).len(), 1);
    // After it he shoots at any distance.
    assert!(!shots(&run(&mut s, &field, (16.3, 3.), see)).is_empty());
}

#[test]
fn task_waits_round_up_to_tenths_and_never_end_early() {
    let mut s = sniper(&[]);
    let field = Field::default();
    for (duration, deadline) in [(0.25, 10.3_f64), (0.4, 10.4), (2., 12.)] {
        s.wait(duration, 10.);
        let mut finished = |now| {
            s.run(
                Step::Wait(duration),
                &facts(now, None),
                &field,
                &mut || 0.5,
                &mut Vec::new(),
            )
        };
        assert!(!finished(deadline.next_down()));
        assert!(finished(deadline));
    }
}

fn cover_shots(keys: &[(&str, &str)], seconds: f64) -> Vec<(f64, Vec3, bool)> {
    let field = Field {
        decoy: Some(Vec3::new(1900., 50., 10.)),
        ..Default::default()
    };
    let see = |now| facts(now, Some(hidden()));
    shots(&run(&mut sniper(keys), &field, (10., seconds), see))
}

#[test]
fn the_decoy_shot_waits_for_the_first_lit_think_after_two_seconds() {
    let fired = cover_shots(&[], 3.);
    // The lit thinks are on odd ticks. Tick 133 is 5 ms early and tick 135 is 25 ms late.
    assert_eq!(
        fired,
        [(10. + 135. * TICK, Vec3::new(1900., 50., 10.), false)]
    );
}

#[test]
fn no_sweep_skips_the_decoy_and_fires_beside_the_enemy() {
    // Two seconds of waiting, then three sweeps lasting 1.5 seconds each.
    let fired = cover_shots(&[("spawnflags", "2097152")], 8.);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].1, Vec3::new(2000., 90., 0.));
    assert!((16.4..17.).contains(&fired[0].0), "{fired:?}");
}

#[test]
fn danger_makes_him_duck_for_two_seconds() {
    let mut s = sniper(&[]);
    let field = Field::default();
    let grenade = |now| Facts {
        danger: (now < 10.2).then_some(true),
        ..facts(now, Some(player()))
    };
    let orders = run(&mut s, &field, (10., 2.), grenade);
    assert!(orders
        .iter()
        .any(|(_, c)| *c == Command::Sound("NPC_Sniper.HearDanger")));
    assert!(shots(&orders).is_empty() && s.laser().is_none());
    let fired = shots(&run(&mut s, &field, (12., 2.), grenade));
    assert!((13. ..13.3).contains(&fired[0].0), "{fired:?}");
}

fn chain() -> Field {
    let mark = |y: f32, flags: u32, next: Option<usize>| Mark {
        at: Vec3::new(1000., y, 0.),
        seconds: 2.,
        flags,
        next,
    };
    Field {
        marks: [
            (1, mark(100., 0, Some(2))),
            (2, mark(-100., mark::SHOOT_ME, None)),
        ]
        .into(),
        ..Default::default()
    }
}

#[test]
fn he_sweeps_a_chain_of_targets_and_shoots_at_the_one_that_says_so() {
    let mut s = sniper(&[]);
    s.sweep_target(Some(1), false);
    let field = chain();
    let nobody = |now| facts(now, None);
    let orders = run(&mut s, &field, (10., 1.95), nobody);
    assert!(shots(&orders).is_empty());
    let end = s.laser().expect("lit").end;
    // The first mark is a tenth of the way out to the side.
    assert!((end.y / end.x - 0.1).abs() < 0.01, "{end}");
    let fired = shots(&run(&mut s, &field, (11.95, 2.5), nobody));
    assert_eq!(fired.len(), 1);
    assert_eq!(
        (fired[0].1, fired[0].2),
        (Vec3::new(1000., -100., 0.), false)
    );
    assert!((14. ..14.2).contains(&fired[0].0));
    assert!(s.sweep.is_none() && s.laser().is_none());
}

#[test]
fn a_group_goes_on_until_an_enemy_comes_and_resumes_only_with_the_flag() {
    for (flags, resumes) in [(0, false), (mark::RESUME, true)] {
        let mut field = chain();
        for mark in field.marks.values_mut() {
            mark.flags = flags;
        }
        let mut s = sniper(&[]);
        s.sweep_group(vec![1, 2], 0.);
        let nobody = |now| facts(now, None);
        run(&mut s, &field, (10., 9.), nobody);
        assert!(s.laser().is_some() && s.sweep.is_some());
        let see = |now| facts(now, Some(player()));
        assert_eq!(shots(&run(&mut s, &field, (19., 1.3), see)).len(), 1);
        run(&mut s, &field, (20.3, 3.), nobody);
        assert_eq!(s.laser().is_some(), resumes, "flags {flags}");
    }
}

#[test]
fn a_single_mark_in_a_group_remains_available_across_sweeps() {
    let mut s = sniper(&[]);
    s.sweep_group(vec![1], 0.5);
    let orders = run(&mut s, &chain(), (10., 5.), |now| facts(now, None));
    assert!(shots(&orders).is_empty());
    assert_eq!(s.sweep, Some(1));
    assert!(s.laser().is_some());
}

#[test]
fn a_disabled_sniper_does_nothing_until_he_is_enabled() {
    let mut s = sniper(&[("spawnflags", "589828")]);
    let see = |now| facts(now, Some(player()));
    let field = Field::default();
    assert!(run(&mut s, &field, (10., 4.), see).is_empty() && s.laser().is_none());
    s.enable(true);
    let fired = shots(&run(&mut s, &field, (14., 1.4), see));
    assert_eq!(fired.len(), 1);
    s.enable(false);
    assert!(shots(&run(&mut s, &field, (15.4, 4.), see)).is_empty());
}

#[test]
fn only_a_deadly_blast_in_his_nest_or_fire_hurts_him() {
    use crate::player_damage::{DMG_BLAST, DMG_BULLET, DMG_BURN};
    let safe = |amount, kind, distance| shrugs_off(true, amount, kind, distance, HEALTH);
    assert!(safe(100., DMG_BULLET, 10.));
    assert!(safe(9., DMG_BLAST, 10.) && !safe(10., DMG_BLAST, 10.));
    assert!(safe(100., DMG_BLAST, 181.) && !safe(1., DMG_BURN, 10.));
    assert!(shrugs_off(false, 100., DMG_BLAST, 10., HEALTH));
}

#[test]
fn a_view_cone_sniper_sees_only_what_is_near_his_laser() {
    let cursor = Vec3::new(2000., 0., 0.);
    assert!(near_laser(Vec3::ZERO, cursor, Vec3::new(1000., 34., 0.)));
    assert!(!near_laser(Vec3::ZERO, cursor, Vec3::new(1000., 36., 0.)));
}
