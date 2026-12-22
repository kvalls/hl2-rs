use super::{Command, Event, Rig, SEQUENCE, parse};
use crate::objectives::Plan;

const MANUAL: &str = r#"{"id":"route","title":"Route","sequence":[
 {"id":"a","title":"Look","on_start":["echo first"]},
 {"id":"b","title":"Listen","on_start":["echo second"]}]}"#;

#[test]
fn manual_steps_wait_for_skip_and_previous_reopens_with_setup() {
    let plan = Plan::parse(MANUAL).unwrap();
    let json = serde_json::to_value(plan).unwrap();
    assert!(json["sequence"][0].get("condition").is_none());
    assert_eq!(parse(&["previous".into()]), Some(Command::Previous));
    assert!(parse(&["previous".into(), "a".into()]).is_none());
    let mut rig = Rig::new(MANUAL);
    rig.frames(3, 100.);
    assert_eq!(rig.active_ids(), ["a"]);
    assert!(rig.runner.previous(rig.stamp()).is_err());
    rig.runner.skip(None, rig.stamp()).unwrap();
    rig.frame(1.);
    assert_eq!(rig.active_ids(), ["b"]);
    rig.runner.previous(rig.stamp()).unwrap();
    rig.frame(1.);
    assert_eq!(rig.active_ids(), ["a"]);
    assert_eq!(
        rig.runner.outputs().unwrap().commands,
        ["echo first", "echo second", "echo first"]
    );
    assert!(rig.events().contains(&(Event::Previous, Some("a".into()))));
}

#[test]
fn death_keeps_accumulated_progress_and_does_not_reopen_closed_steps() {
    let mut rig = Rig::new(SEQUENCE);
    rig.frame(0.);
    rig.flashlight = true;
    rig.frame(0.1);
    rig.counters.shots = 2;
    rig.frame(0.1);
    assert!(!rig.runner.respawn("different", rig.stamp()));
    assert!(rig.runner.respawn("d1_trainstation_02", rig.stamp()));
    rig.frame(1.);
    assert_eq!(rig.active_ids(), ["shoot"]);
    rig.counters.shots = 3;
    rig.frame(1.);
    assert!(rig.active_ids().is_empty());
}

#[test]
fn previous_loads_the_inherited_map_before_replaying_setup() {
    let mut rig = Rig::new(&MANUAL.replace(r#""id":"b""#, r#""id":"b","map":"other""#));
    rig.frame(0.);
    rig.runner.skip(None, rig.stamp()).unwrap();
    rig.frame(1.);
    assert!(rig.runner.previous(rig.stamp()).is_err());
    assert!(rig.runner.map_loaded("other"));
    rig.frame_on(1., "other");
    rig.runner.previous(rig.stamp()).unwrap();
    rig.frame_on(1., "other");
    assert_eq!(
        rig.runner.outputs().unwrap().load_map.as_deref(),
        Some("d1_trainstation_02")
    );
    assert!(rig.runner.map_loaded("d1_trainstation_02"));
    rig.frame(1.);
    assert_eq!(rig.active_ids(), ["a"]);
}
