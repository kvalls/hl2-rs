use super::{Autosave, DangerousSave, Player, Reload, Request, TouchAutosave};
use crate::player_damage::{ScreenFade, FFADE_OUT};
use modkit_core::Entity;

fn autosave() -> Autosave {
    let entity = Entity {
        properties: vec![
            ("classname".into(), "logic_autosave".into()),
            ("MinimumHitPoints".into(), "6".into()),
            ("MinHitPointsToCommit".into(), "6".into()),
        ],
    };
    Autosave::from_entity(&entity).unwrap()
}

fn player(health: i32) -> Player {
    Player {
        health,
        death_time: 0.,
        ending: false,
    }
}

fn stage(generation: u64) -> Request {
    Request::Stage { generation }
}

fn pending() -> DangerousSave {
    let mut state = DangerousSave::default();
    let first = state.request(autosave(), player(6), 10., 4.).unwrap();
    assert_eq!(first, [stage(1)]);
    state
}

#[test]
fn ordinary_save_is_independent_of_the_capture_threshold() {
    let mut trigger = autosave();
    trigger.new_level_unit = true;
    assert_eq!(trigger.save(), [Request::NewLevelUnit, Request::Save]);
    let mut state = DangerousSave::default();
    assert_eq!(
        state.request(trigger, player(5), 1., 4.).unwrap(),
        [Request::NewLevelUnit]
    );
    assert_eq!(
        state.request(trigger, player(6), 2., 4.).unwrap(),
        [Request::NewLevelUnit, stage(1)]
    );
}

fn brush(delay: &str) -> TouchAutosave {
    let e = Entity {
        properties: vec![
            ("classname".into(), "trigger_autosave".into()),
            ("MinimumHitPoints".into(), "20".into()),
            ("NewLevelUnit".into(), "1".into()),
            ("DangerousTimer".into(), delay.into()),
        ],
    };
    assert!(Autosave::from_entity(&e).is_none());
    TouchAutosave::from_entity(&e).unwrap()
}

#[test]
fn ordinary_brush_ignores_nonplayers_and_consumes_one_player_touch() {
    let mut trigger = brush("0");
    let mut state = pending();
    assert!(trigger.touch(&mut state, None, 11.).unwrap().is_empty());
    assert!(!trigger.consumed());
    assert_eq!(
        trigger.touch(&mut state, Some(player(1)), 12.).unwrap(),
        [Request::NewLevelUnit, Request::Save]
    );
    assert!(trigger.consumed());
    assert!(trigger
        .touch(&mut state, Some(player(100)), 13.)
        .unwrap()
        .is_empty());
    assert_eq!(
        state.expire(15., Some(player(6))),
        Some(Request::Promote(1))
    );
}

#[test]
fn failed_brush_health_check_still_starts_a_unit_and_consumes_the_trigger() {
    let mut trigger = brush("3");
    let mut state = pending();
    assert_eq!(
        trigger.touch(&mut state, Some(player(19)), 14.).unwrap(),
        [Request::Promote(1), Request::NewLevelUnit]
    );
    assert!(trigger.consumed());
    assert_eq!(state.expire(18., Some(player(100))), None);
}

#[test]
fn dangerous_brush_replaces_the_timer_without_setting_a_new_commit_threshold() {
    let mut state = pending();
    assert_eq!(
        brush("3").touch(&mut state, Some(player(20)), 12.).unwrap(),
        [Request::Promote(1), Request::NewLevelUnit, stage(2)]
    );
    assert_eq!(state.expire(15., Some(player(20))), None);
    assert_eq!(state.expire(15.1, Some(player(5))), None);
    assert_eq!(
        brush("3").touch(&mut state, Some(player(20)), 16.).unwrap(),
        [Request::NewLevelUnit, stage(3)]
    );
    assert_eq!(
        state.expire(19.1, Some(player(5))),
        Some(Request::Promote(3))
    );
}

#[test]
fn a_new_threshold_only_changes_the_capture_check() {
    let mut trigger = autosave();
    trigger.minimum_hit_points = 1;
    let mut state = DangerousSave::default();
    assert_eq!(
        state.request(trigger, player(1), 1., 4.).unwrap(),
        [stage(1)]
    );
    assert_eq!(state.expire(5.1, Some(player(5))), None);
    assert_eq!(state.expire(6., Some(player(6))), None);
}

#[test]
fn equality_still_allows_promotion_before_a_second_capture() {
    let mut state = pending();
    assert_eq!(state.expire(14., Some(player(6))), None);
    let actions = state.request(autosave(), player(6), 14., 4.).unwrap();
    assert_eq!(actions, [Request::Promote(1), stage(2)]);
    state.write_failed(1);
    assert_eq!(
        state.expire(18.01, Some(player(6))),
        Some(Request::Promote(2))
    );
    assert_eq!(state.expire(19., Some(player(6))), None);
}

