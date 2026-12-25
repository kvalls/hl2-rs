//! trigger_push, trigger_remove and trigger_waterydeath, after @OrbitalMan's tests in PR #5.
use super::*;
use crate::entities::brush_triggers::{PlayerPush, WATERY_DEATH_SOUNDS};
use crate::object_orders::Order;
use crate::sounds::PatchOp;

const TICK: f32 = 0.015;
const FAR: Vec3 = Vec3::new(200., 0., 0.);

/// Triggers of a 64-unit cube around the origin (model *1), and other things.
fn box_world(entities: Vec<Entity>) -> World {
    let (mins, maxs) = (Vec3::splat(-32.), Vec3::splat(32.));
    World {
        entities,
        brush_models: vec![modkit_core::BrushModel {
            id: 1,
            brushes: vec![modkit_core::Brush::cuboid(mins, maxs, 1)],
            mins,
            maxs,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn trigger(class: &str, keys: &[(&str, &str)]) -> Entity {
    let keys: Vec<_> = [("model", "*1")].iter().chain(keys).copied().collect();
    entity(class, "trigger", &keys)
}

#[test]
fn a_push_carries_the_player_along_its_direction_while_he_is_inside() {
    let keys = [
        ("spawnflags", "257"), // the player, also on a ladder
        ("speed", "250"),
        ("pushdir", "0 90 0"),
    ];
    let world = box_world(vec![trigger("trigger_push", &keys)]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, TICK);
    let push = scene.trains.player_push;
    assert!(push.base.distance(Vec3::Y * 250.) < 1e-3 && push.ladder);
    assert_eq!(push.impulse, Vec3::ZERO);
    // It turns with the trigger.
    scene.states[0].rotation = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.trains.player_push.base.distance(-Vec3::X * 250.) < 1e-3);
    scene.tick(&world, FAR, TICK);
    assert_eq!(scene.trains.player_push, PlayerPush::default());
}

#[test]
fn a_push_that_works_once_gives_its_speed_and_is_gone() {
    let keys = [
        ("spawnflags", "129"),
        ("speed", "0"), // means 100
        ("pushdir", "-90 0 0"),
    ];
    let world = box_world(vec![trigger("trigger_push", &keys)]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.trains.player_push.impulse.distance(Vec3::Z * 100.) < 1e-3);
    assert!(scene.states[0].killed);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert_eq!(scene.trains.player_push, PlayerPush::default());
}

#[test]
fn a_push_moves_objects_only_while_they_move() {
    let world = box_world(vec![
        trigger("trigger_push", &[("spawnflags", "8"), ("speed", "150")]),
        entity("prop_physics", "crate", &[("origin", "0 0 0")]),
    ]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, FAR, TICK);
    let push = Order::Push {
        velocity: Vec3::X * 150.,
        once: false,
    };
    assert_eq!(std::mem::take(&mut scene.trains.object_orders), [(1, push)]);
    scene.tick(&world, FAR, TICK);
    assert!(scene.trains.object_orders.is_empty(), "it lies still");
    scene.states[1].origin.x += 1.;
    scene.tick(&world, FAR, TICK);
    assert_eq!(scene.trains.object_orders, [(1, push)]);
}

#[test]
fn trigger_remove_takes_what_passes_its_filters() {
    let world = box_world(vec![
        trigger("trigger_remove", &[("spawnflags", "9")]),
        entity("prop_physics", "debris", &[("origin", "0 0 0")]),
        entity("npc_citizen", "man", &[("origin", "0 0 0")]),
    ]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.states[1].killed);
    assert!(!scene.states[2].killed, "no characters with these flags");
}

fn leeches(others: Vec<Entity>) -> World {
    let mut entities = vec![trigger("trigger_waterydeath", &[("spawnflags", "15")])];
    entities.extend(others);
    box_world(entities)
}

/// What the player at the origin is bitten for in so many ticks.
fn bites(world: &World, scene: &mut Scene, ticks: usize) -> Vec<f32> {
    let mut bites = Vec::new();
    for _ in 0..ticks {
        scene.tick(world, Vec3::ZERO, TICK);
        bites.extend(scene.player_damage.drain(..).map(|info| info.amount));
    }
    bites
}

#[test]
fn leeches_bite_harder_and_harder_until_he_is_out() {
    let world = leeches(vec![entity("prop_dynamic", "decor", &[])]);
    let mut scene = Scene::new(&world);
    let heard = |scene: &Scene, op: PatchOp| {
        let plays = |name| (scene.sounds.iter()).any(|s| s.name == name && s.patch == Some(op));
        WATERY_DEATH_SOUNDS.into_iter().all(plays)
    };
    let (volume, pitch, seconds) = (1., 100., 0.5);
    assert!(bites(&world, &mut scene, 1).is_empty(), "he is warned");
    assert!(heard(&scene, PatchOp::Play { volume, pitch }));
    let first = bites(&world, &mut scene, 200);
    assert_eq!(first, [2., 4., 6., 8., 10., 12., 14., 15., 15.]);
    assert!(scene.entity_damage.is_empty(), "furniture is not eaten");
    scene.tick(&world, FAR, TICK);
    assert!(heard(&scene, PatchOp::FadeOut { seconds }));
    assert_eq!(bites(&world, &mut scene, 25), [2.], "from the start again");
    // The skill does not scale it: PlayerDamage takes half of anything on the easiest setting.
    scene.skill.level = 1;
    assert_eq!(bites(&world, &mut scene, 21), [4. / 0.5]);
    scene.sounds.clear();
    scene.player_dead = true;
    assert!(bites(&world, &mut scene, 30).is_empty());
    assert!(heard(&scene, PatchOp::FadeOut { seconds }));
}

#[test]
fn somebody_else_in_the_water_makes_the_leeches_hungrier() {
    let world = leeches(vec![entity(
        "npc_metropolice",
        "cop",
        &[("origin", "0 0 0")],
    )]);
    let mut scene = Scene::new(&world);
    // m_flPainValue is one for all, and others get the most at once.
    assert_eq!(bites(&world, &mut scene, 65), [2., 15., 15.]);
    let cop = std::mem::take(&mut scene.entity_damage);
    let target = crate::projectiles::DamageTarget::Entity(1);
    assert!(cop.len() == 3 && cop.iter().all(|b| b.amount == 15. && b.target == target));
}
