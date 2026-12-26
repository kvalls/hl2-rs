//! IgnoreDangerSounds: how long an NPC takes no notice of danger.
use super::{entity, player_at, run, Rig};
use crate::ai::conditions::{COND_HEAR_DANGER, COND_NO_HEAR_DANGER};
use crate::ai::runtime::AiRuntime;
use crate::ai::senses::sound;
use crate::entities::Scene;
use crate::npc::Controller;
use crate::physics::Physics;
use glam::Vec3;
use modkit_core::World;

fn cop_by_a_barrel() -> Rig {
    let cop = entity(&[
        ("classname", "npc_metropolice"),
        ("targetname", "mudcop_1"),
        ("additionalequipment", "weapon_pistol"),
    ]);
    let world = World {
        entities: vec![cop],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    ai.enabled = true;
    ai.ignore_player = true;
    let mut rig = Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        controller: Controller::new(None, Default::default()),
        ai,
        world,
    };
    run(&mut rig, 20, player_at(-2000.));
    rig
}

/// Whether he hears a danger next to him within the next 0.3 s, a few of his thinks.
fn is_scared(r: &mut Rig) -> bool {
    let (at, now) = (Vec3::new(60., 0., 0.), r.scene.time);
    r.ai.sounds.insert(sound::DANGER, at, 400., 0.3, None, now);
    let mut scared = false;
    for _ in 0..20 {
        run(r, 1, player_at(-2000.));
        let heard = r.ai.actors[&0].npc.conditions;
        assert!(!(heard.has(COND_HEAR_DANGER) && heard.has(COND_NO_HEAR_DANGER)));
        scared |= heard.has(COND_HEAR_DANGER);
    }
    scared
}

#[test]
fn a_cop_told_to_ignore_danger_hears_none_until_the_time_is_over() {
    let mut r = cop_by_a_barrel();
    assert!(is_scared(&mut r));
    let message = |seconds: &str| (0, "ignoredangersounds".to_owned(), seconds.to_owned(), 0);
    let mut r = cop_by_a_barrel();
    r.scene.ai_inputs.push(message("1.5"));
    assert!(!is_scared(&mut r));
    run(&mut r, 90, player_at(-2000.));
    assert!(is_scared(&mut r));
    // Without a number: ten seconds.
    let mut r = cop_by_a_barrel();
    r.scene.ai_inputs.push(message(""));
    run(&mut r, 600, player_at(-2000.));
    assert!(!is_scared(&mut r));
    run(&mut r, 60, player_at(-2000.));
    assert!(is_scared(&mut r));
}
