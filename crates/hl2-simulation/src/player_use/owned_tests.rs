//! The chargers and ammo crates of the canal maps: the Use search finds them from where a player
//! can stand, and they give what they should.
use super::{UseTarget, UseView};
use crate::{
    entities::Scene,
    gameplay::{Inventory, Weapon},
    grab,
    physics::Physics,
    skill::Skill,
};
use glam::Vec3;
use modkit_core::World;
use source_assets::vpk::Vfs;
use std::collections::BTreeMap;

const TICK: f32 = 0.015;

fn load(vfs: &Vfs, map: &str) -> (World, Scene, Physics) {
    let bytes = vfs.read(&format!("maps/{map}.bsp")).unwrap().unwrap();
    let mut world = source_assets::bsp::Bsp::parse(&bytes)
        .and_then(|bsp| bsp.world(map))
        .unwrap();
    source_assets::models::append_models(&mut world, vfs);
    let mut scene = Scene::new(&world);
    let config = vfs.read("cfg/skill.cfg").unwrap().unwrap();
    scene.skill = Skill::parse(&String::from_utf8_lossy(&config), 2);
    let mut physics = Physics::new(&world);
    physics.tick(TICK);
    (world, scene, physics)
}

/// A view 40 to 70 units off that finds `id`, if the search finds it from anywhere around.
fn found(world: &World, scene: &Scene, physics: &Physics, id: usize) -> Option<UseTarget> {
    let middle = grab::center(physics, id).unwrap_or(scene.states[id].origin);
    let turns = (0..16).map(|i| i as f32 * std::f32::consts::TAU / 16.);
    let ways = turns.flat_map(|yaw| [0., 0.5].map(|z| Vec3::new(yaw.cos(), yaw.sin(), z)));
    let eyes = ways.flat_map(|way| [40., 70.].map(|far| (middle + way * far, -way.normalize())));
    eyes.filter(|(eye, forward)| physics.impact_ray(*eye, *forward, 1.).is_none())
        .filter_map(|(eye, forward)| {
            let view = UseView::new(eye, forward, eye - Vec3::Z * 64., false);
            scene.find_use(world, physics, &view)
        })
        .find(|found| found.entity == id)
}

fn placed(world: &World, class: &str) -> Vec<usize> {
    let entities = world.entities.iter().enumerate();
    let own = entities.filter(|(_, e)| e.class() == class);
    own.map(|(id, _)| id).collect()
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_canal_chargers_fill_the_player_up() {
    let root = source_assets::install::discover().unwrap();
    let vfs = Vfs::mount(&root).unwrap();
    for (map, class, count) in [
        ("d1_canals_01", "item_healthcharger", 3),
        ("d1_canals_08", "item_suitcharger", 1),
    ] {
        let (world, mut scene, physics) = load(&vfs, map);
        let ids = placed(&world, class);
        assert_eq!(ids.len(), count, "{map}");
        for id in ids {
            let found = found(&world, &scene, &physics, id);
            assert!(found.is_some_and(|found| found.held), "{map} {id}");
            let mut inventory = Inventory::default();
            (inventory.health, inventory.suit) = (50., true);
            // One point each 0.1 s that the key is held; a tenth of a second is 7 ticks.
            for tick in 0..70 {
                scene.use_charger(&world, id, &mut inventory, tick == 0);
                scene.tick(&world, Vec3::splat(-16000.), TICK);
            }
            let gained = (inventory.health - 50.) + inventory.armor;
            assert!((9. ..=11.).contains(&gained), "{map} {id}: {gained}");
        }
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_canal_ammo_crate_opens_and_fills_the_guns() {
    let root = source_assets::install::discover().unwrap();
    let vfs = Vfs::mount(&root).unwrap();
    let (world, mut scene, physics) = load(&vfs, "d1_canals_05");
    let id = placed(&world, "item_ammo_crate")[0];
    assert!(found(&world, &scene, &physics, id).is_some());
    let smg = Weapon {
        class: "weapon_smg1".into(),
        ammo_type: "SMG1".into(),
        ammo_max: 225,
        magazine: 45,
        ..Default::default()
    };
    let weapons = BTreeMap::from([("weapon_smg1".to_owned(), smg)]);
    let mut inventory = Inventory::default();
    let full = scene.bodygroup(&world, id, 1);
    assert_eq!(full, Some(1), "it shows what is in it");
    assert!(scene.use_ammo_crate(&world, id));
    let mut empty = false;
    for _ in 0..400 {
        scene.tick(&world, Vec3::splat(-16000.), TICK);
        scene.tick_crates(&world, &mut inventory, &weapons);
        empty |= scene.bodygroup(&world, id, 1) == Some(0);
    }
    assert_eq!(inventory.ammo("SMG1"), 225);
    assert!(empty, "what was in it is gone while it is open");
    assert_eq!(scene.states[id].animation, "idle");
    assert_eq!(scene.bodygroup(&world, id, 1), full);
}
