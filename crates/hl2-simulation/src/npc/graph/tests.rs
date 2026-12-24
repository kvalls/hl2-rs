use super::super::tests::{key, make_controller, pose, request, world};
use crate::physics::Physics;
use glam::Vec3;

#[test]
fn a_mark_over_the_floor_is_walked_to_and_one_on_a_ledge_is_not() {
    // The mark of Alyx's climb in ep1_citadel_00 hangs over the rubble; half a hull's height
    // (36) is the most a goal may hang.
    let physics = Physics::new(&world(vec![]));
    for (height, arrives) in [(16., true), (35., true), (40., false)] {
        let mut controller = make_controller(None);
        let mut feet = Vec3::ZERO;
        let mark = Vec3::new(74., 0., height);
        controller.request(key(1), request(mark), pose(feet), &physics, &[]);
        for _ in 0..200 {
            for moved in controller.tick(&physics, &[pose(feet)], &[], 0.015, false) {
                feet = moved.feet;
            }
        }
        let state = controller.status(key(1)).unwrap();
        assert_eq!(state.is_arrived(), arrives, "{height} {state:?} {feet}");
    }
}
