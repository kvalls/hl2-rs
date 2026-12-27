//! Damage filters, `SetDamageFilter`, `!player` in `filter_activator_name`,
//! `filter_activator_class`, `filter_damage_type`, and `filter_multi`.
use super::*;
use crate::physics::Physics;
use crate::player_damage::{DMG_BLAST, DMG_BULLET, DMG_BURN};
use crate::projectiles::{Attacker, ProjectileKind, ProjectileSpawn, Projectiles, FROM_MISSILE};

#[test]
fn filters_support_player_wildcards_damage_type_multi_and_cycles() {
    let world = World {
        entities: vec![
            entity(
                "filter_activator_name",
                "only_player",
                &[("filtername", "!player")],
            ),
            entity(
                "filter_activator_name",
                "cop_prefix",
                &[("filtername", "cop_*")],
            ),
            entity(
                "filter_activator_class",
                "only_turret",
                &[("filterclass", "npc_turret_*")],
            ),
            entity(
                "filter_damage_type",
                "blast_only",
                &[("damagetype", &DMG_BLAST.to_string())],
            ),
            entity(
                "filter_multi",
                "no_turret_or_cop",
                &[
                    ("FilterType", "1"),
                    ("Negated", "1"),
                    ("Filter01", "cop_prefix"),
                    ("Filter02", "only_turret"),
                ],
            ),
            entity(
                "filter_multi",
                "player_and_blast",
                &[
                    ("FilterType", "0"),
                    ("Filter01", "only_player"),
                    ("Filter02", "blast_only"),
                ],
            ),
            entity(
                "filter_multi",
                "cycle_a",
                &[("FilterType", "0"), ("Filter01", "cycle_b")],
            ),
            entity(
                "filter_multi",
                "cycle_b",
                &[("FilterType", "0"), ("Filter01", "cycle_a")],
            ),
            entity(
                "npc_metropolice",
                "cop_1",
                &[("damagefilter", "no_turret_or_cop")],
            ),
            entity("npc_turret_floor", "turret", &[]),
            entity(
                "npc_citizen",
                "cit",
                &[("damagefilter", "player_and_blast")],
            ),
            entity("prop_physics", "loop_box", &[("damagefilter", "cycle_a")]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);

    // filter_activator_name "!player" works for passes_filter and passes_damage_filter.
    assert!(scene.passes_filter(&world, "only_player", usize::MAX));
    assert!(!scene.passes_filter(&world, "only_player", 8));
    assert!(scene.passes_damage_filter(&world, 10, Attacker::Player, DMG_BLAST));
    assert!(!scene.passes_damage_filter(&world, 10, Attacker::Player, DMG_BULLET));
    assert!(!scene.passes_damage_filter(&world, 10, Attacker::Entity(8), DMG_BLAST));

    // filter_multi (OR + Negated): blocks cop_1 and turret, allows player & none.
    assert!(!scene.passes_damage_filter(&world, 8, Attacker::Entity(8), DMG_BULLET));
    assert!(!scene.passes_damage_filter(&world, 8, Attacker::Entity(9), DMG_BULLET));
    assert!(scene.passes_damage_filter(&world, 8, Attacker::Player, DMG_BLAST));
    assert!(scene.passes_damage_filter(&world, 8, Attacker::None, DMG_BURN));

    // Cyclic filter_multi terminates cleanly without overflowing the stack.
    assert!(scene.passes_damage_filter(&world, 11, Attacker::Player, DMG_BLAST));
}

#[test]
fn set_damage_filter_overrides_and_clears_and_smg_grenade_respects_filter_multi() {
    let world = World {
        entities: vec![
            entity(
                "filter_activator_name",
                "f_room3",
                &[("filtername", "room3_cop")],
            ),
            entity(
                "filter_multi",
                "f_massacre",
                &[
                    ("FilterType", "1"),
                    ("Negated", "1"),
                    ("Filter01", "f_room3"),
                ],
            ),
            entity(
                "filter_activator_class",
                "f_invuln",
                &[("filterclass", "nothing")],
            ),
            entity(
                "npc_metropolice",
                "massacre_cop",
                &[("origin", "0 0 0"), ("damagefilter", "f_massacre")],
            ),
            entity("npc_metropolice", "room3_cop", &[("origin", "1000 0 0")]),
            entity(
                "npc_citizen",
                "cit",
                &[("origin", "50 0 0"), ("damagefilter", "f_invuln")],
            ),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    physics.colliders.insert(
        rapier3d::prelude::ColliderBuilder::cuboid(500. / 39.37, 500. / 39.37, 8. / 39.37)
            .translation(Vec3::new(0., 0., -8. / 39.37)),
    );
    physics.tick(0.015);

    // SMG grenade exploding next to massacre_cop (has filter_multi damagefilter) damages it.
    let mut projectiles = Projectiles::default();
    projectiles.spawn(
        ProjectileSpawn {
            angles: None,
            kind: ProjectileKind::SmgGrenade,
            position: Vec3::new(0., 0., 16.),
            velocity: Vec3::new(0., 0., -200.),
            angular_velocity: Vec3::ZERO,
            at: 0.,
            damage: 100.,
            radius: 200.,
            mass: 0.,
            lifetime: 1.,
            model: None,
            path: Vec::new(),
            speed: 0.,
            fly_sound: None,
            homing: None,
            target: None,
            gravity_scale: 1.,
        },
        &mut scene,
    );
    scene.time = 0.2;
    let damage = projectiles.tick(
        &world,
        &mut scene,
        &mut physics,
        Vec3::splat(9999.),
        false,
        0.2,
    );
    assert!(
        damage
            .iter()
            .any(|d| d.target == crate::projectiles::DamageTarget::Entity(3) && d.amount > 0.),
        "massacre_cop should take blast damage from player SMG grenade"
    );
    // cit has f_invuln, so it receives no blast damage event.
    assert!(
        !damage
            .iter()
            .any(|d| d.target == crate::projectiles::DamageTarget::Entity(5)),
        "invulnerable citizen should be filtered out"
    );

    // SetDamageFilter "" clears cit's filter; SetDamageFilter "f_invuln" makes room3_cop invulnerable.
    scene.send(5, "SetDamageFilter", "");
    scene.send(4, "SetDamageFilter", "f_invuln");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.passes_damage_filter(&world, 5, Attacker::Player, DMG_BLAST));
    assert!(!scene.passes_damage_filter(&world, 4, Attacker::Player, DMG_BLAST));
}

#[test]
#[ignore = "requires an owned HL2 installation"]
fn owned_canals_01a_massacre_cops_take_player_smg_grenade_damage() {
    let root = source_assets::install::discover().unwrap();
    let vfs = Vfs::mount(&root).unwrap();
    let bytes = vfs.read("maps/d1_canals_01a.bsp").unwrap().unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
    let world = bsp.world("d1_canals_01a").unwrap();
    let mut scene = Scene::new(&world);

    let cop1 = world
        .entities
        .iter()
        .position(|e| e.get("targetname") == Some("massacre_cop_1"))
        .expect("massacre_cop_1");
    let cop2 = world
        .entities
        .iter()
        .position(|e| e.get("targetname") == Some("massacre_cop_2"))
        .expect("massacre_cop_2");
    let room3_cop = world
        .entities
        .iter()
        .position(|e| e.get("targetname") == Some("room3_cop"))
        .expect("room3_cop");
    let cit1 = world
        .entities
        .iter()
        .position(|e| e.get("targetname") == Some("massacre_citizen_die_1"))
        .expect("massacre_citizen_die_1");

    // Player SMG grenade damage passes damagefilter_massacre on both massacre cops.
    assert!(scene.passes_damage_filter(&world, cop1, Attacker::Player, DMG_BLAST));
    assert!(scene.passes_damage_filter(&world, cop2, Attacker::Player, DMG_BLAST));
    // Friendly fire from room3_cop is blocked by damagefilter_massacre.
    assert!(!scene.passes_damage_filter(&world, cop2, Attacker::Entity(room3_cop), DMG_BULLET));
    // massacre_citizen_die_1 starts invulnerable until SetDamageFilter "" clears it.
    assert!(!scene.passes_damage_filter(&world, cit1, Attacker::Player, DMG_BLAST));
    scene.send(cit1, "SetDamageFilter", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.passes_damage_filter(&world, cit1, Attacker::Player, DMG_BLAST));
}

fn filter(class: &str, name: &str, values: &[(&str, &str)]) -> Entity {
    entity(&format!("filter_{class}"), name, values)
}

fn filtered(class: &str, name: &str, filter: &str) -> Entity {
    entity(class, name, &[("damagefilter", filter)])
}

/// Two cops, a turret, a citizen and a crate behind their filters.
fn world() -> World {
    let blast = DMG_BLAST.to_string();
    World {
        entities: vec![
            filtered("npc_metropolice", "cop_1", "no_turret_or_cop"),
            entity("npc_turret_floor", "turret", &[]),
            filtered("npc_citizen", "citizen", "player_and_blast"),
            filtered("prop_physics", "crate", "circle_a"),
            filter(
                "activator_name",
                "only_player",
                &[("filtername", "!player")],
            ),
            filter("activator_name", "cops", &[("filtername", "cop_*")]),
            filter(
                "activator_class",
                "turrets",
                &[("filterclass", "npc_turret_*")],
            ),
            filter("damage_type", "blasts", &[("damagetype", &blast)]),
            filter(
                "multi",
                "no_turret_or_cop",
                &[
                    ("FilterType", "1"),
                    ("Negated", "1"),
                    ("Filter01", "cops"),
                    ("Filter02", "turrets"),
                ],
            ),
            filter(
                "multi",
                "player_and_blast",
                &[
                    ("Negated", "Allow entities that match criteria"),
                    ("Filter01", "only_player"),
                    ("Filter02", "blasts"),
                    ("Filter03", "nobody"),
                ],
            ),
            filter("multi", "circle_a", &[("Filter01", "circle_b")]),
            filter("multi", "circle_b", &[("Filter01", "circle_a")]),
        ],
        ..Default::default()
    }
}

const COP: usize = 0;
const TURRET: usize = 1;
const CITIZEN: usize = 2;

#[test]
fn filters_judge_by_name_class_damage_and_together() {
    let world = world();
    let scene = Scene::new(&world);
    assert!(scene.passes_filter(&world, "only_player", usize::MAX));
    assert!(!scene.passes_filter(&world, "only_player", COP));
    let passes = |id, by, kind| scene.passes_damage_filter(&world, id, by, kind);
    let (cop, turret) = (Attacker::Entity(COP), Attacker::Entity(TURRET));
    // Both filters at once.
    assert!(passes(CITIZEN, Attacker::Player, DMG_BLAST));
    assert!(passes(CITIZEN, Attacker::Player, DMG_BLAST | FROM_MISSILE));
    assert!(!passes(CITIZEN, Attacker::Player, DMG_BULLET));
    assert!(!passes(CITIZEN, cop, DMG_BLAST));
    // Neither of them.
    assert!(!passes(COP, cop, DMG_BULLET) && !passes(COP, turret, DMG_BULLET));
    assert!(passes(COP, Attacker::Player, DMG_BULLET));
    assert!(passes(COP, Attacker::None, DMG_BURN));
    // No filter, and one that names itself in a circle.
    assert!(passes(TURRET, cop, DMG_BULLET) && passes(3, cop, DMG_BULLET));
}

/// d1_canals_01a's massacre: a citizen nobody can hurt until the map takes his filter away.
#[test]
fn an_input_changes_whose_damage_counts() {
    use crate::projectiles::{Damage, DamageTarget};
    let world = world();
    let (mut scene, mut physics) = (Scene::new(&world), crate::physics::Physics::new(&world));
    let mut shoot = |scene: &mut Scene| {
        let blow = Damage {
            target: DamageTarget::Entity(CITIZEN),
            amount: 500.,
            kind: DMG_BULLET,
            dissolve: false,
            direction: Vec3::X,
            origin: Vec3::ZERO,
            attacker: Attacker::Entity(COP),
        };
        let mut hands = crate::gameplay::Inventory::default();
        hands.apply_projectile_damage(vec![blow], &world, scene, &mut physics);
        scene.states[CITIZEN].dead()
    };
    assert!(!shoot(&mut scene));
    scene.send(CITIZEN, "SetDamageFilter", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(shoot(&mut scene));
}
