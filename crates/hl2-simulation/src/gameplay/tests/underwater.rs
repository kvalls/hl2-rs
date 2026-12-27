//! Source SDK `water_level == 3` weapon firing restrictions and `BOLT_WATER_VELOCITY`.
use super::super::*;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

fn weapon(class: &str, ammo: &str, secondary: &str, mag: i32, pellets: usize) -> Weapon {
    let sounds = [
        ("single_shot", "Single"),
        ("double_shot", "Double"),
        ("special1", "Special1"),
        ("special2", "Special2"),
        ("empty", "Empty"),
        ("melee_hit", "MeleeHit"),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v.into()))
    .collect();
    Weapon {
        class: class.into(),
        name: class.into(),
        ammo_type: ammo.into(),
        magazine: mag,
        default_clip: mag,
        ammo_max: 200,
        secondary_ammo_type: secondary.into(),
        secondary_ammo_max: if secondary == "None" { 0 } else { 5 },
        pellets,
        damage: 10.,
        secondary_damage: 100.,
        secondary_radius: 200.,
        secondary_lifetime: 5.,
        sounds,
        ..Default::default()
    }
}

fn all_weapons() -> BTreeMap<String, Weapon> {
    [
        weapon("weapon_crowbar", "None", "None", -1, 1),
        weapon("weapon_pistol", "Pistol", "None", 18, 1),
        weapon("weapon_357", "357", "None", 6, 1),
        weapon("weapon_smg1", "SMG1", "SMG1_Grenade", 45, 1),
        weapon("weapon_ar2", "AR2", "AR2AltFire", 30, 1),
        weapon("weapon_shotgun", "Buckshot", "None", 6, 7),
        weapon("weapon_crossbow", "XBowBolt", "None", 1, 1),
        weapon("weapon_rpg", "RPG_Round", "None", -1, 1),
        weapon("weapon_frag", "grenade", "None", -1, 1),
        weapon("weapon_physcannon", "None", "None", -1, 1),
        weapon("weapon_bugbait", "None", "None", -1, 1),
    ]
    .into_iter()
    .map(|w| (w.class.clone(), w))
    .collect()
}

fn armed_at(class: &str, water_level: u8) -> (Inventory, BTreeMap<String, Weapon>, World, Scene) {
    let defs = all_weapons();
    let world = World::default();
    let mut scene = Scene::new(&world);
    let mut inv = Inventory {
        water_level,
        ..Default::default()
    };
    inv.give(class, &defs, scene.time);
    inv.refill_ammo(&defs);
    scene.time = 5.0;
    inv.resolve_activity(&world, &defs);
    inv.next_attack = scene.time;
    inv.owner_attack_until = scene.time;
    inv.next_secondary.insert(class.into(), scene.time);
    scene.sounds.clear();
    (inv, defs, world, scene)
}

#[test]
fn submerged_player_cannot_fire_blocked_weapons_and_hears_empty_click() {
    for class in [
        "weapon_357",
        "weapon_smg1",
        "weapon_ar2",
        "weapon_shotgun",
        "weapon_rpg",
    ] {
        let (mut inv, defs, world, mut scene) = armed_at(class, 3);
        let mut physics = Physics::new(&world);
        inv.attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
        assert_eq!(inv.shots, 0, "{class} primary must not fire underwater");
        assert!(
            inv.projectile_spawns.is_empty(),
            "{class} primary must not spawn projectiles underwater"
        );
        assert!(
            scene.sounds.iter().any(|s| s.name == "Empty"),
            "{class} primary must play empty click underwater"
        );
        assert!((inv.next_attack - (scene.time + 0.2)).abs() < 1e-6);
    }

    for class in ["weapon_smg1", "weapon_ar2", "weapon_shotgun"] {
        let (mut inv, defs, world, mut scene) = armed_at(class, 3);
        let mut physics = Physics::new(&world);
        inv.secondary_attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
        assert_eq!(inv.shots, 0, "{class} secondary must not fire underwater");
        assert!(
            inv.projectile_spawns.is_empty(),
            "{class} secondary must not launch underwater"
        );
        assert!(inv.ar2_charge_until.is_none());
        assert!(
            scene.sounds.iter().any(|s| s.name == "Empty"),
            "{class} secondary must play empty click underwater"
        );
    }

    let (mut inv, defs, world, mut scene) = armed_at("weapon_frag", 3);
    inv.frag_tick(&world, &mut scene, &defs, true, false);
    assert!(inv.frag.paused == 0 && inv.animation != "drawbackhigh");
    assert!(scene.sounds.iter().any(|s| s.name == "Empty"));

    let (mut inv2, defs, world, mut scene2) = armed_at("weapon_frag", 3);
    inv2.frag_tick(&world, &mut scene2, &defs, false, true);
    assert!(inv2.frag.paused == 0 && inv2.animation != "drawbacklow");
    assert!(scene2.sounds.iter().any(|s| s.name == "Empty"));
}

