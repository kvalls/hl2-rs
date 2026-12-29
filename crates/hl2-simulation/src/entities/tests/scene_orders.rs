//! GENERIC events: what a scene orders its actors to do (`choreography::events`).
use super::scenes::choreography;
use super::*;
use crate::attention::Target;

/// A scene that gives its actor `orders` (what, and at what) from the start on, for a second.
fn ordered(orders: &[(&str, &str)]) -> (World, Scene) {
    let world = World {
        entities: vec![
            entity("logic_choreographed_scene", "scene", &[]),
            entity("npc_metropolice", "actor", &[]),
            entity("info_target", "mark", &[("origin", "0 100 0")]),
        ],
        ..Default::default()
    };
    let events = orders
        .iter()
        .map(|(what, _)| (EventType::Generic, 0., *what));
    let mut data = Arc::unwrap_or_clone(choreography(&events.collect::<Vec<_>>()));
    data.actors.push(source_assets::scenes::Actor {
        name: "actor".into(),
        channels: Vec::new(),
    });
    for (event, (_, at)) in data.events.iter_mut().zip(orders) {
        event.actor = Some(0);
        event.end = Some(1.);
        event.parameters[1] = (*at).into();
    }
    let mut scene = Scene::new(&world);
    scene.install_choreography(0, Arc::new(data));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.);
    scene.tick(&world, Vec3::ZERO, 0.015);
    (world, scene)
}

#[test]
fn an_actor_blinks_when_a_scene_says_so() {
    let (world, mut scene) = ordered(&[("AI_BLINK", "")]);
    scene.tick(&world, Vec3::ZERO, 0.03);
    let lids = scene.actor_flex_values(1)["blink"];
    assert!(lids > 0.9, "{lids}");
    scene.tick(&world, Vec3::ZERO, 0.2);
    assert!(!scene.actor_flex_values(1).contains_key("blink"));
    assert!(scene.diagnostics.unsupported.is_empty());
}

#[test]
fn a_gun_points_where_a_scene_says_as_long_as_it_says_so() {
    let (world, mut scene) = ordered(&[("AI_AIM", "mark"), ("AI_AIM", "nobody")]);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.scene_actors.aims[&1].1, Target::Entity(2));
    let way = scene.told_aim(&world, 1).expect("the event runs");
    assert!(way.abs_diff_eq(Vec3::new(0., 100., -64.), 1e-3), "{way}");
    let lacks = &scene.diagnostics.unsupported;
    assert_eq!(lacks["logic_choreographed_scene.AI_AIM:missing-target"], 1);
    scene.tick(&world, Vec3::ZERO, 1.1);
    scene.tick(&world, Vec3::ZERO, 0.1);
    assert_eq!(scene.told_aim(&world, 1), None);
}

#[test]
fn what_an_actor_cannot_be_told_is_named() {
    let (_, scene) = ordered(&[("AI_HOLSTER", ""), ("AI_RANDOMFACEFLEX", "")]);
    let message = (1, "ai_holster".to_owned(), String::new(), 0);
    assert!(scene.ai_inputs.contains(&message));
    let lacks = &scene.diagnostics.unsupported;
    assert_eq!(lacks["logic_choreographed_scene.actor-event:Generic"], 1);
}

#[test]
fn whom_the_map_kills_is_his_own_attacker() {
    let world = World {
        entities: vec![entity("npc_citizen", "citizen", &[])],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.send(0, "SetHealth", "0");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let by = scene.entity_damage.iter().map(|damage| damage.attacker);
    let himself = crate::projectiles::Attacker::Entity(0);
    assert_eq!(by.collect::<Vec<_>>(), [himself]);
}
