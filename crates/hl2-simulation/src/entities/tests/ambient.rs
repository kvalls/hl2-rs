use super::*;

#[test]
fn ambient_inputs_follow_sdk_active_state() {
    use crate::sounds::AmbientControl::{Play, Stop};
    let world = World {
        entities: vec![
            // Looping, start silent, play everywhere: a barrier's touch hum.
            entity(
                "ambient_generic",
                "close",
                &[("message", "hum"), ("spawnflags", "17")],
            ),
            // Not looping: every PlaySound plays it again.
            entity(
                "ambient_generic",
                "once",
                &[("message", "beep"), ("spawnflags", "48")],
            ),
        ],
        ..World::default()
    };
    let mut scene = Scene::new(&world);
    let run = |scene: &mut Scene, id: usize, input: &str| {
        scene.send(id, input, "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        std::mem::take(&mut scene.sounds)
            .into_iter()
            .filter_map(|r| r.ambient)
            .collect::<Vec<_>>()
    };
    let play = |id| Play {
        id,
        volume: 0.0,
        pitch: 100.0,
    };
    assert_eq!(run(&mut scene, 0, "PlaySound"), [play(0)]);
    assert_eq!(run(&mut scene, 0, "PlaySound"), []);
    assert_eq!(run(&mut scene, 0, "StopSound"), [Stop(0)]);
    assert_eq!(run(&mut scene, 0, "StopSound"), []);
    assert_eq!(run(&mut scene, 0, "ToggleSound"), [play(0)]);
    assert_eq!(run(&mut scene, 0, "ToggleSound"), [Stop(0)]);
    assert_eq!(run(&mut scene, 1, "PlaySound"), [play(1)]);
    assert_eq!(run(&mut scene, 1, "PlaySound"), [play(1)]);
    assert_eq!(run(&mut scene, 1, "StopSound"), []);
}
