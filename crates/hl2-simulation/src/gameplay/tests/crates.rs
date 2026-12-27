//! Supply crates: shots and punts break them, and what they hold falls out. Also props that do not
//! move and brush crates.
use super::super::*;
use crate::ai::spawn::templates;
use crate::entities::PhysGunPickup;
use crate::gibs::Gibs;
use crate::projectiles::Damage;
use modkit_core::{BrushModel, Entity, ModelInstance, PhysicsSolid, PropData, SurfaceMaterial};

const CRATE: &str = "models/items/item_item_crate.mdl";

fn crate_world(keys: &[(&str, &str)]) -> World {
    let mut properties = vec![
        ("classname".into(), "item_item_crate".into()),
        ("origin".into(), "100 0 24".into()),
    ];
    properties.extend(keys.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let mut world = World {
        entities: vec![Entity { properties }],
        ..Default::default()
    };
    world.model_instances.push(ModelInstance {
        background: false,
        model: CRATE.into(),
        origin: Vec3::new(100., 0., 24.),
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: "item_item_crate".into(),
        solid: true,
        solid_mode: None,
        entity: Some(0),
        look: String::new(),
    });
    let key = format!("{CRATE}#0");
    let data = PropData {
        health: 20.,
        ..Default::default()
    };
    world.model_prop_data.insert(key, data);
    world
}

fn settle_damage(world: &World, scene: &mut Scene, physics: &mut Physics) {
    let damage = std::mem::take(&mut scene.entity_damage);
    Inventory::default().apply_projectile_damage(damage, world, scene, physics);
}

#[test]
fn a_shot_breaks_a_crate_and_what_it_holds_falls_out() {
    let world = crate_world(&[("ItemClass", "item_healthvial"), ("ItemCount", "2")]);
    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    let hit = crate::physics::RayHit {
        entity: 0,
        position: Vec3::new(88., 0., 24.),
        normal: -Vec3::X,
        hitgroup: 0,
        bone: None,
    };
    let player = HitSource {
        player: true,
        npc: None,
        origin: Vec3::ZERO,
    };
    let (mut uniform, mut blood) = (|| 0.5, Vec::new());
    assert!(!apply_hit(
        &world,
        &mut scene,
        &mut physics,
        25.,
        "SMG1",
        &hit,
        Vec3::X,
        false,
        player,
        &mut uniform,
        &mut blood,
    ));
    assert_eq!(scene.entity_damage.len(), 1);
    settle_damage(&world, &mut scene, &mut physics);
    assert!(scene.states[0].killed);
    let held: Vec<_> = scene.crates.spawns.iter().map(|s| &s.class).collect();
    assert_eq!(held, ["item_healthvial"; 2]);
    assert!(scene.crates.spawns.iter().all(|spawn| spawn.settles));
}

#[test]
fn the_gravity_guns_punt_breaks_a_crate_but_not_a_beacon() {
    for (appearance, breaks) in [("0", true), ("1", false)] {
        let world = crate_world(&[
            ("ItemClass", "item_battery"),
            ("CrateAppearance", appearance),
        ]);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        for picked in [PhysGunPickup::Cannon, PhysGunPickup::Player] {
            scene.prop_physgun_pickup(&world, 0, picked);
            settle_damage(&world, &mut scene, &mut physics);
            assert!(!scene.states[0].killed, "a pickup does not break it");
        }
        scene.prop_physgun_pickup(&world, 0, PhysGunPickup::Punt);
        settle_damage(&world, &mut scene, &mut physics);
        assert_eq!(scene.states[0].killed, breaks);
        assert_eq!(scene.crates.spawns.len(), usize::from(breaks));
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_canal_crates_break_and_give_what_the_map_says() {
    let root = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
    for (map, crates) in [
        ("d1_canals_01", 4),
        ("d1_canals_01a", 7),
        ("d1_canals_03", 12),
    ] {
        let bytes = vfs.read(&format!("maps/{map}.bsp")).unwrap().unwrap();
        let mut world = source_assets::bsp::Bsp::parse(&bytes)
            .and_then(|bsp| bsp.world(map))
            .unwrap();
        crate::crates::append_pool(&mut world);
        source_assets::models::append_models(&mut world, &vfs);
        source_assets::models::append_break_physics(&mut world, &vfs);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        let placed: Vec<_> = (world.entities.iter().enumerate())
            .filter(|(_, e)| e.class() == "item_item_crate")
            .map(|(id, _)| id)
            .collect();
        assert_eq!(placed.len(), crates, "{map}");
        for id in placed {
            assert!(physics.dynamic.contains_key(&id), "{map} {id} has a body");
            let hit = hits::entity_damage(
                id,
                100.,
                crate::player_damage::DMG_BLAST,
                (Vec3::Z, scene.states[id].origin),
                Attacker::Player,
            );
            scene.entity_damage.push(hit);
            settle_damage(&world, &mut scene, &mut physics);
            assert!(scene.states[id].killed, "{map} {id} breaks");
            let sounds = std::mem::take(&mut scene.sounds);
            assert!(sounds.iter().any(|s| s.name.ends_with(".Break")), "{map}");
            // Hurt and without armor, the player gets something out of every crate.
            let mut inventory = Inventory {
                health: 40.,
                suit: true,
                ..Default::default()
            };
            scene.tick_crates(&world, &mut inventory, &Default::default());
            let own = world.entities[id].get("ItemClass").unwrap();
            let count: usize = world.entities[id]
                .get("ItemCount")
                .unwrap()
                .parse()
                .unwrap();
            let fell = std::mem::take(&mut scene.crates.spawns);
            assert!(fell.len() >= count, "{map} {id}");
            for spawn in &fell {
                assert!(own == "item_dynamic_resupply" || own == spawn.class);
                assert!(spawn.origin.distance(scene.states[id].origin) < 40.);
                let label = crate::crates::pool_label(&spawn.class);
                let template = templates(&world, &label)[0];
                let model = (world.model_instances.iter()).find(|i| i.entity == Some(template));
                assert!(model.is_some(), "{} has a model", spawn.class);
            }
        }
        let mut gibs = Gibs::default();
        let breaks = std::mem::take(&mut scene.prop_breaks);
        gibs.spawn(breaks, &world, &mut physics, 1.);
        assert!(!gibs.active.is_empty() && gibs.skipped.is_empty(), "{map}");
    }
}

#[test]
fn motion_disabled_prop_and_wood_func_breakable_emit_gibs_and_sound() {
    let mut world = World::default();
    world.entities.push(Entity {
        properties: vec![
            ("classname".into(), "prop_physics".into()),
            ("origin".into(), "10 20 30".into()),
            ("spawnflags".into(), "8".into()),
            ("health".into(), "10".into()),
        ],
    });
    world.entities.push(Entity {
        properties: vec![
            ("classname".into(), "func_breakable".into()),
            ("model".into(), "*0".into()),
            ("material".into(), "1".into()),
            ("health".into(), "10".into()),
        ],
    });
    world.model_instances.push(ModelInstance {
        background: false,
        model: "models/props_junk/wood_crate002a.mdl".into(),
        origin: Vec3::new(10., 20., 30.),
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: "prop_physics".into(),
        solid: true,
        solid_mode: None,
        entity: Some(0),
        look: String::new(),
    });
    world.model_physics.insert(
        "models/props_junk/wood_crate002a.mdl#0".into(),
        PhysicsSolid {
            surfaceprop: "Wood_Crate".into(),
            ..Default::default()
        },
    );
    world.surface_materials.insert(
        "wood_crate".into(),
        SurfaceMaterial {
            break_sound: Some("Wood_Crate.Break".into()),
            ..Default::default()
        },
    );
    world.brush_models.push(BrushModel {
        id: 0,
        surfaces: Vec::new(),
        brushes: Vec::new(),
        mins: Vec3::new(100., 100., 0.),
        maxs: Vec3::new(148., 148., 48.),
    });

    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    assert!(physics.entity_body(0).is_none());

    let mut inv = Inventory::default();
    let damage: Vec<Damage> = vec![
        hits::entity_damage(
            0,
            50.,
            crate::player_damage::DMG_BLAST,
            (Vec3::X, Vec3::new(10., 20., 30.)),
            Attacker::Player,
        ),
        hits::entity_damage(
            1,
            50.,
            crate::player_damage::DMG_BLAST,
            (Vec3::X, Vec3::new(124., 124., 24.)),
            Attacker::Player,
        ),
    ];
    inv.apply_projectile_damage(damage, &world, &mut scene, &mut physics);

    assert!(scene.states[0].killed);
    assert!(scene.states[1].killed);
    assert_eq!(scene.prop_breaks.len(), 2);
    assert_eq!(
        scene.prop_breaks[0].model_key,
        "models/props_junk/wood_crate002a.mdl#0"
    );
    assert_eq!(scene.prop_breaks[0].origin, Vec3::new(10., 20., 30.));
    assert_eq!(
        scene.prop_breaks[1].brush_chunks,
        Some((
            Vec3::new(100., 100., 0.),
            Vec3::new(148., 148., 48.),
            "WoodChunks"
        ))
    );
    assert!(scene
        .sounds
        .iter()
        .any(|s| s.name == "Wood_Crate.Break" && s.origin == Some(Vec3::new(10., 20., 30.))));
    assert!(scene
        .sounds
        .iter()
        .any(|s| s.name == "Breakable.Crate" && s.origin == Some(Vec3::new(124., 124., 24.))));
}

#[test]
#[ignore = "requires owned HL2 installation"]
fn owned_wood_crate002a_and_d1_canals_01_item_crate_break() {
    let root = source_assets::install::discover().expect("owned HL2 installation");
    let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
    let bytes = vfs.read("maps/d1_canals_01.bsp").unwrap().unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
    let mut world = bsp.world("d1_canals_01").unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    source_assets::models::append_break_physics(&mut world, &vfs);
    let item_crate_id = world
        .entities
        .iter()
        .position(|e| e.class() == "item_item_crate")
        .expect("d1_canals_01 item_item_crate");

    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    let mut inv = Inventory::default();
    let damage = vec![hits::entity_damage(
        item_crate_id,
        100.,
        crate::player_damage::DMG_BLAST,
        (Vec3::Z, scene.states[item_crate_id].origin),
        Attacker::Player,
    )];
    inv.apply_projectile_damage(damage, &world, &mut scene, &mut physics);
    assert!(scene.states[item_crate_id].killed);
    assert_eq!(scene.prop_breaks.len(), 1);
    let mut gibs = Gibs::default();
    gibs.spawn(
        std::mem::take(&mut scene.prop_breaks),
        &world,
        &mut physics,
        1.,
    );
    assert!(!gibs.active.is_empty());
    assert!(gibs.skipped.is_empty(), "skipped: {:?}", gibs.skipped);

    if let Some(crate2_id) = world.entities.iter().position(|e| {
        e.get("model")
            .is_some_and(|m| m.eq_ignore_ascii_case("models/props_junk/wood_crate002a.mdl"))
    }) {
        let mut gibs2 = Gibs::default();
        let damage2 = vec![hits::entity_damage(
            crate2_id,
            100.,
            crate::player_damage::DMG_BLAST,
            (Vec3::Z, scene.states[crate2_id].origin),
            Attacker::Player,
        )];
        inv.apply_projectile_damage(damage2, &world, &mut scene, &mut physics);
        assert!(scene.states[crate2_id].killed);
        assert_eq!(scene.prop_breaks.len(), 1);
        gibs2.spawn(
            std::mem::take(&mut scene.prop_breaks),
            &world,
            &mut physics,
            1.,
        );
        assert_eq!(gibs2.active.len(), 7);
        assert!(gibs2.skipped.is_empty(), "skipped: {:?}", gibs2.skipped);
    }
}