#[test]
fn overlap_does_not_apply_the_expiry_health_or_ending_checks() {
    let mut state = pending();
    let low = Player {
        ending: true,
        ..player(5)
    };
    let actions = state.request(autosave(), low, 13., 4.).unwrap();
    assert_eq!(actions, [Request::Promote(1)]);
    assert_eq!(state.expire(15., Some(player(6))), None);
    let late = pending().request(autosave(), player(6), 14.01, 4.).unwrap();
    assert_eq!(late, [stage(2)]);
}

#[test]
fn expiry_is_strict_and_consumes_an_unusable_candidate() {
    let dead = Player {
        death_time: 15.,
        ..player(6)
    };
    let ending = Player {
        ending: true,
        ..player(6)
    };
    for current in [None, Some(dead), Some(ending), Some(player(5))] {
        let mut state = pending();
        assert_eq!(state.expire(15., current), None);
        assert_eq!(state.expire(16., Some(player(6))), None);
    }
    let mut state = pending();
    assert_eq!(state.expire(14., Some(dead)), None);
    assert_eq!(state.expire(14.5, Some(dead)), Some(Request::Promote(1)));
    let dead_now = Player {
        death_time: 13.,
        ..player(0)
    };
    assert!(pending()
        .request(autosave(), dead_now, 13., 4.)
        .unwrap()
        .is_empty());
}

#[test]
fn invalid_deadlines_do_not_promote_and_failed_writes_do_not_commit() {
    let mut state = pending();
    assert!(state.request(autosave(), player(6), 11., f64::NAN).is_err());
    assert_eq!(
        state.expire(15., Some(player(6))),
        Some(Request::Promote(1))
    );
    let mut state = pending();
    state.write_failed(1);
    assert_eq!(state.expire(15., Some(player(6))), None);
}

#[test]
fn zero_absolute_time_is_inactive_but_zero_delay_later_can_commit() {
    let mut state = DangerousSave::default();
    assert_eq!(
        state.request(autosave(), player(6), 0., 0.).unwrap(),
        [stage(1)]
    );
    assert_eq!(state.expire(1., Some(player(6))), None);
    assert_eq!(
        state.request(autosave(), player(6), 1., 0.).unwrap(),
        [stage(2)]
    );
    assert_eq!(state.expire(1., Some(player(6))), None);
    assert_eq!(
        state.expire(1.01, Some(player(6))),
        Some(Request::Promote(2))
    );
}

const BLACK: [u8; 4] = [0, 0, 0, 255];

fn reloader() -> Entity {
    Entity {
        properties: vec![
            ("classname".into(), "player_loadsaved".into()),
            ("targetname".into(), "reload".into()),
            ("loadtime".into(), "8".into()),
            ("duration".into(), "1.5".into()),
            ("holdtime".into(), "8".into()),
        ],
    }
}

#[test]
fn reload_freezes_now_cancels_the_candidate_and_waits_only_for_loadtime() {
    let mut saves = pending();
    let mut timer = Reload::default();
    let start = timer
        .begin(&reloader(), BLACK, 100, true, &mut saves)
        .unwrap();
    assert_eq!(start.fade, ScreenFade::new(BLACK, 1.5, 8., FFADE_OUT));
    assert!(start.freeze_player);
    assert_eq!(saves.expire(15., Some(player(6))), None);
    assert!(!timer.take_due(632, false));
    assert!(timer.take_due(633, false));
    assert!(!timer.take_due(634, false));
}

#[test]
fn same_name_reloaders_keep_independent_replaceable_thinks() {
    let mut saves = DangerousSave::default();
    let mut first = Reload::default();
    let mut other = Reload::default();
    for timer in [&mut first, &mut other] {
        timer
            .begin(&reloader(), BLACK, 100, true, &mut saves)
            .unwrap();
    }
    first
        .begin(&reloader(), BLACK, 150, true, &mut saves)
        .unwrap();
    assert!(!first.take_due(633, false));
    assert!(other.take_due(633, false));
    assert!(first.take_due(683, false));
}

#[test]
fn absent_player_and_deathmatch_do_not_freeze_or_load() {
    let mut saves = pending();
    let mut timer = Reload::default();
    let start = timer
        .begin(&reloader(), BLACK, 0, false, &mut saves)
        .unwrap();
    assert!(!start.freeze_player);
    assert_eq!(
        saves.expire(15., Some(player(6))),
        Some(Request::Promote(1))
    );
    assert!(!timer.take_due(534, true));
    assert!(!timer.take_due(535, false));
}

#[test]
fn overflow_preserves_the_previous_deadline_and_pending_autosave() {
    let mut saves = pending();
    let mut timer = Reload::default();
    timer
        .begin(&reloader(), BLACK, 0, false, &mut saves)
        .unwrap();
    assert!(timer
        .begin(&reloader(), BLACK, u64::MAX, true, &mut saves)
        .is_err());
    assert!(timer.take_due(533, false));
    assert_eq!(
        saves.expire(15., Some(player(6))),
        Some(Request::Promote(1))
    );
}
