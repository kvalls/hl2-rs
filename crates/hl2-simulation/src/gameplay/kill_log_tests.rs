use super::{Inventory, Scene, Weapon};
use crate::physics::Physics;
use glam::Vec3;
use modkit_core::World;

#[test]
fn bullet_and_melee_kills_record_weapon_and_victim_class_in_kill_log() {
    let world = World {
        entities: vec![
            modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "npc_manhack".into()),
                    ("origin".into(), "80 0 0".into()),
                ],
            },
            modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "npc_metropolice".into()),
                    ("origin".into(), "80 40 0".into()),
                ],
            },
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    scene.states[0].value = 25.;
    scene.states[1].value = 10.;
    let mut inventory = Inventory::default();

    let revolver = Weapon {
        class: "weapon_357".into(),
        ammo_type: "357".into(),
        damage: 40.,
        ..Default::default()
    };
    let crowbar = Weapon {
        class: "weapon_crowbar".into(),
        damage: 25.,
        ..Default::default()
    };

    let manhack_hit = crate::physics::RayHit {
        entity: 0,
        position: Vec3::new(80., 0., 0.),
        normal: -Vec3::X,
        hitgroup: crate::skill::HITGROUP_GENERIC,
        bone: None,
    };
    shoot(
        &mut inventory,
        (&world, &mut scene, &mut physics),
        &revolver,
        manhack_hit,
        false,
    );

    let cop_hit = crate::physics::RayHit {
        entity: 1,
        position: Vec3::new(80., 40., 0.),
        normal: -Vec3::X,
        hitgroup: crate::skill::HITGROUP_CHEST,
        bone: None,
    };
    shoot(
        &mut inventory,
        (&world, &mut scene, &mut physics),
        &crowbar,
        cop_hit,
        true,
    );

    assert_eq!(inventory.kills, 2);
    assert_eq!(
        inventory.kill_log,
        vec![
            ("weapon_357".into(), "npc_manhack".into()),
            ("weapon_crowbar".into(), "npc_metropolice".into()),
        ]
    );

    // A dead manhack stays as a corpse; another round into it is not another kill.
    assert!(scene.states[0].corpse);
    shoot(
        &mut inventory,
        (&world, &mut scene, &mut physics),
        &revolver,
        manhack_hit,
        false,
    );
    assert_eq!((inventory.kills, inventory.kill_log.len()), (2, 2));
}

/// One player hit along +X from the origin.
fn shoot(
    inventory: &mut Inventory,
    (world, scene, physics): (&World, &mut Scene, &mut Physics),
    weapon: &Weapon,
    hit: crate::physics::RayHit,
    melee: bool,
) {
    inventory.hit(
        world,
        scene,
        physics,
        weapon,
        hit,
        Vec3::X,
        melee,
        Vec3::ZERO,
    );
}

/// `!activator` in what a death brings about is the killer (CAI_BaseNPC::CleanupOnDeath).
#[test]
fn a_death_names_its_killer() {
    let npc = |class: &str, more: &[(&str, &str)]| modkit_core::Entity {
        properties: [("classname", class)]
            .iter()
            .chain(more)
            .map(|&(key, value)| (key.into(), value.into()))
            .collect(),
    };
    let world = World {
        entities: vec![
            npc("npc_citizen", &[("OnDeath", "!activator,SetHealth,7,0,-1")]),
            npc("npc_metropolice", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    scene.entity_damage.push(super::hits::entity_damage(
        0,
        1000.,
        crate::player_damage::DMG_BULLET,
        (Vec3::X, Vec3::ZERO),
        super::Attacker::Entity(1),
    ));
    let damage = std::mem::take(&mut scene.entity_damage);
    Inventory::default().apply_projectile_damage(damage, &world, &mut scene, &mut physics);
    assert!(scene.states[0].killed);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.states[1].value, 7.);
}