#[test]
fn submerged_player_can_use_allowed_weapons_and_crossbow_uses_water_velocity() {
    for class in ["weapon_crowbar", "weapon_pistol"] {
        let (mut inv, defs, world, mut scene) = armed_at(class, 3);
        let mut physics = Physics::new(&world);
        inv.attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
        assert_eq!(inv.shots, 1, "{class} must fire underwater");
    }

    // Crossbow fires at BOLT_WATER_VELOCITY underwater vs BOLT_AIR_VELOCITY at waist depth.
    let (mut sub_inv, defs, world, mut sub_scene) = armed_at("weapon_crossbow", 3);
    let mut physics = Physics::new(&world);
    sub_inv.attack(
        &defs,
        &world,
        &mut sub_scene,
        &mut physics,
        Vec3::ZERO,
        Vec3::X,
    );
    assert_eq!(sub_inv.shots, 1);
    assert!(
        (sub_inv.projectile_spawns[0].velocity.length()
            - crate::weapon_crossbow::BOLT_WATER_VELOCITY)
            .abs()
            < 1e-3
    );

    let (mut waist_inv, defs, world, mut waist_scene) = armed_at("weapon_crossbow", 2);
    waist_inv.attack(
        &defs,
        &world,
        &mut waist_scene,
        &mut physics,
        Vec3::ZERO,
        Vec3::X,
    );
    assert!(
        (waist_inv.projectile_spawns[0].velocity.length()
            - crate::weapon_crossbow::BOLT_AIR_VELOCITY)
            .abs()
            < 1e-3
    );

    // Bugbait squeezes/throws underwater; already-cocked frag releases underwater.
    let (mut bug_inv, defs, world, mut bug_scene) = armed_at("weapon_bugbait", 3);
    bug_inv.bugbait_tick(&world, &mut bug_scene, &defs, false, true);
    assert_eq!(bug_inv.bugbait_events.len(), 1);

    let (mut frag_inv, defs, world, mut frag_scene) = armed_at("weapon_frag", 3);
    frag_inv.frag.paused = 1;
    frag_inv.frag.drawback_finished = true;
    frag_inv.frag_tick(&world, &mut frag_scene, &defs, false, false);
    assert_eq!(frag_inv.animation, "throw");

    // Gravity Gun picks up and punts underwater.
    let (mut pg_inv, defs, world, mut pg_scene) = armed_at("weapon_physcannon", 3);
    let mut pg_phys = Physics::new(&world);
    let body = pg_phys.bodies.insert(
        RigidBodyBuilder::dynamic().translation(rapier3d::prelude::Vector::new(
            100. / 39.37,
            0.,
            0.,
        )),
    );
    pg_phys.colliders.insert_with_parent(
        ColliderBuilder::cuboid(0.25, 0.25, 0.25)
            .mass(10.)
            .user_data(1),
        body,
        &mut pg_phys.bodies,
    );
    pg_phys.dynamic.insert(0, body);
    pg_phys.refresh_queries();
    pg_inv.physcannon_buttons(false, true);
    pg_inv.physcannon_frame(
        &defs,
        &world,
        &mut pg_scene,
        &mut pg_phys,
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(0., 0., -64.),
        false,
    );
    assert_eq!(pg_inv.physcannon.held, Some(0));
}

#[test]
fn waist_deep_water_allows_all_weapons() {
    for class in [
        "weapon_357",
        "weapon_smg1",
        "weapon_ar2",
        "weapon_shotgun",
        "weapon_rpg",
    ] {
        let (mut inv, defs, world, mut scene) = armed_at(class, 2);
        let mut physics = Physics::new(&world);
        inv.attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
        if class == "weapon_rpg" {
            assert_eq!(inv.projectile_spawns.len(), 1);
        } else {
            assert_eq!(inv.shots, 1, "{class} must fire at water_level == 2");
        }
    }
    let (mut smg, defs, world, mut scene) = armed_at("weapon_smg1", 2);
    let mut physics = Physics::new(&world);
    smg.secondary_attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
    assert_eq!(smg.projectile_spawns.len(), 1);
}
