use super::*;

fn rig_of(entities: Vec<Entity>) -> Rig {
    let world = World {
        entities,
        ..Default::default()
    };
    let (scene, physics) = (Scene::new(&world), Physics::new(&world));
    let mut ai = AiRuntime::new(&world, None);
    ai.enabled = true;
    Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    }
}
#[test]
fn who_waits_to_be_seen_notices_nobody_until_the_player_looks() {
    // A pigeon beside a cop it would fly from; nothing stands in the way.
    let bird = |flags| {
        entity(&[
            ("classname", "npc_pigeon"),
            ("origin", "300 0 0"),
            ("angles", "0 180 0"),
            ("spawnflags", flags),
        ])
    };
    let cop = entity(&[("classname", "npc_metropolice"), ("origin", "200 0 0")]);
    let scared = |r: &Rig| {
        r.ai.actors[&0].npc.enemy.is_some()
            || r.ai.actors[&0].npc.schedule.as_deref() == Some("SCHED_CROW_FLY_AWAY")
    };
    let mut r = rig_of(vec![bird("4"), cop.clone()]);
    run(&mut r, 30, player_at(-900.));
    assert!(scared(&r));
    let mut r = rig_of(vec![bird("5"), cop]);
    let mut player = player_at(-900.);
    player.facing = Vec3::NEG_X;
    run(&mut r, 100, player);
    assert!(!scared(&r));
    player.facing = Vec3::X;
    run(&mut r, 30, player);
    assert!(scared(&r));
}
#[test]
fn nobody_out_of_the_players_pvs_looks_or_listens_unless_he_fights() {
    let mut r = rig_of(vec![entity(&[
        ("classname", "npc_metropolice"),
        ("origin", "0 0 0"),
        ("additionalequipment", "weapon_pistol"),
    ])]);
    r.scene.look_targets.set_pvs(Default::default(), 0.01);
    run(&mut r, 40, player_at(400.));
    assert_eq!(r.ai.actors[&0].npc.enemy, None);
    r.scene.look_targets.set_pvs([0].into(), 0.01);
    run(&mut r, 20, player_at(400.));
    assert_eq!(r.ai.actors[&0].npc.enemy, Some(PLAYER));
    assert_eq!(r.ai.actors[&0].npc.state, NpcState::Combat);
    r.scene.look_targets.set_pvs(Default::default(), 0.01);
    run(&mut r, 20, player_at(400.));
    assert!(r.ai.actors[&0].npc.conditions.has(COND_SEE_ENEMY));
}

#[test]
fn an_npc_placed_to_wait_for_a_script_waits_until_it_is_hurt() {
    let soldier = |flags: &str| {
        let soldier = entity(&[
            ("classname", "npc_combine_s"),
            ("origin", "450 0 0"),
            ("spawnflags", flags),
        ]);
        let world = World {
            entities: vec![soldier],
            ..Default::default()
        };
        let mut r = Rig {
            scene: Scene::new(&world),
            physics: Physics::new(&world),
            controller: Controller::new(None, Default::default()),
            ai: AiRuntime::new(&world, None),
            world,
        };
        r.ai.enabled = true;
        run(&mut r, 60, player_at(900.));
        let waiting = r.ai.actors[&0].npc.schedule.clone().unwrap_or_default();
        r.ai.actors.get_mut(&0).unwrap().damage_taken = 5.;
        run(&mut r, 20, player_at(900.));
        let after = r.ai.actors[&0].npc.schedule.clone().unwrap_or_default();
        [waiting, after]
    };
    let [waiting, hurt] = soldier("128");
    assert_eq!(waiting, "SCHED_WAIT_FOR_SCRIPT");
    assert_ne!(hurt, "SCHED_WAIT_FOR_SCRIPT");
    assert_ne!(soldier("0")[0], "SCHED_WAIT_FOR_SCRIPT");
}
