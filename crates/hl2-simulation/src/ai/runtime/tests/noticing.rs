use super::*;

#[test]
fn target_changes_replace_both_feet_and_eyes() {
    let mut world = world();
    let target = world.entities.len();
    world.entities.push(entity(&[
        ("classname", "npc_vortigaunt"),
        ("origin", "-80 0 12"),
    ]));
    let scene = Scene::new(&world);
    let mut ai = AiRuntime::new(&world, None);
    let player = PlayerState {
        feet: Vec3::new(100., 0., 8.),
        facing: Vec3::X,
        crouched: true,
        ..Default::default()
    };
    ai.actors.get_mut(&0).unwrap().npc.enemy = Some(target);
    let mut ctx = ai.context(0, &world, &scene, player, 0., 0.);
    assert_eq!(ctx.eye(), Vec3::Z * 72.);
    assert_eq!(ctx.enemy_eye, Some(Vec3::new(-80., 0., 55.)));
    assert_eq!(ctx.enemy_sees_me, Some(true));
    let npc = &mut ai.actors.get_mut(&0).unwrap().npc;
    npc.enemies.update(Some(target), Vec3::Y, 0., true, 1.);
    ai.update_target(&mut ctx, 0, &world, &scene, player);
    assert_eq!(ctx.enemy_lkp, Some(Vec3::Y));
    ai.actors.get_mut(&0).unwrap().npc.enemy = Some(PLAYER);
    ai.update_target(&mut ctx, 0, &world, &scene, player);
    assert_eq!(ctx.enemy, Some((PLAYER, player.feet)));
    assert_eq!(ctx.enemy_eye, Some(Vec3::new(100., 0., 36.)));
    assert_eq!(ctx.enemy_sees_me, Some(false));
    assert_eq!(ctx.enemy_lkp, None);
    ai.actors.get_mut(&0).unwrap().npc.enemy = None;
    ai.update_target(&mut ctx, 0, &world, &scene, player);
    assert_eq!(
        (ctx.enemy, ctx.enemy_eye, ctx.enemy_sees_me),
        (None, None, None)
    );
}

#[test]
fn a_visible_corpse_stops_being_a_target_before_the_next_think() {
    let mut r = npc_rig(
        "npc_metropolice",
        &[("additionalequipment", "weapon_pistol")],
    );
    let player = player_at(-3000.);
    r.ai.set_player_disposition(0, Some(Disposition::LI));
    run(&mut r, 12, player);
    // Populate the sight cache before registering a stationary target at runtime.
    let target = entity(&[("classname", "npc_barnacle"), ("origin", "300 0 96")]);
    let id = r.scene.spawn_entity(&mut r.world, target);
    assert!(r.ai.add_actor(id, &r.world.entities[id]));
    r.ai.set_player_disposition(id, Some(Disposition::HT));
    run(&mut r, 20, player);
    let mut ctx =
        r.ai.context(0, &r.world, &r.scene, player, r.scene.time, 0.);
    assert_eq!(ctx.enemy, Some((id, r.scene.states[id].origin)));
    assert!(ctx.enemy_lkp.is_some());
    let aim = |r: &mut Rig| {
        r.ai.weapon_aim(0, (&r.world, &r.scene), player, r.scene.time)
    };
    let victim = |r: &Rig| {
        let start = Vec3::Z * 72.;
        r.ai.melee_victim(
            0,
            &r.world,
            &r.scene,
            start,
            start + Vec3::X * 320.,
            Vec3::ZERO,
            Vec3::ZERO,
        )
    };
    assert!(aim(&mut r).is_some());
    assert_eq!(victim(&r), Some(id));
    // As in the damage path, the body remains on screen while the actor dies.
    r.scene.states[id].corpse = true;
    assert!(r.scene.states[id].is_visible());
    r.ai.update_target(&mut ctx, 0, &r.world, &r.scene, player);
    assert_eq!((ctx.enemy, ctx.enemy_eye), (None, None));
    assert_eq!((ctx.enemy_lkp, ctx.enemy_sees_me), (None, None));
    assert!(aim(&mut r).is_none());
    assert_eq!(victim(&r), None);
    run(&mut r, 12, player);
    let observer = &r.ai.actors[&0].npc;
    assert_eq!(observer.enemy, None);
    assert!(observer.enemies.find(Some(id)).is_none());
    assert!(r.scene.states[id].is_visible());
}

#[test]
fn a_stale_claw_target_cannot_expose_another_actor_behind_a_wall() {
    // The animation event arrives before the next sensing pass clears the old target.
    let hit = |enemy, corpse, wall: bool| {
        let mut world = World {
            entities: vec![
                entity(&[("classname", "npc_zombie"), ("origin", "0 0 0")]),
                entity(&[("classname", "npc_cscanner"), ("origin", "64 0 36")]),
                entity(&[("classname", "npc_metropolice"), ("origin", "52 0 0")]),
            ],
            ..Default::default()
        };
        if wall {
            world.brushes.push(modkit_core::Brush::cuboid(
                Vec3::new(22., -32., 0.),
                Vec3::new(26., 32., 96.),
                1,
            ));
        }
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        ai.relationship_overrides.insert((0, 2), Disposition::HT);
        let actor = ai.actors.get_mut(&0).unwrap();
        actor.npc.enemy = enemy;
        actor.class.requests_mut().push(CopRequest::Claw {
            start: Vec3::Z * center_z(&world, 0),
            forward: Vec3::X,
            punch: Vec3::ZERO,
            impulse: Vec3::ZERO,
            reach: zombie::CLAW_REACH,
            bite: false,
            damage: None,
        });
        scene.states[1].corpse = corpse;
        ai.apply_requests(0, &world, &mut scene, &physics, player_at(-500.));
        ai.melee_hits.first().map(|h| h.victim)
    };
    assert_eq!(hit(Some(1), false, false), Some(2));
    assert_eq!(hit(Some(1), false, true), None);
    assert_eq!(hit(Some(1), true, true), None);
    assert_eq!(hit(Some(99), true, true), None);
    // A genuinely untargeted event is still free to hit an actor in the open.
    assert_eq!(hit(None, true, false), Some(2));
}

#[test]
fn a_standing_player_sees_high_eyes_over_a_low_wall() {
    let mut world = world();
    world.brushes.push(modkit_core::Brush::cuboid(
        Vec3::new(-51., -8., 0.),
        Vec3::new(-49., 8., 66.),
        1,
    ));
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let mut player = player_at(-100.);
    player.facing = Vec3::X;
    // At the wall, the standing sight line rises from 64 to 68 units.
    assert!(requests::seen_by(player, 0, &world, &scene, &physics));
    player.crouched = true;
    assert!(!requests::seen_by(player, 0, &world, &scene, &physics));
}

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
