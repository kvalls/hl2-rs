use super::super::tests::{hit, seen, send};
use super::*;
use crate::player_damage::{DMG_BULLET, DMG_CLUB};
use crate::projectiles::{Attacker, DamageTarget};
use glam::Vec3;
use modkit_core::{Entity, ModelInstance, PhysicsSolid, PropData, SurfaceMaterial};

const CLASSES: [&str; 6] = [
    "prop_physics",
    "prop_physics_override",
    "prop_physics_multiplayer",
    "item_item_crate",
    "prop_dynamic",
    "prop_dynamic_override",
];
const KEY: &str = "models/crate.mdl#0";

/// A prop named as [`send`] wants, whose model has `data`; counters for breaks, the health
/// share and OnTakeDamage, then one that counts as an activator.
fn prop(class: &str, pairs: &[(&str, &str)], data: PropData) -> (World, Scene, Physics) {
    let entity = |pairs: &[(&str, &str)]| Entity {
        properties: pairs.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
    };
    let mut own = vec![
        ("classname", class),
        ("targetname", "crate"),
        ("origin", "100 0 24"),
        ("OnBreak", "broken,Add,1,0,-1"),
        ("OnBreak", "!activator,Add,1,0,-1"),
        ("OnHealthChanged", "share,SetValue,,0,-1"),
        ("OnTakeDamage", "damaged,Add,1,0,-1"),
    ];
    own.extend(pairs);
    let mut world = World::default();
    world.entities.push(entity(&own));
    for name in ["broken", "share", "damaged", "someone"] {
        world.entities.push(entity(&[
            ("classname", "math_counter"),
            ("targetname", name),
        ]));
    }
    world.model_instances.push(ModelInstance {
        background: false,
        model: "models/crate.mdl".into(),
        origin: Vec3::new(100., 0., 24.),
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: class.into(),
        solid: true,
        solid_mode: None,
        entity: Some(0),
        look: String::new(),
    });
    world.model_prop_data.insert(KEY.into(), data);
    world.model_physics.insert(
        KEY.into(),
        PhysicsSolid {
            surfaceprop: "wood".into(),
            ..Default::default()
        },
    );
    let wood = SurfaceMaterial {
        break_sound: Some("Wood.Break".into()),
        ..Default::default()
    };
    world.surface_materials.insert("wood".into(), wood);
    let (scene, physics) = (Scene::new(&world), Physics::new(&world));
    (world, scene, physics)
}

fn health(health: f32) -> PropData {
    PropData {
        health,
        ..Default::default()
    }
}

#[test]
fn break_takes_out_every_class_with_or_without_health() {
    for class in CLASSES {
        for points in [0., 20.] {
            let (world, mut scene, mut physics) = prop(class, &[], health(points));
            send(&world, &mut scene, &mut physics, "Break", "");
            assert!(scene.states[0].killed, "{class} {points}");
            assert_eq!(seen(&scene), [1., 0., 0.], "{class} {points}");
            assert_eq!(scene.prop_breaks.len(), 1, "{class}");
            assert!(scene.sounds.iter().any(|s| s.name == "Wood.Break"));
        }
    }
}

#[test]
fn health_inputs_report_the_share_and_break_at_none() {
    for class in CLASSES {
        // An override prop has its own health, not the model's.
        let own = [(
            "health",
            if class.ends_with("_override") {
                "40"
            } else {
                "0"
            },
        )];
        let (world, mut scene, mut physics) = prop(class, &own, health(40.));
        for (input, value, share) in [
            ("RemoveHealth", "10", 0.75),
            ("AddHealth", "5", 0.875),
            ("SetHealth", "80", 1.),
            ("SetHealth", "10", 0.25),
        ] {
            send(&world, &mut scene, &mut physics, input, value);
            assert_eq!(seen(&scene), [0., share, 0.], "{class} {input} {value}");
        }
        send(&world, &mut scene, &mut physics, "RemoveHealth", "10");
        assert!(scene.states[0].killed, "{class}");
        assert_eq!(seen(&scene), [1., 0., 0.], "{class}");
    }
}

