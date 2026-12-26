//! Who passes a filter, and whose damage a filter lets through.

use super::*;
use crate::player_damage::{DMG_BLAST, DMG_BULLET, DMG_BURN};
use crate::projectiles::{Attacker, FROM_MISSILE};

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
