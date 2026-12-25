use super::*;
use crate::player_damage::{DMG_BULLET, DMG_CLUB};
use crate::projectiles::DamageTarget;
use glam::Vec3;

/// A named breakable whose outputs mark what fired, and a counter that shows the health share.
pub(super) fn scene(class: &str, pairs: &[(&str, &str)]) -> (World, Scene, Physics) {
    let entity = |pairs: &[(&str, &str)]| Entity {
        properties: pairs.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
    };
    let mut own = vec![
        ("classname", class),
        ("targetname", "crate"),
        ("OnBreak", "broken,Add,1,0,-1"),
        ("OnHealthChanged", "share,SetValue,,0,-1"),
        ("OnDamaged", "damaged,Add,1,0,-1"),
    ];
    own.extend(pairs);
    let mut world = World::default();
    world.entities.push(entity(&own));
    for name in ["broken", "share", "damaged"] {
        world.entities.push(entity(&[
            ("classname", "math_counter"),
            ("targetname", name),
            ("max", "0"),
        ]));
    }
    let data = PropData {
        health: 20.,
        ..FUNC_BREAKABLE_DAMAGE
    };
    world.brush_prop_data.insert(3, data);
    let (scene, physics) = (Scene::new(&world), Physics::new(&world));
    (world, scene, physics)
}

/// The counters' values: breaks, health share, damage seen.
pub(super) fn seen(scene: &Scene) -> [f32; 3] {
    [1, 2, 3].map(|id| scene.states[id].value)
}

pub(super) fn send(
    world: &World,
    scene: &mut Scene,
    physics: &mut Physics,
    input: &str,
    value: &str,
) {
    assert!(scene.send_named("crate", input, value, 0.));
    for _ in 0..3 {
        scene.tick(world, Vec3::splat(9999.), 0.015);
        Inventory::default().apply_projectile_damage(Vec::new(), world, scene, physics);
    }
}

pub(super) fn hit(
    world: &World,
    scene: &mut Scene,
    physics: &mut Physics,
    (amount, kind): (f32, u32),
) {
    let damage = Damage {
        target: DamageTarget::Entity(0),
        amount,
        kind,
        dissolve: false,
        direction: Vec3::X,
        origin: Vec3::ZERO,
        attacker: Attacker::Player,
    };
    Inventory::default().apply_projectile_damage(vec![damage], world, scene, physics);
    for _ in 0..3 {
        scene.tick(world, Vec3::splat(9999.), 0.015);
    }
}

#[test]
fn break_takes_out_even_what_damage_cannot() {
    for pairs in [
        &[("health", "50"), ("material", "1")][..],
        &[("health", "50"), ("spawnflags", "1")],
        &[],
    ] {
        for class in ["func_breakable", "func_physbox"] {
            let (world, mut scene, mut physics) = scene(class, pairs);
            send(&world, &mut scene, &mut physics, "Break", "");
            assert!(scene.states[0].killed, "{class} {pairs:?}");
            assert_eq!(seen(&scene), [1., 0., 0.], "{class} {pairs:?}");
            assert!(!scene.prop_breaks.is_empty() || world.brush_models.is_empty());
            assert!(!scene.sounds.is_empty(), "{class} {pairs:?}");
        }
    }
    let (world, mut scene, mut physics) = scene("func_breakable", &[("material", "7")]);
    send(&world, &mut scene, &mut physics, "Break", "");
    assert!(!scene.states[0].killed, "unbreakable glass");
}

#[test]
fn an_output_that_breaks_it_again_does_nothing() {
    let own = [("health", "5"), ("OnBreak", "crate,Break,,0,-1")];
    let (world, mut scene, mut physics) = scene("func_breakable", &own);
    send(&world, &mut scene, &mut physics, "Break", "");
    assert!(scene.states[0].killed);
    assert_eq!(seen(&scene)[0], 1.);
}

#[test]
fn health_inputs_report_the_share_and_break_at_none() {
    let own = [("health", "40"), ("material", "1")];
    let (world, mut scene, mut physics) = scene("func_breakable", &own);
    for (input, value, share) in [
        ("RemoveHealth", "10", 0.75),
        ("AddHealth", "5", 0.875),
        ("SetHealth", "80", 1.),
        ("SetHealth", "10", 0.25),
    ] {
        send(&world, &mut scene, &mut physics, input, value);
        assert_eq!(seen(&scene), [0., share, 0.], "{input} {value}");
    }
    send(&world, &mut scene, &mut physics, "RemoveHealth", "10");
    assert!(scene.states[0].killed);
    assert_eq!(seen(&scene), [1., 0., 0.]);
}

#[test]
fn damage_needs_health_and_no_trigger_only_flag() {
    for pairs in [
        &[("material", "1")][..],
        &[("health", "5"), ("spawnflags", "1")],
        &[("health", "5"), ("material", "7")],
        &[("health", "5"), ("minhealthdmg", "600")],
    ] {
        let (world, mut scene, mut physics) = scene("func_breakable", pairs);
        hit(&world, &mut scene, &mut physics, (500., DMG_CLUB));
        assert!(!scene.states[0].killed, "{pairs:?}");
        assert_eq!(seen(&scene), [0.; 3], "{pairs:?}");
    }
    // Health given later counts: the entity can be hurt from then on.
    let (world, mut scene, mut physics) = scene("func_breakable", &[("material", "1")]);
    send(&world, &mut scene, &mut physics, "SetHealth", "5");
    assert!(!scene.states[0].killed);
    hit(&world, &mut scene, &mut physics, (10., DMG_BULLET));
    assert!(scene.states[0].killed);
}

#[test]
fn damage_takes_whole_points_and_prop_data_sets_the_health() {
    let own = [("health", "1"), ("propdata", "3"), ("material", "1")];
    let (world, mut scene, mut physics) = scene("func_breakable", &own);
    hit(&world, &mut scene, &mut physics, (9., DMG_BULLET));
    // 20 - 4.5 is 15 whole points.
    assert_eq!(seen(&scene), [0., 0.75, 0.]);
    hit(&world, &mut scene, &mut physics, (10., DMG_CLUB));
    assert!(scene.states[0].killed);
    assert_eq!(seen(&scene)[0], 1.);
}

#[test]
fn a_physbox_reports_damage_that_cannot_hurt_it() {
    let (world, mut scene, mut physics) = scene("func_physbox", &[("material", "1")]);
    hit(&world, &mut scene, &mut physics, (500., DMG_CLUB));
    assert!(!scene.states[0].killed);
    assert_eq!(seen(&scene), [0., 0., 1.]);
}

#[test]
fn a_board_that_sets_its_health_when_hurt_breaks_at_the_second_hit() {
    // The 26 boards of d1_canals_01.
    let own = [
        ("health", "40"),
        ("OnHealthChanged", "crate,SetHealth,1,0,-1"),
    ];
    let (world, mut scene, mut physics) = scene("prop_physics", &own);
    hit(&world, &mut scene, &mut physics, (5., DMG_CLUB));
    assert_eq!((scene.states[0].value, scene.states[0].killed), (1., false));
    hit(&world, &mut scene, &mut physics, (5., DMG_CLUB));
    assert!(scene.states[0].killed);
}
