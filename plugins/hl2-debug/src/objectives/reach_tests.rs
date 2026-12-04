//! The box form of `reach` (`mins`/`maxs`) beside the sphere form (`pos`/`radius`).
use super::super::condition::Progress;
use super::super::plan::Plan;
use super::Rig;
use glam::Vec3;
use std::time::Duration;

#[test]
fn a_box_reach_completes_inside_the_box_and_shows_the_distance_to_it() {
    let mut rig = Rig::new(
        r#"{"id":"exit","title":"Exit","condition":{"reach":{"mins":[100,-50,0],"maxs":[200,50,80]}}}"#,
    );
    // 30 units short of the box's near face, level with it.
    rig.eye = Vec3::new(70., 0., 40.);
    rig.frames(2, 0.1);
    let session = rig.runner.session().unwrap();
    assert_eq!(
        session.task_row(0, Duration::ZERO).progress,
        Progress::Distance {
            units: 30.,
            radius: 0.
        }
    );
    assert_eq!(rig.state("exit"), "active");
    // Beside a long thin box, a corner's distance counts, not the centre's.
    rig.eye = Vec3::new(150., 60., 40.);
    rig.frame(0.1);
    assert_eq!(rig.state("exit"), "active");
    rig.eye = Vec3::new(100., 50., 0.);
    rig.frame(0.1);
    assert_eq!(rig.state("exit"), "completed");
}

#[test]
fn a_reach_takes_exactly_one_complete_form() {
    let reach =
        |body: &str| format!(r#"{{"id":"a","title":"x","condition":{{"reach":{{{body}}}}}}}"#);
    let cases = [
        (reach(r#""pos":[0,0,0]"#), "both pos and radius"),
        (reach(r#""mins":[0,0,0]"#), "both mins and maxs"),
        (
            reach(r#""pos":[0,0,0],"radius":8,"mins":[0,0,0],"maxs":[1,1,1]"#),
            "either pos and radius or mins and maxs",
        ),
        (reach(""), "either pos and radius or mins and maxs"),
        (
            reach(r#""mins":[0,0,5],"maxs":[1,1,1]"#),
            "no greater than maxs",
        ),
    ];
    for (text, reason) in cases {
        let error = Plan::parse(&text).expect_err(&text);
        assert!(error.contains(reason), "{text}: {error}");
    }
    assert!(Plan::parse(&reach(r#""mins":[0,0,0],"maxs":[0,0,0]"#)).is_ok());
}
