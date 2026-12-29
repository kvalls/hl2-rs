use super::{cornered, gun_up, translate, Monk, SCHEDULES};
use crate::ai::conditions::COND_CAN_RANGE_ATTACK1;
use crate::ai::relationships::Class;
use crate::ai::schedule::{AiNpc, Context, Schedule};
use crate::ai::state::NpcState;
use glam::Vec3;

const ZOMBIE: usize = 2;

fn facing(enemy: Vec3) -> Context {
    Context {
        enemy: Some((ZOMBIE, enemy)),
        ..Default::default()
    }
}

#[test]
fn he_stands_his_ground_until_a_zombie_is_close() {
    let far = facing(Vec3::X * 300.);
    assert_eq!(
        translate("SCHED_RANGE_ATTACK1", &far),
        "SCHED_MONK_RANGE_ATTACK1"
    );
    assert_eq!(translate("SCHED_HIDE_AND_RELOAD", &far), "SCHED_RELOAD");
    let near = facing(Vec3::X * 170.);
    assert_eq!(translate("SCHED_RANGE_ATTACK1", &near), "SCHED_MOVE_AWAY");
    assert_eq!(
        translate("SCHED_RELOAD", &near),
        "SCHED_MONK_BACK_AWAY_AND_RELOAD"
    );
    // From a grave 30 units above it he does not move.
    let below = facing(Vec3::new(100., 0., -30.));
    assert_eq!(
        translate("SCHED_RANGE_ATTACK1", &below),
        "SCHED_MONK_RANGE_ATTACK1"
    );
}

#[test]
fn the_default_headshot_roll_and_perfect_accuracy_only_apply_to_zombies() {
    let mut monk = Monk::default();
    assert!(monk.aims_at_head(Class::Zombie, 0.2));
    assert!(!monk.aims_at_head(Class::Zombie, 0.5));
    assert!(!monk.aims_at_head(Class::Headcrab, 0.2));
    monk.perfect = true;
    assert!(monk.aims_at_head(Class::Zombie, 0.7));
    assert!(!monk.aims_at_head(Class::Headcrab, 0.7));
}

#[test]
fn he_counts_the_zombies_that_are_after_him() {
    let mut monk = Monk::default();
    let near = Vec3::new(128., 0., 90.);
    monk.count(Vec3::ZERO, [near, near, Vec3::X * 129.].into_iter());
    assert_eq!((monk.zombies, monk.in_reach), (3, 2));
    assert!(!monk.cries_for_help(true, 25.));
    assert!(monk.cries_for_help(true, 20.));
    assert!(!monk.cries_for_help(false, 20.));
    monk.count(Vec3::ZERO, [near; 3].into_iter());
    assert!(monk.cries_for_help(false, 100.));
    // He stays quiet with an empty gun while more zombies are coming.
    monk.empty = true;
    assert!(!monk.talks_of_a_kill(0.));
    monk.empty = false;
    assert!(monk.talks_of_a_kill(0.2));
    assert!(!monk.talks_of_a_kill(0.5));
    monk.count(Vec3::ZERO, [near].into_iter());
    assert!(monk.talks_of_a_kill(0.9));
}

#[test]
fn the_gun_stays_up_for_four_seconds() {
    assert!(gun_up(NpcState::Alert, 3.9, false));
    assert!(!gun_up(NpcState::Alert, 4., false));
    assert!(gun_up(NpcState::Combat, 60., true));
    assert!(!gun_up(NpcState::Idle, 0., true));
}

#[test]
fn retreat_depends_on_both_height_and_distance() {
    let retreat = |at| translate("SCHED_RELOAD", &facing(at));
    assert_eq!(retreat(Vec3::X * 180.), "SCHED_MONK_BACK_AWAY_AND_RELOAD");
    assert_eq!(retreat(Vec3::X * 181.), "SCHED_RELOAD");
    assert_eq!(retreat(Vec3::new(100., 0., -24.)), "SCHED_RELOAD");
    assert_eq!(
        retreat(Vec3::new(100., 0., -23.)),
        "SCHED_MONK_BACK_AWAY_AND_RELOAD"
    );
    assert_eq!(
        translate("SCHED_RELOAD", &Context::default()),
        "SCHED_RELOAD"
    );
}

#[test]
fn only_a_failed_retreat_with_a_clear_shot_switches_to_attack() {
    let mut npc = AiNpc::new(1);
    let retreat = "SCHED_MONK_BACK_AWAY_FROM_ENEMY";
    assert_eq!(cornered(&npc, retreat), None);
    npc.conditions.set(COND_CAN_RANGE_ATTACK1);
    assert_eq!(cornered(&npc, retreat), Some("SCHED_MONK_RANGE_ATTACK1"));
    assert_eq!(cornered(&npc, "SCHED_MONK_BACK_AWAY_AND_RELOAD"), None);
}

#[test]
fn all_schedules_parse_and_the_two_retreats_have_different_durations() {
    let mut walks = Vec::new();
    for &(name, text) in SCHEDULES {
        let schedule = Schedule::parse(name, text).unwrap();
        assert!(!schedule.tasks.is_empty(), "{name}");
        for (task, arg) in schedule.tasks {
            if task == "TASK_WALK_PATH_TIMED" {
                walks.push((name, arg.number()));
            }
        }
    }
    walks.sort_by_key(|&(name, _)| name);
    assert_eq!(
        walks,
        [
            ("SCHED_MONK_BACK_AWAY_AND_RELOAD", 2.),
            ("SCHED_MONK_BACK_AWAY_FROM_ENEMY", 4.),
        ]
    );
}
