use super::Transfer;
use crate::{ai::runtime::AiRuntime, entities::Scene, physics::Physics};
use glam::Vec3;
use modkit_core::{Brush, BrushModel, Entity, Plane, World};

fn entity(class: &str, name: &str, origin: &str, fields: &[(&str, &str)]) -> Entity {
    Entity {
        properties: [
            ("classname", class),
            ("targetname", name),
            ("origin", origin),
        ]
        .into_iter()
        .chain(fields.iter().copied())
        .map(|(k, v)| (k.into(), v.into()))
        .collect(),
    }
}

fn map(name: &str, landmark: &str) -> World {
    World {
        name: name.into(),
        entities: vec![entity("info_landmark", "exit", landmark, &[])],
        ..Default::default()
    }
}

fn volume(world: &mut World, name: &str, origin: &str) {
    world.entities.push(entity(
        "trigger_transition",
        name,
        origin,
        &[("model", "*1")],
    ));
    if world.brush_models.is_empty() {
        world.brush_models.push(BrushModel {
            id: 1,
            brushes: vec![Brush {
                planes: [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z]
                    .map(|normal| Plane {
                        normal,
                        distance: 8.,
                    })
                    .into(),
                contents: 1,
            }],
            ..Default::default()
        });
    }
}

fn snapshot(world: &World, visible: Option<bool>) -> Transfer {
    Transfer::capture(
        world,
        &Scene::new(world),
        &AiRuntime::new(world, None),
        &Physics::default(),
        "EXIT",
        |_, _| visible,
    )
    .unwrap()
}

