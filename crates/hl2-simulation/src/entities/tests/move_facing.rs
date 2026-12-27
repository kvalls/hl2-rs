use super::*;
use crate::entities::MoveFacing;
use crate::npc::{GoalKey, MotorStep, AI_SCENE};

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
fn step(point: Vec3, zombie: bool, _faces_path: bool) -> Scene {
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
        let motor_step = MotorStep {
            feet: Vec3::ZERO,
            yaw_degrees: 0.,
            animation: Some(("walk", 0.)),
            progress: false.into(),
            yaw_speed: 450.,
            facing: None,
            stride: None,
        };
        scene.apply_motor_step(key, &motor_step);
    }
    scene
}

#[test]
fn a_target_turns_a_walking_ai_body_with_move_yaw() {
    let target = Vec3::Y * 100.;
    let scene = step(target, false, false);
    assert!((yaw(&scene) - 90.).abs() < 0.01);
    assert!((legs(&scene) + 90.).abs() < 0.01);
}

#[test]
fn a_zombie_turns_to_a_near_enemy_by_its_distance() {
    for (distance, expected) in [(100., 90.), (192., 45.), (300., 0.)] {
        let scene = step(Vec3::Y * distance, true, false);
        assert!((yaw(&scene) - expected).abs() < 0.01, "{distance}");
    }
}
