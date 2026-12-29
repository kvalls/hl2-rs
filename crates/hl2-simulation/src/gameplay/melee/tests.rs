use super::melee_trace;
use crate::entities::Scene;
use crate::gameplay::{hits, tests::definitions, Inventory, Weapon};
use crate::physics::{Physics, RayHit};
use crate::player_damage::{DMG_CLUB, DMG_CRUSH};
use crate::projectiles::Attacker;
use crate::water_splash::{CONTENTS_SLIME, CONTENTS_WATER, SOUND};
use glam::Vec3;
use modkit_core::{movement::TICK, Brush, Entity, World};

fn pool(contents: u32) -> World {
    World {
        water_brushes: vec![Brush::cuboid(
            Vec3::splat(-200.),
            Vec3::new(200., 200., 0.),
            contents,
        )],
        ..Default::default()
    }
}

fn swing_down(world: &World, height: f32) -> (Inventory, Scene) {
    let mut defs = definitions();
    let club = defs.get_mut("weapon_crowbar").unwrap();
    club.class = "weapon_crowbar".into();
    club.sounds.insert("single_shot".into(), "swing".into());
    let mut inv = Inventory::default();
    inv.give("weapon_crowbar", &defs, 0.);
    let mut scene = Scene::new(world);
    scene.time = 1.;
    let mut physics = Physics::new(world);
    physics.tick(TICK);
    inv.attack(
        &defs,
        world,
        &mut scene,
        &mut physics,
        Vec3::Z * height,
        Vec3::NEG_Z,
    );
    assert_eq!(inv.shots, 1);
    assert_eq!(scene.sounds[0].name, "swing");
    (inv, scene)
}

#[test]
fn miss_reaches_past_the_shortened_hull_into_water_or_slime() {
    for contents in [CONTENTS_WATER, CONTENTS_SLIME] {
        let (inv, scene) = swing_down(&pool(contents), 60.);
        assert!(inv.impacts.is_empty());
        assert!(scene.ragdoll_impacts.is_empty());
        assert_eq!(scene.env_splashes.splashes.len(), 1);
        let splash = scene.env_splashes.splashes[0];
        assert_eq!((splash.serial, splash.time, splash.scale), (1, 1., 8.));
        assert_eq!(splash.slime, contents == CONTENTS_SLIME);
        assert!(splash.position.length() < 0.05);
        assert_eq!(splash.ripple, Some(splash.position));
        assert!(!splash.ripple_only);
        assert_eq!(scene.sounds.len(), 2);
        let sound = &scene.sounds[1];
        assert_eq!(sound.name, SOUND);
        assert_eq!(sound.origin, Some(splash.position));
        assert_eq!(sound.channel, None);
    }
}

#[test]
fn requires_a_dry_start_and_a_wet_endpoint() {
    let mut shallow = pool(CONTENTS_WATER);
    shallow.water_brushes[0] =
        Brush::cuboid(Vec3::splat(-5.), Vec3::new(5., 5., 0.), CONTENTS_WATER);
    for (world, height) in [
        (pool(CONTENTS_WATER), -3.),
        (pool(CONTENTS_WATER), 80.),
        (shallow, 60.),
    ] {
        let (inv, scene) = swing_down(&world, height);
        assert!(inv.impacts.is_empty());
        assert!(scene.env_splashes.splashes.is_empty());
        assert_eq!(scene.sounds.len(), 1);
    }
}

#[test]
fn solid_hit_above_the_water_or_under_it_uses_the_actual_contact_point() {
    for (top, wet) in [(20., false), (-8., true)] {
        let mut world = pool(CONTENTS_WATER);
        world.brushes.push(Brush::cuboid(
            Vec3::new(-100., -100., top - 2.),
            Vec3::new(100., 100., top),
            1,
        ));
        let (inv, mut scene) = swing_down(&world, 60.);
        assert_eq!(inv.impacts.len(), 1);
        let (hit, club, direction) = inv.impacts[0];
        assert_eq!(direction, Vec3::NEG_Z);
        assert!((hit.position.z - top).abs() < 0.05);
        assert_eq!(
            club.unwrap().surface_impact(&world, &mut scene, hit.entity),
            !wet
        );
        assert_eq!(scene.ragdoll_impacts.len(), usize::from(!wet));
        assert_eq!(scene.env_splashes.splashes.len(), usize::from(wet));
        assert_eq!(scene.sounds.len(), 1 + usize::from(wet));
    }
}

#[test]
fn a_submerged_crate_still_receives_damage_and_opens_at_dispatch() {
    for (height, wet) in [(12., false), (-12., true)] {
        let mut world = pool(CONTENTS_WATER);
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "item_ammo_crate".into()),
                ("origin".into(), format!("0 0 {height}")),
            ],
        });
        let mut scene = Scene::new(&world);
        let mut inv = Inventory::default();
        let weapon = Weapon {
            class: "weapon_crowbar".into(),
            damage: 12.,
            ..Default::default()
        };
        let hit = RayHit {
            entity: 0,
            position: Vec3::Z * height,
            normal: Vec3::Z,
            ..Default::default()
        };
        inv.hit_batch(
            &world,
            &mut scene,
            &mut Physics::default(),
            &weapon,
            vec![(hit, Vec3::NEG_Z)],
            true,
            Vec3::Z * 60.,
        );
        assert_eq!(scene.entity_damage.len(), 1);
        let damage = &scene.entity_damage[0];
        assert_eq!((damage.kind, damage.amount), (DMG_CLUB, weapon.damage));
        assert_ne!(scene.states[0].animation, "open");
        let (hit, club, _) = inv.impacts[0];
        assert_eq!(
            club.unwrap().surface_impact(&world, &mut scene, hit.entity),
            !wet
        );
        assert_eq!(scene.states[0].animation, "open");
        assert_eq!(
            scene.sounds[usize::from(wet)].name,
            crate::player_use::SOUNDS[0]
        );
        assert_eq!(scene.env_splashes.splashes.len(), usize::from(wet));
    }
}

#[test]
fn a_miss_breaks_the_cracked_pane_crossed_before_the_water() {
    let mut world = pool(CONTENTS_WATER);
    world.water_brushes[0] = Brush::cuboid(
        Vec3::splat(-200.),
        Vec3::new(-10., 200., 200.),
        CONTENTS_WATER,
    );
    world.entities.push(Entity {
        properties: [
            ("classname", "func_breakable_surf"),
            ("lowerleft", "0 0 0"),
            ("lowerright", "0 48 0"),
            ("upperleft", "0 0 48"),
            ("upperright", "0 48 48"),
        ]
        .map(|(key, value)| (key.into(), value.into()))
        .into(),
    });
    let mut scene = Scene::new(&world);
    let at = (Vec3::ZERO, Vec3::ZERO);
    let crush = hits::entity_damage(0, 1., DMG_CRUSH, at, Attacker::None);
    scene.breakable_surf_damage(&mut vec![crush]);
    assert_eq!(scene.breakable_surfs.summaries()[0].broken, 0);
    let eye = Vec3::new(50., 18., 18.);
    let mut physics = Physics::default();
    physics.tick(TICK);
    assert!(melee_trace(&physics, &mut scene, eye, Vec3::NEG_X).is_none());
    assert!(scene.breakable_surfs.summaries()[0].broken > 0);
    assert_eq!(scene.env_splashes.splashes.len(), 1);
}
