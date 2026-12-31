//! What an NPC that loses health tells its map (CAI_BaseNPC::OnTakeDamage_Alive).
use super::super::*;
use crate::player_damage::DMG_BULLET;
use crate::projectiles::{Damage, DamageTarget};
use modkit_core::Entity;

const OUTPUTS: [&str; 5] = [
    "OnDamaged",
    "OnDamagedByPlayer",
    "OnDamagedByPlayerSquad",
    "OnHalfHealth",
    "OnDeath",
];

#[test]
fn an_npc_reports_its_hits_once_a_tick_and_whether_the_player_dealt_them() {
    check_damage_outputs("npc_metropolice");
}

#[test]
fn queued_hits_cannot_kill_a_visible_corpse_twice() {
    check_damage_outputs("npc_barnacle");
}

fn check_damage_outputs(class: &str) {
    let mut properties = vec![("classname".to_owned(), class.to_owned())];
    // Each output goes to a target of its own name, far ahead.
    let far = |output: &str| (output.to_owned(), format!("{output},Trigger,,1000,-1"));
    properties.extend(OUTPUTS.map(far));
    let world = World {
        entities: vec![Entity { properties }],
        ..Default::default()
    };
    let (mut scene, mut physics) = (Scene::new(&world), Physics::new(&world));
    scene.io_trace = Some(crate::entities::IoTrace::default());
    let mut inventory = Inventory::default();
    let mut hit = |shares: &[f32], attacker: Attacker| {
        let full = npc_max_health(&scene, &world.entities[0], 0);
        let blow = |share: &f32| Damage {
            target: DamageTarget::Entity(0),
            amount: full * share,
            kind: DMG_BULLET,
            dissolve: false,
            direction: Vec3::X,
            origin: Vec3::ZERO,
            attacker,
        };
        let blows = shares.iter().map(blow).collect();
        inventory.apply_projectile_damage(blows, &world, &mut scene, &mut physics);
        // The AI has read them by the next tick.
        scene.npc_damage.clear();
        let lines = scene.io_trace.as_mut().unwrap().take_lines(&world);
        let target = |line: &String| Some(line.split_once("-> (")?.1.split_once(',')?.0.to_owned());
        lines.iter().filter_map(target).collect::<Vec<_>>()
    };
    assert_eq!(hit(&[0.1, 0.1], Attacker::Player), OUTPUTS[..3]);
    assert_eq!(hit(&[0.1], Attacker::None), OUTPUTS[..1]);
    assert_eq!(hit(&[0.3], Attacker::Player), OUTPUTS[..4], "40 % left");
    assert_eq!(hit(&[1., 1.], Attacker::Player), OUTPUTS);
    assert!(hit(&[1.], Attacker::Player).is_empty());
    assert_eq!(inventory.kills, 1);
    assert_eq!(npc_health(&scene, &world.entities[0], 0), 0.);
    assert_eq!(scene.states[0].is_visible(), class == "npc_barnacle");
}
