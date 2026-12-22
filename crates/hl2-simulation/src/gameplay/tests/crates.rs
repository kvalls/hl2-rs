//! Breakable crates: item_item_crate damage paths, motion-disabled props, and brush crates.
use super::super::*;
use crate::gibs::Gibs;
use crate::projectiles::Damage;
use modkit_core::{BrushModel, Entity, ModelInstance, PhysicsSolid, PropData, SurfaceMaterial};

#[test]
fn item_item_crate_takes_bullet_and_blast_damage_and_spawns_item() {
    let mut world = World::default();
    world.entities.push(Entity {
        properties: vec![
            ("classname".into(), "item_item_crate".into()),
            ("origin".into(), "100 0 24".into()),
            ("ItemClass".into(), "item_healthvial".into()),
            ("ItemCount".into(), "2".into()),
        ],
    });
    world.model_instances.push(ModelInstance {
        background: false,
        model: "models/items/item_item_crate.mdl".into(),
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
    world.model_prop_data.insert(
        "models/items/item_item_crate.mdl#0".into(),
        PropData {
            health: 20.,
            ..Default::default()
        },
    );
    world.model_physics.insert(
        "models/items/item_item_crate.mdl#0".into(),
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

    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    let mut uniform = || 0.5;
    let mut blood = Vec::new();
    let hit = crate::physics::RayHit {
        entity: 0,
        position: Vec3::new(88., 0., 24.),
        normal: -Vec3::X,
        hitgroup: 0,
        bone: None,
    };
    assert!(!apply_hit(
        &world,
        &mut scene,
        &mut physics,
        25.,
        "SMG1",
        &hit,
        Vec3::X,
        false,
        HitSource {
            player: true,
            npc: None,
            origin: Vec3::ZERO,
        },
        &mut uniform,
        &mut blood,
    ));
    assert_eq!(scene.entity_damage.len(), 1);
    let mut inv = Inventory::default();
    let damage = std::mem::take(&mut scene.entity_damage);
    inv.apply_projectile_damage(damage, &world, &mut scene, &mut physics);

    assert!(scene.states[0].killed);
    assert_eq!(scene.prop_breaks.len(), 1);
    assert_eq!(scene.crates.spawns.len(), 2);
    assert!(scene.sounds.iter().any(|s| s.name == "Wood_Crate.Break"));
    assert!(crate::brush_solidity::is_breakable_prop("item_item_crate"));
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