#[test]
fn landmark_visibility_intersects_the_union_of_live_matching_volumes() {
    let mut world = map("a", "0 0 0");
    for (name, origin) in [
        ("first", "0 0 0"),
        ("edge", "120 0 0"),
        ("outside", "200 0 0"),
    ] {
        world
            .entities
            .push(entity("npc_citizen", name, origin, &[]));
    }
    let selected = |w: &World, pvs| {
        let mut target = map("b", "0 0 0");
        snapshot(w, pvs).prepare(&mut target);
        target.entities[1..]
            .iter()
            .map(|e| e.get("targetname").unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert!(selected(&world, None).is_empty());
    assert_eq!(selected(&world, Some(true)).len(), 3);
    volume(&mut world, "exit", "0 0 0");
    volume(&mut world, "Exit", "100 0 0");
    volume(&mut world, "other", "200 0 0");
    assert_eq!(selected(&world, None), ["first", "edge"]);
    assert!(selected(&world, Some(false)).is_empty());
    let mut missing = World::default();
    snapshot(&world, Some(true)).prepare(&mut missing);
    assert!(missing.entities.is_empty());
    assert!(Transfer::capture(
        &missing,
        &Scene::new(&missing),
        &AiRuntime::new(&missing, None),
        &Physics::default(),
        "exit",
        |_, _| Some(true)
    )
    .is_none());
}

#[test]
fn live_companion_rebinds_squad_equipment_and_health_without_old_handles() {
    let mut old = map("a", "10 20 30");
    old.entities.push(entity(
        "npc_citizen",
        "scout",
        "12 24 32",
        &[
            ("additionalequipment", "weapon_smg1"),
            ("OnDeath", "old,Kill,,0,-1"),
        ],
    ));
    for class in ["npc_barney", "npc_alyx", "npc_citizen", "npc_combine_s"] {
        old.entities.push(entity(class, "skip", "0 0 0", &[]));
    }
    let mut scene = Scene::new(&old);
    scene.states[1].origin = Vec3::new(20., 23., 39.);
    scene.states[1].value = 17.;
    scene.npc_max_health.insert(1, 90.);
    scene.states[2].killed = true;
    scene.states[3].visible = false;
    scene.states[4].corpse = true;
    let mut ai = AiRuntime::new(&old, None);
    let actor = ai.actors.get_mut(&1).unwrap();
    actor.squad = Some("player_squad".into());
    actor.weapon.as_mut().unwrap().clip1 = 7;
    actor.npc.enemy = Some(5);
    let snapshot = Transfer::capture(&old, &scene, &ai, &Physics::default(), "exit", |_, _| {
        Some(true)
    })
    .unwrap();
    let mut new = map("b", "100 200 300");
    new.entities
        .push(entity("info_target", "old", "0 0 0", &[]));
    let arrivals = snapshot.prepare(&mut new);
    let mut next = Scene::new(&new);
    let mut next_ai = AiRuntime::new(&new, None);
    arrivals.restore(&new, &mut next, &mut next_ai, &mut Physics::default());
    assert_eq!(new.entities.len(), 3);
    assert_eq!(next.arrivals[&2], ("a".into(), 1));
    assert_eq!(next.states[2].origin, Vec3::new(110., 203., 309.));
    assert_eq!(next.states[2].value, 17.);
    assert_eq!(next.npc_max_health[&2], 90.);
    assert_eq!(next_ai.squads["player_squad"].members, [2]);
    assert_eq!(next_ai.actors[&2].npc.enemy, None);
    assert_eq!(next_ai.weapon_class(2).as_deref(), Some("weapon_smg1"));
    assert_eq!(next_ai.actors[&2].weapon.as_ref().unwrap().clip1, 7);
    assert_eq!(new.entities[2].get("OnDeath"), None);
}

fn props(world: &World) -> Physics {
    let mut physics = Physics::default();
    for (id, e) in world
        .entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.class() == "prop_physics")
    {
        let rotation = crate::physics::angles(
            e.get("angles")
                .and_then(modkit_core::parse_vec3)
                .unwrap_or_default(),
        );
        let handle = physics.add_prop_body(
            world,
            "box",
            Vec3::splat(4.),
            e.origin(),
            rotation,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        physics.bind_projectile_entity(handle, id);
    }
    physics
}

#[test]
fn same_named_props_round_trip_with_live_motion_damage_and_stable_identity() {
    let mut a = map("a", "0 0 0");
    a.entities.push(entity(
        "prop_physics",
        "boxes",
        "1 2 3",
        &[("angles", "0 45 0"), ("hammerid", "21")],
    ));
    a.entities.push(entity(
        "prop_physics",
        "boxes",
        "40 0 0",
        &[("hammerid", "22")],
    ));
    let mut scene = Scene::new(&a);
    scene.states[1].value = 8.;
    let mut physics = props(&a);
    let handle = physics.entity_body(1).unwrap();
    let v = Vec3::new(10., 20., 30.);
    let spin = Vec3::new(0., 17., 90.);
    physics.set_body_velocity(handle, v, spin);
    physics.disable_motion(2, crate::physics::motion::Hold::default());
    let mut b = map("b", "100 0 0");
    b.entities.push(entity(
        "prop_physics",
        "boxes",
        "700 0 0",
        &[("hammerid", "21")],
    ));
    let arrivals = Transfer::capture(
        &a,
        &scene,
        &AiRuntime::new(&a, None),
        &physics,
        "exit",
        |_, _| Some(true),
    )
    .unwrap()
    .prepare(&mut b);
    let mut scene_b = Scene::new(&b);
    let mut ai_b = AiRuntime::new(&b, None);
    let mut physics_b = props(&b);
    arrivals.restore(&b, &mut scene_b, &mut ai_b, &mut physics_b);
    assert_eq!(b.entities.len(), 4);
    assert_eq!(scene_b.states[2].value, 8.);
    let body = physics_b
        .body_state(physics_b.entity_body(2).unwrap())
        .unwrap();
    assert!(body.position.abs_diff_eq(Vec3::new(101., 2., 3.), 0.001));
    assert!(body
        .rotation
        .abs_diff_eq(physics.body_state(handle).unwrap().rotation, 0.001));
    assert!(body.velocity.abs_diff_eq(v, 0.001));
    assert!(body.local_angular_degrees.abs_diff_eq(spin, 0.001));
    assert!(physics_b.is_motion_disabled(3));
    scene_b.states[2].value = 5.;
    let back = Transfer::capture(&b, &scene_b, &ai_b, &physics_b, "exit", |low, _| {
        Some(low.x < 500.)
    })
    .unwrap()
    .prepare(&mut a);
    let mut returned = Scene::new(&a);
    back.restore(
        &a,
        &mut returned,
        &mut AiRuntime::new(&a, None),
        &mut props(&a),
    );
    assert_eq!(a.entities.len(), 3);
    assert_eq!(returned.states[1].value, 5.);
    assert_eq!(returned.arrivals[&2], ("a".into(), 2));
}

#[test]
fn globals_require_compatible_destination_and_story_companions_keep_local_outputs() {
    let mut a = map("a", "0 0 0");
    a.entities.push(entity(
        "npc_alyx",
        "ally",
        "8 4 0",
        &[("globalname", "guide")],
    ));
    a.entities
        .push(entity("npc_barney", "guard", "12 0 0", &[]));
    let mut b = map("b", "10 0 0");
    b.entities.push(entity(
        "npc_barney",
        "Guard",
        "100 0 0",
        &[("OnDeath", "local,Trigger,,0,-1"), ("globalname", "guide")],
    ));
    b.entities.push(entity(
        "npc_barney",
        "Guard",
        "110 0 0",
        &[("OnDeath", "local,Trigger,,0,-1")],
    ));
    snapshot(&a, Some(true)).prepare(&mut b);
    assert_eq!(b.entities.len(), 3);
    assert_eq!(b.entities[2].origin().x, 22.);
    assert_eq!(b.entities[2].get("OnDeath"), Some("local,Trigger,,0,-1"));
    b.entities.push(entity(
        "npc_alyx",
        "guide_local",
        "50 0 0",
        &[("globalname", "GUIDE")],
    ));
    snapshot(&a, Some(true)).prepare(&mut b);
    assert_eq!(b.entities.len(), 4);
    assert_eq!(b.entities[3].origin().x, 18.);
    assert_eq!(b.entities[3].get("targetname"), Some("guide_local"));
}

#[test]
fn returning_actor_leaves_the_startup_template_without_spawning_other_children() {
    let mut old = map("a", "0 0 0");
    old.entities
        .push(entity("npc_barney", "guard", "1 2 3", &[]));
    let mut new = map("b", "100 0 0");
    new.entities
        .push(entity("npc_barney", "guard", "0 0 0", &[]));
    new.entities
        .push(entity("npc_citizen", "reserve", "0 0 0", &[]));
    new.entities.push(entity(
        "point_template",
        "startup",
        "0 0 0",
        &[("Template01", "guard"), ("Template02", "reserve")],
    ));
    let arrivals = snapshot(&old, Some(true)).prepare(&mut new);
    let mut scene = Scene::with_campaign(&new, crate::entities::MapLoad::Transition);
    assert!(scene.template_pending(1));
    arrivals.restore(
        &new,
        &mut scene,
        &mut AiRuntime::new(&new, None),
        &mut Physics::default(),
    );
    assert!(!scene.template_pending(1));
    assert!(scene.states[1].is_visible());
    assert_eq!(scene.states[1].origin.x, 101.);
    assert!(scene.template_pending(2) && scene.states[2].killed);
}