#[test]
fn a_prop_without_health_starts_at_none() {
    let start = || prop("prop_physics", &[], health(0.));
    let (world, mut scene, mut physics) = start();
    send(&world, &mut scene, &mut physics, "SetHealth", "0");
    assert!(!scene.states[0].killed);
    send(&world, &mut scene, &mut physics, "SetHealth", "5");
    assert_eq!(seen(&scene), [0., 1., 0.]);
    // It still takes no damage, but reports it.
    hit(&world, &mut scene, &mut physics, (500., DMG_CLUB));
    assert!(!scene.states[0].killed);
    assert_eq!(seen(&scene)[2], 1.);

    let (world, mut scene, mut physics) = start();
    send(&world, &mut scene, &mut physics, "RemoveHealth", "1");
    assert!(scene.states[0].killed);
}

#[test]
fn the_break_names_who_did_it() {
    for class in CLASSES {
        let (world, mut scene, mut physics) = prop(class, &[], health(20.));
        assert!(scene.breakable_input(&world, 0, ("break", 0.), 4));
        finish(&world, &mut scene, &mut physics);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        assert_eq!(scene.states[4].value, 1., "{class}");
    }
    let (world, mut scene, mut physics) = prop("prop_physics", &[], health(20.));
    let damage = Damage {
        target: DamageTarget::Entity(0),
        amount: 50.,
        kind: DMG_CLUB,
        dissolve: false,
        direction: Vec3::X,
        origin: Vec3::ZERO,
        attacker: Attacker::Entity(4),
    };
    let mut inventory = Inventory::default();
    inventory.apply_projectile_damage(vec![damage], &world, &mut scene, &mut physics);
    scene.tick(&world, Vec3::splat(9999.), 0.015);
    assert_eq!(scene.states[4].value, 1., "damage");
}

#[test]
fn damage_reports_the_share_and_respects_the_least_that_counts() {
    let own = [("minhealthdmg", "8")];
    let (world, mut scene, mut physics) = prop("prop_physics", &own, health(40.));
    hit(&world, &mut scene, &mut physics, (7., DMG_CLUB));
    assert_eq!(seen(&scene), [0.; 3]);
    hit(&world, &mut scene, &mut physics, (10., DMG_CLUB));
    assert_eq!(seen(&scene), [0., 0.75, 1.]);
    hit(&world, &mut scene, &mut physics, (30., DMG_BULLET));
    assert!(scene.states[0].killed);
    assert_eq!(seen(&scene), [1., 0., 2.]);
}

#[test]
fn an_output_that_breaks_it_again_does_nothing() {
    let own = [("OnBreak", "crate,Break,,0,-1")];
    let (world, mut scene, mut physics) = prop("prop_physics", &own, health(20.));
    send(&world, &mut scene, &mut physics, "Break", "");
    assert!(scene.states[0].killed);
    assert_eq!(seen(&scene)[0], 1.);
}

#[test]
fn a_broken_item_crate_drops_its_items() {
    let own = [
        ("ItemClass", "item_healthvial"),
        ("ItemCount", "2"),
        ("OnCacheInteraction", "!activator,Add,1,0,-1"),
    ];
    for (input, value) in [("Break", ""), ("SetHealth", "-1"), ("RemoveHealth", "20")] {
        let (world, mut scene, mut physics) = prop("item_item_crate", &own, health(20.));
        send(&world, &mut scene, &mut physics, input, value);
        assert_eq!(scene.crates.spawns.len(), 2, "{input}");
        // What is gone takes no more inputs.
        scene.send_named("crate", "Break", "", 0.);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        finish(&world, &mut scene, &mut physics);
        assert_eq!(scene.crates.spawns.len(), 2, "{input} again");
    }
    let (world, mut scene, mut physics) = prop("item_item_crate", &own, health(20.));
    scene.breakable_input(&world, 0, ("break", 0.), 4);
    finish(&world, &mut scene, &mut physics);
    scene.tick(&world, Vec3::splat(9999.), 0.015);
    assert_eq!(scene.states[4].value, 2., "OnBreak and OnCacheInteraction");
}

#[test]
fn a_broken_explosive_prop_explodes_and_gives_up_its_collision() {
    for class in ["prop_physics", "prop_dynamic"] {
        let data = PropData {
            explosive_damage: Some(80.),
            explosive_radius: Some(200.),
            ..health(20.)
        };
        let (world, mut scene, mut physics) = prop(class, &[], data);
        let before = scene.prop_explosions.len();
        send(&world, &mut scene, &mut physics, "Break", "");
        assert!(scene.states[0].killed);
        assert_eq!(scene.prop_explosions.len(), before + 1, "{class}");
        assert!(!scene.states[0].collides());
    }
}
