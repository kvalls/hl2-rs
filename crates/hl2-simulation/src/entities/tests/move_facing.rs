use super::*;
use crate::entities::MoveFacing;
use crate::npc::{Gait, GoalKey, AI_SCENE};

fn yaw(scene: &Scene) -> f32 {
    let forward = scene.states[0].rotation * Vec3::X;
    forward.y.atan2(forward.x).to_degrees()
}

fn legs(scene: &Scene) -> f32 {
    scene.states[0]
        .movement_animation
        .as_ref()
        .unwrap()
        .move_yaw
}

/// A step along +X with an enemy at `point`, 90 degrees to the left.
fn step(point: Vec3, zombie: bool, gait: &Gait) -> Scene {
    let entity = modkit_core::Entity {
        properties: vec![("classname".into(), "npc_zombie".into())],
    };
    let mut scene = Scene::new(&modkit_core::World {
        entities: vec![entity],
        ..Default::default()
    });
    let key = GoalKey {
        scene: AI_SCENE,
        event: 0,
        actor: 0,
    };
    scene.tick_dt = 0.015;
    scene.ai_register_move(key);
    scene.states[0].ai_move_facing = Some(MoveFacing {
        point,
        until: 1.,
        zombie,
    });
    for _ in 0..100 {
        scene.apply_gait(key, Vec3::ZERO, 0., Some(("walk", 0.)), false, gait);
    }
    scene
}

#[test]
fn a_target_turns_only_a_body_whose_legs_can_leave_its_direction() {
    let target = Vec3::Y * 100.;
    let strafes = Gait::default();
    let scene = step(target, false, &strafes);
    assert!((yaw(&scene) - 90.).abs() < 0.01);
    assert!((legs(&scene) + 90.).abs() < 0.01);
    let walks = Gait {
        faces_path: true,
        ..Default::default()
    };
    let scene = step(target, false, &walks);
    assert_eq!((yaw(&scene), legs(&scene)), (0., 0.));
}

#[test]
fn a_zombie_turns_to_a_near_enemy_by_its_distance() {
    for (distance, expected) in [(100., 90.), (192., 45.), (300., 0.)] {
        let scene = step(Vec3::Y * distance, true, &Gait::default());
        assert!((yaw(&scene) - expected).abs() < 0.01, "{distance}");
    }
}
