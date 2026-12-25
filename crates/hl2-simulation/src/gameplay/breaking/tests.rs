use crate::entities::Scene;
use crate::gameplay::Inventory;
use crate::physics::Physics;
use crate::projectiles::{Attacker, Damage, DamageTarget};
use glam::Vec3;
use modkit_core::{Entity, World};

fn entity(keys: &[(&str, &str)]) -> Entity {
    let own = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
    Entity {
        properties: keys.iter().map(own).collect(),
    }
}

/// A relay whose connections are what a map would send, then `props`.
fn scene(relay: &[&str], props: Vec<Entity>) -> (World, Scene, Physics) {
    let mut keys = vec![("classname", "logic_relay"), ("targetname", "relay")];
    keys.extend(relay.iter().map(|output| ("OnTrigger", *output)));
    let mut entities = vec![entity(&keys)];
    entities.extend(props);
    let world = World {
        entities,
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    (world, scene, physics)
}

/// The inputs under way arrive, this tick's damage is done, and what it sends arrives as well.
fn step((world, scene, physics): (&World, &mut Scene, &mut Physics), hits: Vec<Damage>) {
    (0..3).for_each(|_| scene.tick(world, Vec3::ZERO, 0.015));
    Inventory::default().apply_projectile_damage(hits, world, scene, physics);
    (0..3).for_each(|_| scene.tick(world, Vec3::ZERO, 0.015));
}

fn hit(id: usize, amount: f32) -> Damage {
    Damage {
        target: DamageTarget::Entity(id),
        amount,
        kind: crate::player_damage::DMG_CRUSH,
        dissolve: false,
        direction: Vec3::X,
        origin: Vec3::ZERO,
        attacker: Attacker::Player,
    }
}

const COUNTER: &[(&str, &str)] = &[("classname", "math_counter"), ("targetname", "count")];

#[test]
fn an_input_breaks_a_prop_and_the_map_hears_of_it_once() {
    let board = [
        ("classname", "prop_physics"),
        ("targetname", "arrest_boards"),
        ("health", "10"),
        ("ExplodeDamage", "50"),
        ("OnBreak", "count,Add,1,0,-1"),
    ];
    let twice = &["arrest_boards,Break,,0,-1", "arrest_boards,Break,,0,-1"];
    let (world, mut scene, mut physics) = scene(twice, vec![entity(&board), entity(COUNTER)]);
    scene.fire(0, "OnTrigger", usize::MAX);
    step((&world, &mut scene, &mut physics), vec![]);
    assert!(scene.states[1].killed);
    assert_eq!(scene.states[2].value, 1.);
    // Its own explosion: the attacker is the prop itself.
    assert_eq!(scene.prop_explosions.len(), 1);
    assert_eq!(scene.prop_explosions[0].4, Attacker::Entity(1));
}

#[test]
fn a_board_that_sets_its_health_when_hurt_breaks_at_the_second_hit() {
    // The 26 boards of d1_canals_01.
    let board = [
        ("classname", "prop_physics"),
        ("targetname", "board2"),
        ("health", "40"),
        ("OnHealthChanged", "board2,SetHealth,1,0,-1"),
    ];
    let (world, mut scene, mut physics) = scene(&[], vec![entity(&board)]);
    step((&world, &mut scene, &mut physics), vec![hit(1, 5.)]);
    assert_eq!((scene.states[1].value, scene.states[1].killed), (1., false));
    step((&world, &mut scene, &mut physics), vec![hit(1, 5.)]);
    assert!(scene.states[1].killed);
}

#[test]
fn health_goes_up_and_down_by_input_and_breaks_at_none() {
    let relay = &["box,AddHealth,5,0,-1", "box,RemoveHealth,9,0,-1"];
    let crate_box = [
        ("classname", "prop_physics"),
        ("targetname", "box"),
        ("health", "10"),
    ];
    let (world, mut scene, mut physics) = scene(relay, vec![entity(&crate_box)]);
    scene.fire(0, "OnTrigger", usize::MAX);
    step((&world, &mut scene, &mut physics), vec![]);
    assert_eq!((scene.states[1].value, scene.states[1].killed), (6., false));
    scene.breakable_input(&world, 1, ("removehealth", 6.), usize::MAX);
    step((&world, &mut scene, &mut physics), vec![]);
    assert!(scene.states[1].killed);
}

#[test]
fn a_brush_that_only_an_input_breaks_takes_no_damage() {
    let grate = [
        ("classname", "func_breakable"),
        ("targetname", "grate"),
        ("health", "20"),
        ("spawnflags", "1"),
    ];
    let hollow = [("classname", "func_physbox"), ("health", "0")];
    let relay = &["grate,Break,,0,-1"];
    let (world, mut scene, mut physics) = scene(relay, vec![entity(&grate), entity(&hollow)]);
    step(
        (&world, &mut scene, &mut physics),
        vec![hit(1, 500.), hit(2, 500.)],
    );
    assert!(!scene.states[1].killed && !scene.states[2].killed);
    scene.fire(0, "OnTrigger", usize::MAX);
    step((&world, &mut scene, &mut physics), vec![]);
    assert!(scene.states[1].killed);
}
