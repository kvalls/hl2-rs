use super::*;

const S: f32 = 1. / 39.37;

/// 0 citizen (a friend of the player's), 1 Combine soldier, 2 another citizen, 3 metrocop; a wall
/// 100 units behind the hit takes the blood.
fn rig() -> (World, Scene, Physics) {
    use rapier3d::prelude::*;
    let entity = |class: &str| modkit_core::Entity {
        properties: vec![("classname".into(), class.into())],
    };
    let world = World {
        entities: [
            "npc_citizen",
            "npc_combine_s",
            "npc_citizen",
            "npc_metropolice",
        ]
        .map(entity)
        .into(),
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let mut physics = Physics::default();
    let wall = ColliderBuilder::cuboid(5. * S, 200. * S, 200. * S);
    physics
        .colliders
        .insert(wall.translation(Vec3::new(100. * S, 0., 0.)));
    physics.refresh_queries();
    (world, scene, physics)
}

/// Blood marks and lost health of one hit on `victim`.
fn strike(
    (world, scene, physics): &mut (World, Scene, Physics),
    victim: usize,
    npc: Option<usize>,
    melee: bool,
) -> (usize, bool) {
    let hit = crate::physics::RayHit {
        entity: victim,
        position: Vec3::ZERO,
        normal: -Vec3::X,
        hitgroup: crate::skill::HITGROUP_CHEST,
        bone: None,
    };
    let source = HitSource {
        player: npc.is_none(),
        npc,
        origin: Vec3::X * -50.,
    };
    let mut blood = Vec::new();
    scene.last_npc_hit = None;
    let ammo = if melee { "" } else { "Pistol" };
    apply_hit(
        world,
        scene,
        physics,
        5.,
        ammo,
        &hit,
        Vec3::X,
        melee,
        source,
        &mut || 0.,
        &mut blood,
    );
    (blood.len(), scene.last_npc_hit.is_some())
}

#[test]
fn a_friend_who_refuses_the_damage_does_not_bleed() {
    for melee in [false, true] {
        let mut rig = rig();
        assert_eq!(strike(&mut rig, 0, None, melee), (0, false), "the player");
        assert_eq!(strike(&mut rig, 0, Some(2), melee), (0, false), "a friend");
        assert_eq!(strike(&mut rig, 0, Some(1), melee), (1, true), "an enemy");
        assert_eq!(strike(&mut rig, 3, None, melee), (1, true), "a hostile NPC");
        rig.1.player_hurts_friendlies = true;
        assert_eq!(strike(&mut rig, 0, None, melee), (1, true), "allowed");
    }
}

/// What carries a scene's props takes the hit and lives (CNPC_Furniture::OnTakeDamage), and what is
/// attached to it stays: the van of ep1_citadel_00 crashes through a gate.
#[test]
fn the_carrier_of_a_scripted_scene_outlives_every_hit() {
    use crate::projectiles::{Damage, DamageTarget};
    let entity = |class: &str| modkit_core::Entity {
        properties: vec![("classname".into(), class.into())],
    };
    let world = World {
        entities: ["npc_furniture", "npc_citizen"].map(entity).into(),
        ..Default::default()
    };
    let (mut scene, mut physics) = (Scene::new(&world), Physics::new(&world));
    let hit = |id| Damage {
        target: DamageTarget::Entity(id),
        amount: 5000.,
        kind: crate::player_damage::DMG_CRUSH,
        dissolve: false,
        direction: Vec3::X,
        origin: Vec3::ZERO,
        attacker: Attacker::None,
    };
    for _ in 0..3 {
        let hits = vec![hit(0), hit(1)];
        Inventory::default().apply_projectile_damage(hits, &world, &mut scene, &mut physics);
    }
    assert!(!scene.states[0].dead() && scene.states[0].value > 0.);
    assert!(scene.states[1].dead());
}
