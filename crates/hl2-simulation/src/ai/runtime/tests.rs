use super::*;
use crate::ai::conditions::COND_PROVOKED;
use modkit_core::Entity;

mod escort;
mod scripting;
mod squad_recall;
mod squad_use;

fn entity(pairs: &[(&str, &str)]) -> Entity {
    Entity {
        properties: pairs
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
    }
}

#[test]
fn a_gun_aims_at_a_manhacks_centered_body() {
    let mut world = world();
    let manhack = world.entities.len();
    world.entities.push(entity(&[
        ("classname", "npc_manhack"),
        ("origin", "120 0 100"),
    ]));
    let scene = Scene::new(&world);
    let mut ai = AiRuntime::new(&world, None);
    ai.actors.get_mut(&0).unwrap().npc.enemy = Some(manhack);
    for _ in 0..32 {
        let (_, target, _) = ai
            .weapon_aim(0, (&world, &scene), PlayerState::default(), 0.)
            .unwrap();
        assert_eq!(target.truncate(), glam::vec2(120., 0.));
        assert!((100. ..=100. + crate::ai::manhack::EYE_HEIGHT).contains(&target.z));
    }
}
/// A cop at the origin facing +X, a police goal with the player as its target and a
/// relay that counts the goal's first warning (synthetic map data).
fn world() -> World {
    World {
        entities: vec![
            entity(&[
                ("classname", "npc_metropolice"),
                ("targetname", "cop"),
                ("origin", "0 0 0"),
                ("additionalequipment", "weapon_stunstick"),
            ]),
            entity(&[
                ("classname", "ai_goal_police"),
                ("targetname", "post"),
                ("origin", "0 0 9"),
                ("angles", "0 0 0"),
                ("PoliceRadius", "100"),
                ("PoliceTarget", "!player"),
                ("OnFirstWarning", "counter,Add,1,0,-1"),
            ]),
            entity(&[
                ("classname", "env_global"),
                ("globalstate", "gordon_precriminal"),
                ("initialstate", "1"),
                ("spawnflags", "1"),
            ]),
        ],
        ..Default::default()
    }
}
struct Rig {
    world: World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
    ai: AiRuntime,
}
fn rig() -> Rig {
    let world = world();
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    }
}
fn run(r: &mut Rig, ticks: usize, player: PlayerState) {
    for _ in 0..ticks {
        r.scene.time += 0.015;
        r.ai.tick(
            &r.world,
            &mut r.scene,
            &mut r.controller,
            &r.physics,
            &[],
            player,
        );
    }
}
fn player_at(x: f32) -> PlayerState {
    PlayerState {
        feet: Vec3::new(x, 0., 0.),
        on_ground: true,
        ..Default::default()
    }
}

fn npc_rig(class: &str, settings: &[(&str, &str)]) -> Rig {
    let mut properties = vec![("classname", class), ("origin", "0 0 0")];
    properties.extend_from_slice(settings);
    let world = World {
        entities: vec![entity(&properties)],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    ai.enabled = true;
    Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        controller: Controller::new(None, Default::default()),
        world,
        ai,
    }
}

#[test]
fn quiet_distant_actor_decides_less_often_and_recovers_on_approach() {
    let mut r = npc_rig("npc_combine_s", &[]);
    r.scene.look_targets.set_pvs(Default::default(), 0.001);
    let far = PlayerState {
        noclip: true,
        ..player_at(2000.)
    };
    run(&mut r, 80, far);
    assert_eq!(r.ai.actors[&0].decisions.interval, 0.6);
    let distant = r.ai.actors[&0].decisions.count;
    assert!(distant <= 3);
    let near = PlayerState {
        noclip: true,
        ..player_at(100.)
    };
    run(&mut r, 8, near);
    assert!(r.ai.actors[&0].decisions.count > distant);
    assert_eq!(r.ai.actors[&0].decisions.interval, THINK_INTERVAL);
    run(&mut r, 80, near);
    assert!(r.ai.actors[&0].decisions.count - distant >= 10);
}

#[test]
fn untracked_always_think_and_threatened_actors_keep_full_decision_cadence() {
    let far = PlayerState {
        noclip: true,
        ..player_at(2000.)
    };
    let mut r = npc_rig("npc_combine_s", &[]);
    run(&mut r, 15, far);
    assert_eq!(r.ai.actors[&0].decisions.interval, THINK_INTERVAL);
    r.scene.look_targets.set_pvs(Default::default(), 0.001);
    run(&mut r, 8, far);
    assert_eq!(r.ai.actors[&0].decisions.interval, 0.6);
    let before = r.ai.actors[&0].decisions.count;
    r.ai.actors.get_mut(&0).unwrap().damage_taken = 5.;
    run(&mut r, 1, far);
    assert_eq!(r.ai.actors[&0].decisions.count, before + 1);

    let mut always = npc_rig("npc_combine_s", &[("spawnflags", "1024")]);
    always.scene.look_targets.set_pvs(Default::default(), 0.001);
    run(&mut always, 15, far);
    assert_eq!(always.ai.actors[&0].decisions.interval, THINK_INTERVAL);
}

#[test]
fn civilians_and_active_actbusy_goals_keep_their_decision_cadence() {
    let far = PlayerState {
        noclip: true,
        ..player_at(2000.)
    };
    let mut citizen = npc_rig("npc_citizen", &[]);
    citizen
        .scene
        .look_targets
        .set_pvs(Default::default(), 0.001);
    run(&mut citizen, 30, far);
    assert_eq!(citizen.ai.actors[&0].decisions.interval, THINK_INTERVAL);

    let mut soldier = npc_rig("npc_citizen", &[("citizentype", "3")]);
    soldier
        .scene
        .look_targets
        .set_pvs(Default::default(), 0.001);
    soldier
        .ai
        .actors
        .get_mut(&0)
        .unwrap()
        .class
        .actbusy_mut()
        .unwrap()
        .enabled = true;
    run(&mut soldier, 30, far);
    assert_eq!(soldier.ai.actors[&0].decisions.interval, THINK_INTERVAL);
}

#[test]
fn authored_pvs_sleep_preserves_collision_and_wakes_when_visible() {
    let mut r = npc_rig(
        "npc_combine_s",
        &[
            ("sleepstate", "2"),
            ("OnSleep", "relay,Trigger,,0,-1"),
            ("OnWake", "relay,Trigger,,0,-1"),
        ],
    );
    let far = PlayerState {
        noclip: true,
        ..player_at(2000.)
    };
    r.scene.look_targets.set_pvs(Default::default(), 0.001);
    run(&mut r, 20, far);
    assert!(r.scene.states[0].ai_sleeping);
    assert!(r.scene.states[0].collides());
    assert_eq!(r.ai.actors[&0].decisions.count, 0);
    assert_eq!(r.scene.diagnostics.outputs_fired, 1);
    r.scene.look_targets.set_pvs([0].into(), 0.3);
    run(&mut r, 1, far);
    assert!(!r.scene.states[0].ai_sleeping);
    assert_eq!(r.ai.actors[&0].decisions.count, 1);
    assert_eq!(r.scene.diagnostics.outputs_fired, 2);
    r.scene.look_targets.set_pvs(Default::default(), 0.315);
    run(&mut r, 1, far);
    assert!(!r.scene.states[0].ai_sleeping);
}

#[test]
fn authored_radius_respects_notarget_and_wake_input_resumes_ai() {
    let mut r = npc_rig(
        "npc_combine_s",
        &[("sleepstate", "3"), ("wakeradius", "160")],
    );
    let near = player_at(80.);
    r.ai.ignore_player = true;
    run(&mut r, 2, near);
    assert!(r.scene.states[0].ai_sleeping);
    r.ai.ignore_player = false;
    run(&mut r, 1, near);
    assert!(!r.scene.states[0].ai_sleeping);

    let mut r = npc_rig("npc_combine_s", &[("sleepstate", "3")]);
    run(&mut r, 2, near);
    r.scene.ai_inputs.push((0, "wake".into(), String::new(), 0));
    run(&mut r, 1, near);
    assert!(!r.scene.states[0].ai_sleeping);
    assert_eq!(r.ai.actors[&0].decisions.count, 1);
}

#[test]
fn authored_auto_pvs_after_seen_sleeps_only_after_first_visibility() {
    let mut r = npc_rig("npc_combine_s", &[("sleepstate", "5")]);
    let far = PlayerState {
        noclip: true,
        ..player_at(2000.)
    };
    for (tick, visible, sleeping) in [
        (1, false, false),
        (2, true, false),
        (3, false, true),
        (4, true, false),
    ] {
        let pvs = if visible {
            [0].into()
        } else {
            Default::default()
        };
        r.scene.look_targets.set_pvs(pvs, f64::from(tick) * 0.015);
        run(&mut r, 1, far);
        assert_eq!(r.scene.states[0].ai_sleeping, sleeping);
    }
}

#[test]
fn ai_is_off_by_default_and_shoves_a_close_player_when_enabled() {
    let mut r = rig();
    run(&mut r, 20, player_at(30.));
    assert!(r.ai.actors[&0].npc.schedule.is_none());
    assert!(r.scene.sounds.is_empty());
    r.ai.enabled = true;
    run(&mut r, 20, player_at(30.));
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    assert!(cop.precriminal);
    assert!(cop.warnings >= 1);
    assert!(r
        .scene
        .sounds
        .iter()
        .any(|s| s.name.starts_with("#METROPOLICE_BACK_UP") && s.origin.is_some()));
    assert!(r.ai.diagnostics.thinks >= 2);
}

#[test]
fn a_provocation_between_thinks_waits_for_a_schedule_that_answers_it() {
    let mut r = rig();
    r.ai.enabled = true;
    let provoked = |r: &Rig| r.ai.actors[&0].npc.conditions.has(COND_PROVOKED);
    let start = |r: &mut Rig, schedule: &str| {
        let npc = &mut r.ai.actors.get_mut(&0).unwrap().npc;
        npc.force_schedule(schedule);
        npc.conditions.set(COND_PROVOKED);
    };
    // SCHED_FAIL waits a second and does not mind being provoked.
    start(&mut r, "SCHED_FAIL");
    run(&mut r, 30, player_at(3000.));
    assert!(provoked(&r));
    start(&mut r, "SCHED_IDLE_STAND");
    run(&mut r, 30, player_at(3000.));
    assert!(!provoked(&r));
}

#[test]
fn an_assaulting_npc_looks_for_an_enemy_on_its_way() {
    let mut r = rig();
    let schedules = std::mem::take(&mut r.ai.schedules);
    let actor = r.ai.actors.get_mut(&0).unwrap();
    let choice =
        |actor: &mut AiActor, now| gather::enemy_choice(actor, &schedules, (false, false), now);
    let walk = &schedules.0["SCHED_MOVE_TO_ASSAULT_POINT"].tasks;
    let wait = walk.iter().position(|t| t.0 == "TASK_WAIT_FOR_MOVEMENT");
    actor.npc.force_schedule("SCHED_MOVE_TO_ASSAULT_POINT");
    actor.npc.task = wait.unwrap();
    assert_eq!(choice(actor, 5.), EnemyChoice::Skipped);
    actor.class.cop_mut().unwrap().running_assault = true;
    assert_eq!(choice(actor, 5.), EnemyChoice::Sought);
    // The same enemy for a second: a better one may have come.
    actor.npc.set_enemy(Some(PLAYER), 5.);
    assert_eq!(choice(actor, 5.5), EnemyChoice::Skipped);
    assert_eq!(choice(actor, 6.1), EnemyChoice::Sought);
    actor.npc.force_schedule("SCHED_IDLE_STAND");
    assert_eq!(choice(actor, 6.1), EnemyChoice::Open);
}

#[test]
fn using_a_calm_cop_counts_as_bothering_him() {
    let mut r = rig();
    let far = player_at(500.);
    assert!(!r.ai.player_used(0, &r.world, &mut r.scene, &r.physics, far));
    r.ai.enabled = true;
    run(&mut r, 5, far);
    assert!(!r.ai.player_used(2, &r.world, &mut r.scene, &r.physics, far));
    for _ in 0..3 {
        assert!(r.ai.player_used(0, &r.world, &mut r.scene, &r.physics, far));
    }
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    assert_eq!(
        cop.warnings,
        super::super::metropolice::METROPOLICE_MAX_WARNINGS
    );
    assert!(r
        .scene
        .sounds
        .iter()
        .any(|s| s.name.starts_with("#METROPOLICE_BACK_UP")));
}

#[test]
fn a_pooled_cop_is_hidden_until_placed_then_thinks() {
    let mut world = World {
        entities: vec![entity(&[
            ("classname", "env_global"),
            ("globalstate", "gordon_precriminal"),
            ("initialstate", "1"),
            ("spawnflags", "1"),
        ])],
        ..Default::default()
    };
    crate::ai::spawn::append_pool(&mut world);
    let id = crate::ai::spawn::free_slot(&world, "npc_metropolice", &Default::default()).unwrap();
    let mut r = Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        ai: AiRuntime::new(&world, None),
        controller: Controller::new(None, Default::default()),
        world,
    };
    r.ai.enabled = true;
    assert!(!r.scene.states[id].visible);
    run(&mut r, 20, player_at(30.));
    assert_eq!(r.ai.diagnostics.thinks, 0, "hidden slots do not think");
    r.scene.states[id].origin = Vec3::ZERO;
    r.scene.states[id].visible = true;
    r.ai.set_equipment(id, "npc_metropolice", "weapon_stunstick");
    run(&mut r, 20, player_at(30.));
    let cop = r.ai.actors[&id].class.cop().expect("cop");
    assert!(cop.has_baton && cop.warnings >= 1);
}

#[test]
fn debug_switches_ignore_the_player_and_stop_the_ai() {
    let mut r = rig();
    r.ai.enabled = true;
    r.ai.ignore_player = true;
    run(&mut r, 20, player_at(30.));
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    assert_eq!(cop.warnings, 0, "an ignored player is not shoved");
    r.ai.ignore_player = false;
    // F4 allegiance: a foe spawn hates the player, a friend never makes him its enemy.
    r.ai.set_player_disposition(0, Some(Disposition::HT));
    run(&mut r, 20, player_at(30.));
    assert_eq!(r.ai.actors[&0].npc.enemy, Some(PLAYER), "forced hate");
    r.ai.enabled = false;
    run(&mut r, 1, player_at(30.));
    assert!(r.ai.actors[&0].npc.schedule.is_none());
    assert!(r.ai.actors[&0].npc.enemy.is_none());
    r.ai.enabled = true;
    r.ai.set_player_disposition(0, Some(Disposition::LI));
    run(&mut r, 20, player_at(30.));
    assert_ne!(r.ai.actors[&0].npc.enemy, Some(PLAYER), "a friend");
}

#[test]
fn weapon_equip_goes_to_any_weapon_user_and_never_to_natural_attackers() {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_monk"),
                ("additionalequipment", "weapon_smg1"),
            ]),
            entity(&[
                ("classname", "npc_zombie"),
                ("additionalequipment", "weapon_smg1"),
            ]),
            entity(&[
                ("classname", "npc_citizen"),
                ("additionalequipment", "weapon_smg1"),
            ]),
        ],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    // Map additionalequipment: the monk holds it (his class has no AI layer here yet),
    // the zombie has no bits_CAP_USE_WEAPONS, the citizen's AI actor equips it.
    assert_eq!(ai.held_weapons[&0].class, "weapon_smg1");
    assert!(!ai.held_weapons.contains_key(&1));
    assert_eq!(ai.actors[&2].weapon.as_ref().unwrap().class, "weapon_smg1");
    assert!(ai.actors[&2].npc.shot_regulator.is_some());
    ai.set_equipment(1, "npc_zombie", "weapon_pistol");
    assert!(!ai.held_weapons.contains_key(&1));
    ai.set_equipment(0, "npc_monk", "");
    assert!(!ai.held_weapons.contains_key(&0), "unequipped");
    ai.set_equipment(0, "npc_monk", "weapon_ar2");
    assert_eq!(ai.held_weapons[&0].class, "weapon_ar2");
    ai.set_equipment(2, "npc_citizen", "weapon_ar2");
    assert_eq!(ai.actors[&2].weapon.as_ref().unwrap().class, "weapon_ar2");
    assert_eq!(
        ai.actors[&2].npc.shot_regulator.as_ref().unwrap().rule,
        npc_weapons::RegulatorRule::PlayerCompanion
    );
}

/// Weapon_TranslateActivity on every movement activity: a weapon given at runtime
/// (d1_trainstation_01's passengers get weapon_citizensuitcase by GiveWeapon) switches the
/// walk to the weapon's (luggage_walk_all); KillWeapon brings back the unarmed walk.
#[test]
fn a_given_weapon_switches_the_walk_variant() {
    use crate::npc::tests::named_locomotion;
    let world = World {
        entities: vec![entity(&[("classname", "npc_citizen")])],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    let mut controller = Controller::new(None, Default::default());
    let hull = crate::ai_hull::HullType::Human;
    let ground = crate::npc::ground_for_hull(hull, 1., 18., 1.).unwrap();
    let walk = named_locomotion("walk_all");
    controller
        .register_ai_actor(0, 1., ground, walk.clone())
        .unwrap();
    let suitcase = named_locomotion("luggage_walk_all");
    let variants = [
        ("".into(), walk),
        ("weapon_citizensuitcase".into(), suitcase),
    ];
    controller.set_locomotion_variants(0, variants.into_iter().collect());
    ai.give_weapon(&mut controller, 0, "npc_citizen", "weapon_citizensuitcase");
    assert_eq!(controller.walk_name(0), Some("luggage_walk_all"));
    ai.kill_weapon(&mut controller, 0, "npc_citizen");
    assert_eq!(controller.walk_name(0), Some("walk_all"));
    // A weapon without a variant on the model walks unarmed.
    ai.give_weapon(&mut controller, 0, "npc_citizen", "weapon_smg1");
    assert_eq!(controller.walk_name(0), Some("walk_all"));
}

/// ai_script_conditions without an actor: enabled at Activate (StartDisabled 0), it thinks
/// every 0.25 s and fires OnConditionsSatisfied once RequiredTime has passed with every
/// condition holding, then disables itself (SDK ai_scriptconditions.cpp EvaluationThink).
#[test]
fn script_conditions_fire_after_their_required_time_then_disable() {
    let mut conditions = entity(&[
        ("classname", "ai_script_conditions"),
        ("targetname", "cond"),
        ("StartDisabled", "0"),
        ("RequiredTime", "0.5"),
        ("PlayerActorFOV", "360"),
    ]);
    conditions
        .properties
        .push(("OnConditionsSatisfied".into(), "count,Add,1,0,-1".into()));
    let world = World {
        entities: vec![
            conditions,
            entity(&[("classname", "math_counter"), ("targetname", "count")]),
        ],
        ..Default::default()
    };
    let mut r = Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        ai: AiRuntime::new(&world, None),
        controller: Controller::new(None, Default::default()),
        world,
    };
    let mut fired_at = None;
    for tick in 0..100 {
        run(&mut r, 1, player_at(0.));
        r.scene.tick(&r.world, Vec3::ZERO, 0.);
        if fired_at.is_none() && r.scene.states[1].value == 1. {
            fired_at = Some(tick);
        }
    }
    // Enabled at the first tick: thinks at +0.25 (timer running), +0.5 (expired: fires).
    let fired_at = fired_at.expect("satisfied");
    assert!((33..=35).contains(&fired_at), "{fired_at}");
    assert_eq!(r.scene.states[1].value, 1., "fires once, then disabled");
}

/// A killed ai_script_conditions no longer thinks (d1_trainstation_03's break-in relay kills the
/// two that would start it).
#[test]
fn killed_script_conditions_stay_silent() {
    let mut conditions = entity(&[
        ("classname", "ai_script_conditions"),
        ("StartDisabled", "0"),
        ("RequiredTime", "0.5"),
        ("PlayerActorFOV", "360"),
    ]);
    let output = ("OnConditionsSatisfied", "count,Add,1,0,-1");
    (conditions.properties).push((output.0.into(), output.1.into()));
    let count = entity(&[("classname", "math_counter"), ("targetname", "count")]);
    let world = World {
        entities: vec![conditions, count],
        ..Default::default()
    };
    let mut r = Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        ai: AiRuntime::new(&world, None),
        controller: Controller::new(None, Default::default()),
        world,
    };
    run(&mut r, 10, player_at(0.));
    r.scene.send(0, "Kill", "");
    run(&mut r, 100, player_at(0.));
    assert_eq!(r.scene.states[1].value, 0.);
}

/// PlayerActorLOS 1 holds only while the actor sees the player: a notarget player
/// (FL_NOTARGET, our ignore_player) fails CBaseEntity::FVisible, so nothing fires.
#[test]
fn script_conditions_line_of_sight_fails_for_a_notarget_player() {
    for (notarget, fires) in [(false, true), (true, false)] {
        let mut conditions = entity(&[
            ("classname", "ai_script_conditions"),
            ("Actor", "witness"),
            ("PlayerActorLOS", "1"),
            ("PlayerActorFOV", "360"),
        ]);
        conditions
            .properties
            .push(("OnConditionsSatisfied".into(), "count,Add,1,0,-1".into()));
        let world = World {
            entities: vec![
                conditions,
                entity(&[("classname", "math_counter"), ("targetname", "count")]),
                entity(&[
                    ("classname", "npc_citizen"),
                    ("targetname", "witness"),
                    ("origin", "100 0 0"),
                ]),
            ],
            ..Default::default()
        };
        let mut r = Rig {
            scene: Scene::new(&world),
            physics: Physics::new(&world),
            ai: AiRuntime::new(&world, None),
            controller: Controller::new(None, Default::default()),
            world,
        };
        r.ai.ignore_player = notarget;
        for _ in 0..40 {
            run(&mut r, 1, player_at(0.));
            r.scene.tick(&r.world, Vec3::ZERO, 0.);
        }
        assert_eq!(r.scene.states[1].value == 1., fires, "notarget {notarget}");
    }
}

#[test]
fn a_runtime_spawned_cop_gets_an_actor_and_thinks() {
    let mut r = rig();
    r.ai.enabled = true;
    let cop = modkit_core::Entity {
        properties: vec![
            ("classname".into(), "npc_metropolice".into()),
            ("origin".into(), "0 60 0".into()),
            ("additionalequipment".into(), "weapon_stunstick".into()),
        ],
    };
    let id = r.scene.spawn_entity(&mut r.world, cop.clone());
    assert!(r.ai.add_actor(id, &cop));
    // Classes without an AI layer here (Kleiner: CAI_BaseActor, no combat).
    let kleiner = modkit_core::Entity {
        properties: vec![("classname".into(), "npc_kleiner".into())],
    };
    assert!(!r.ai.add_actor(id + 1, &kleiner));
    run(&mut r, 20, player_at(30.));
    let spawned = r.ai.actors[&id].class.cop().expect("cop");
    assert!(spawned.has_baton);
    assert!(r.ai.actors[&id].last_think > 0.);
}

#[test]
fn a_scene_does_not_take_an_npc_whose_schedule_ignores_interrupts() {
    // CBaseFlex's scene entry: the actbusy schedules (no interrupt but COND_PROVOKED)
    // keep the NPC; an interruptible schedule or a scripted_sequence does not.
    let mut r = rig();
    let set = |r: &mut Rig, s: &str| r.ai.actors.get_mut(&0).unwrap().npc.schedule = Some(s.into());
    set(&mut r, "SCHED_ACTBUSY_BUSY");
    assert!(r.ai.refuses_scene(0, &r.scene));
    set(&mut r, "SCHED_ACTBUSY_START_BUSYING");
    assert!(r.ai.refuses_scene(0, &r.scene));
    set(&mut r, "SCHED_IDLE_STAND");
    assert!(!r.ai.refuses_scene(0, &r.scene));
    set(&mut r, "SCHED_ACTBUSY_BUSY");
    r.scene.states[0].scripted_by = Some(2);
    assert!(!r.ai.refuses_scene(0, &r.scene));
}

#[test]
fn scripted_cops_are_left_to_their_script() {
    let mut r = rig();
    r.ai.enabled = true;
    r.scene.states[0].scripted_by = Some(2);
    run(&mut r, 20, player_at(30.));
    assert_eq!(r.ai.actors[&0].npc.state, NpcState::Script);
    assert!(r.ai.actors[&0].npc.schedule.is_none());
    assert!(r.scene.sounds.is_empty());
    assert!(r.ai.diagnostics.scripted_skips > 0);
    r.scene.states[0].scripted_by = None;
    run(&mut r, 10, player_at(30.));
    assert_ne!(r.ai.actors[&0].npc.state, NpcState::Script);
}

#[test]
fn policing_warns_a_noclip_player_like_native_notarget() {
    // The oracle runs noclip + notarget, and native still harasses at 80 units: the
    // policing conditions read the goal target, not the cop's senses.
    let mut r = rig();
    r.scene
        .ai_inputs
        .push((0, "setpolicegoal".into(), "post".into(), usize::MAX));
    r.ai.enabled = true;
    let player = PlayerState {
        noclip: true,
        ..player_at(150.)
    };
    run(&mut r, 40, player);
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    let policing = cop.policing.as_ref().unwrap();
    assert!(policing.warnings >= 1, "{:?}", r.ai.actors[&0].npc.schedule);
    // One warning per 4-6 s: the warn schedule does not fail and re-warn at once.
    run(&mut r, 150, player);
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    let policing = cop.policing.as_ref().unwrap();
    assert_eq!(policing.warnings, 1, "{:?}", r.ai.actors[&0].npc.schedule);
    assert!(!policing.hostile);
    // The idle stand is interrupted once the next harass time passes (4-6 s), not
    // only when its own wait ends.
    run(&mut r, 300, player);
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    assert_eq!(cop.policing.as_ref().unwrap().warnings, 2);
}

#[test]
fn assault_goal_and_scripted_schedule_inputs_reach_the_cop() {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_metropolice"),
                ("targetname", "cop1"),
                ("origin", "450 0 0"),
                ("additionalequipment", "weapon_pistol"),
            ]),
            entity(&[
                ("classname", "ai_goal_assault"),
                ("targetname", "cop1_assault"),
                ("actor", "cop1"),
                ("rallypoint", "cop1_rp"),
                ("AssaultCue", "1"),
            ]),
            entity(&[
                ("classname", "assault_rallypoint"),
                ("targetname", "cop1_rp"),
                ("origin", "632 0 32"),
                ("angles", "0 180 0"),
                ("assaultpoint", "cop1_ap"),
                ("priority", "1"),
            ]),
            entity(&[
                ("classname", "assault_assaultpoint"),
                ("targetname", "cop1_ap"),
                ("origin", "632 0 8"),
                ("assaulttimeout", "3.0"),
            ]),
            entity(&[
                ("classname", "aiscripted_schedule"),
                ("targetname", "cop1_sched"),
                ("m_iszEntity", "cop1"),
                ("goalent", "cop1_goal"),
                ("schedule", "2"),
            ]),
            entity(&[
                ("classname", "info_target"),
                ("targetname", "cop1_goal"),
                ("origin", "376 -60 0"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    let far = player_at(-2000.);
    // StartSchedule: a run to the goal entity, once (no SF_SCRIPT_REPEATABLE).
    r.scene
        .ai_inputs
        .push((4, "startschedule".into(), String::new(), usize::MAX));
    run(&mut r, 1, far);
    let actor = &r.ai.actors[&0];
    assert_eq!(
        actor.npc.schedule.as_deref(),
        Some("SCHED_AISCRIPTED_MOVE_TO_GOAL")
    );
    assert_eq!(
        actor.npc.script_goal,
        Some((Vec3::new(376., -60., 0.), true))
    );
    r.ai.actors.get_mut(&0).unwrap().npc.schedule = None;
    r.scene
        .ai_inputs
        .push((4, "startschedule".into(), String::new(), usize::MAX));
    run(&mut r, 1, far);
    assert!(r.ai.actors[&0].npc.schedule.is_none());
    // Activate: the rally point is locked by the cop, the assault point resolved.
    r.scene
        .ai_inputs
        .push((1, "activate".into(), String::new(), usize::MAX));
    run(&mut r, 1, far);
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    let assault = cop.assault.as_ref().expect("assault");
    assert!(assault.active());
    assert_eq!(assault.rally.entity, 2);
    assert_eq!(assault.rally.yaw, 180.);
    assert_eq!(assault.point.entity, 3);
    assert_eq!(r.ai.rally_locks.get(&2), Some(&0));
    // BeginAssault cues it; Deactivate disables it and frees the rally point.
    r.scene
        .ai_inputs
        .push((1, "beginassault".into(), String::new(), usize::MAX));
    r.scene
        .ai_inputs
        .push((1, "deactivate".into(), String::new(), usize::MAX));
    run(&mut r, 1, far);
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    let assault = cop.assault.as_ref().unwrap();
    assert_eq!(assault.received, super::super::assault::Cue::EntityInput);
    assert!(!assault.active());
    assert!(r.ai.rally_locks.is_empty());
}
/// A scanner beside the player, with `gordon_precriminal` on or off.
fn scanner_rig(precriminal: &str) -> Rig {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_cscanner"),
                ("targetname", "eye"),
                ("origin", "100 0 64"),
                ("angles", "0 180 0"),
            ]),
            entity(&[
                ("classname", "env_global"),
                ("globalstate", "gordon_precriminal"),
                ("initialstate", precriminal),
                ("spawnflags", "1"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    }
}

#[test]
fn a_scanner_killed_low_goes_at_once_in_a_blast_and_its_death_cry() {
    let mut r = scanner_rig("0");
    r.ai.enabled = true;
    r.scene.states[0].corpse = true;
    run(&mut r, 2, player_at(0.));
    assert!(r.scene.states[0].killed && !r.scene.states[0].visible);
    assert_eq!(r.scene.prop_explosions.len(), 1);
    let cry = crate::ai::scanner::DIE;
    assert!(r.scene.sounds.iter().any(|sound| sound.name == cry));
}

#[test]
fn a_diving_scanner_keeps_falling_then_strikes_the_player() {
    let mut r = scanner_rig("0");
    r.ai.enabled = true;
    r.scene.states[0].origin = Vec3::new(300., 0., 400.);
    let feet = player_at(0.);
    run(&mut r, 8, feet);
    // A dive holds its line and its noise can carry it past: this one flies the line itself.
    if let Some(AiClass::Scanner(s)) = r.ai.actors.get_mut(&0).map(|a| &mut a.class) {
        s.bob = Vec3::ZERO;
        s.hover.velocity = Vec3::ZERO;
    }
    r.scene.states[0].corpse = true;
    run(&mut r, 2, feet);
    assert!(!r.scene.states[0].killed, "it is on its way down");
    assert!(r.scene.states[0].origin.z < 400.);
    run(&mut r, 400, feet);
    assert!(r.scene.states[0].killed, "it arrived");
    assert_eq!(r.ai.player_hits.len(), 1);
    assert_eq!(r.ai.player_hits[0].damage, 25.);
}

#[test]
fn a_scanner_leaves_a_precriminal_player_alone_and_hunts_him_afterwards() {
    let mut spared = scanner_rig("1");
    spared.ai.enabled = true;
    run(&mut spared, 40, player_at(0.));
    assert!(spared.ai.diagnostics.thinks >= 2);
    assert_eq!(spared.ai.actors[&0].npc.enemy, None);
    let mut hunted = scanner_rig("0");
    hunted.ai.enabled = true;
    run(&mut hunted, 40, player_at(0.));
    assert_eq!(hunted.ai.actors[&0].npc.enemy, Some(PLAYER));
}

#[test]
fn friend_and_foe_cops_target_each_other_and_relationships_override_classes() {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_metropolice"),
                ("targetname", "friend"),
                ("origin", "0 0 0"),
                ("angles", "0 0 0"),
                ("additionalequipment", "weapon_pistol"),
            ]),
            entity(&[
                ("classname", "npc_metropolice"),
                ("targetname", "foe"),
                ("origin", "300 0 0"),
                ("angles", "0 180 0"),
                ("additionalequipment", "weapon_pistol"),
            ]),
            entity(&[
                ("classname", "npc_citizen"),
                ("targetname", "bystander"),
                ("origin", "0 300 0"),
            ]),
            entity(&[
                ("classname", "ai_relationship"),
                ("subject", "npc_metropolice"),
                ("target", "bystander"),
                ("disposition", "1"),
                ("StartActive", "1"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    // Same class, no allegiances: the SDK table says neutral.
    assert_eq!(r.ai.npc_disposition(&r.world, 0, 1, true), Disposition::NU);
    r.ai.set_player_disposition(0, Some(Disposition::LI));
    r.ai.set_player_disposition(1, Some(Disposition::HT));
    assert_eq!(r.ai.npc_disposition(&r.world, 0, 1, true), Disposition::HT);
    assert_eq!(r.ai.npc_disposition(&r.world, 1, 0, true), Disposition::HT);
    r.ai.enabled = true;
    run(&mut r, 20, player_at(-3000.));
    assert_eq!(r.ai.actors[&0].npc.enemy, Some(1));
    assert_eq!(r.ai.actors[&1].npc.enemy, Some(0));
    // StartActive ai_relationship: cops hate the passive citizen (class rule NU).
    assert_eq!(r.ai.npc_disposition(&r.world, 1, 2, true), Disposition::HT);
    // The AI report (pair-keyed overrides included) serializes.
    assert!(serde_json::to_string(&r.ai).is_ok());
    r.scene
        .ai_inputs
        .push((3, "revertrelationship".into(), String::new(), usize::MAX));
    run(&mut r, 1, player_at(-3000.));
    assert_eq!(r.ai.npc_disposition(&r.world, 1, 2, true), Disposition::NU);
    // A killed enemy is dropped (COND_ENEMY_DEAD) for the next one.
    r.scene.states[1].killed = true;
    run(&mut r, 10, player_at(-3000.));
    assert_eq!(r.ai.actors[&0].npc.enemy, None);
}
#[test]
fn an_npc_never_hurt_has_its_spawn_health_and_a_dead_one_none() {
    use crate::gameplay::{npc_health, npc_max_health, npc_spawn_health};
    let mut r = rig();
    let cop = &r.world.entities[0];
    let spawn = npc_spawn_health(&r.scene, cop);
    assert!(spawn > 0.);
    assert_eq!(r.scene.states[0].value, 0., "not set before a first hit");
    assert_eq!(npc_health(&r.scene, cop, 0), spawn);
    assert_eq!(npc_max_health(&r.scene, cop, 0), spawn);
    r.scene.npc_max_health.insert(0, spawn * 0.5);
    r.scene.states[0].killed = true;
    let cop = &r.world.entities[0];
    assert_eq!(npc_health(&r.scene, cop, 0), 0.);
    assert_eq!(npc_max_health(&r.scene, cop, 0), spawn * 0.5);
}
#[test]
fn hurt_and_killed_cops_speak_their_pain_and_death_lines() {
    let mut r = rig();
    r.ai.enabled = true;
    let health = crate::gameplay::npc_spawn_health(&r.scene, &r.world.entities[0]);
    // A first light hit (> 0.8 health): PAIN_LIGHT; another within a second: none.
    r.scene.states[0].value = health * 0.85;
    r.scene.npc_damage.push(crate::entities::NpcDamage::new(
        0,
        true,
        health * 0.15,
        Vec3::ZERO,
        0,
    ));
    r.scene
        .npc_damage
        .push(crate::entities::NpcDamage::new(0, true, 1., Vec3::ZERO, 0));
    run(&mut r, 1, player_at(-3000.));
    let spoken = |r: &Rig| -> Vec<String> {
        r.scene
            .sounds
            .iter()
            .filter(|s| s.name.starts_with('#'))
            .map(|s| s.name.clone())
            .collect()
    };
    assert_eq!(spoken(&r), ["#METROPOLICE_PAIN_LIGHT"]);
    // Killed: DeathSound once.
    r.scene.sounds.clear();
    r.scene.states[0].killed = true;
    r.scene
        .npc_damage
        .push(crate::entities::NpcDamage::new(0, true, 50., Vec3::ZERO, 0));
    r.scene
        .npc_damage
        .push(crate::entities::NpcDamage::new(0, true, 50., Vec3::ZERO, 0));
    run(&mut r, 1, player_at(-3000.));
    assert_eq!(spoken(&r), ["#METROPOLICE_DIE"]);
    assert_eq!(
        sentence_parameters("#COMBINE_DIE"),
        Some(COMBINE_SENTENCE_PARAMETERS)
    );
}
#[test]
fn squads_share_enemies_gate_lines_and_mourn_their_dead() {
    // Three soldiers of squad "s" (the last two face away from the player) and a
    // squadless one far away.
    let soldier = |name: &str, origin: &str, yaw: &str, squad: &str| {
        let angles = format!("0 {yaw} 0");
        let mut pairs = vec![
            ("classname", "npc_combine_s"),
            ("targetname", name),
            ("origin", origin),
            ("angles", angles.as_str()),
        ];
        if !squad.is_empty() {
            pairs.push(("squadname", squad));
        }
        entity(&pairs)
    };
    let world = World {
        entities: vec![
            soldier("a", "0 0 0", "0", "s"),
            soldier("b", "0 200 0", "180", "s"),
            soldier("c", "0 -200 0", "180", "s"),
            soldier("lone", "0 3000 0", "180", ""),
        ],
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
    let far = player_at(-5000.);
    run(&mut r, 1, far);
    let squad = &r.ai.squads["s"];
    assert_eq!(
        (squad.members.clone(), squad.leader()),
        (vec![0, 1, 2], Some(0))
    );
    assert!(r.ai.actors[&3].squad.is_none());
    // IN_SQUAD lines need a squad of two; NORMAL ones do not.
    let world = r.world.clone();
    assert!(!r.ai.say(3, "COMBINE_IDLE", &world, &mut r.scene));
    assert!(r.ai.say(3, "COMBINE_DANGER", &world, &mut r.scene));
    assert!(r.ai.say(0, "COMBINE_IDLE", &world, &mut r.scene));
    // The squad's sound gate: another member's normal line waits.
    assert!(!r.ai.say(1, "COMBINE_IDLE", &world, &mut r.scene));
    assert!(r.ai.say(1, "COMBINE_ALERT", &world, &mut r.scene));
    // Only the leader sees the player; SquadNewEnemy gives him to the others.
    run(&mut r, 12, player_at(300.));
    assert_eq!(r.ai.actors[&0].npc.enemy, Some(PLAYER));
    for member in [1, 2] {
        assert_eq!(
            r.ai.actors[&member].npc.enemy,
            Some(PLAYER),
            "member {member}"
        );
        assert!(r.ai.actors[&member]
            .npc
            .enemies
            .find(Some(PLAYER))
            .is_some());
    }
    assert!(r.ai.diagnostics.squad_events["new_enemy"] >= 2);
    assert!(r.ai.diagnostics.squad_events["memory"] >= 2);
    // A death: MAN_DOWN while two remain (one member speaks; the squad gate culls the
    // other's), LAST_OF_SQUAD for the last one. The earlier lines' waits are over.
    r.ai.squads.get_mut("s").expect("squad").sound_wait = 0.;
    r.ai.sound_wait.clear();
    r.scene.sounds.clear();
    r.scene.states[2].killed = true;
    run(&mut r, 1, far);
    assert_eq!(r.ai.squads["s"].members, [0, 1]);
    let spoken = |r: &Rig| -> Vec<String> {
        r.scene
            .sounds
            .iter()
            .filter(|s| {
                s.name.starts_with("#COMBINE_MAN_DOWN") || s.name.starts_with("#COMBINE_LAST")
            })
            .map(|s| s.name.clone())
            .collect()
    };
    assert_eq!(spoken(&r), ["#COMBINE_MAN_DOWN"]);
    r.scene.sounds.clear();
    r.scene.states[1].killed = true;
    run(&mut r, 1, far);
    assert_eq!(spoken(&r), ["#COMBINE_LAST_OF_SQUAD"]);
    assert_eq!(r.ai.squads["s"].leader(), None);
}
#[test]
fn squad_cops_ask_and_answer_idle_chatter_and_harass_a_near_player_once() {
    let cop = |name: &str, x: &str| {
        entity(&[
            ("classname", "npc_metropolice"),
            ("targetname", name),
            ("origin", x),
            ("squadname", "pair"),
        ])
    };
    let world = World {
        entities: vec![
            cop("a", "0 0 0"),
            cop("b", "0 300 0"),
            entity(&[
                ("classname", "env_global"),
                ("globalstate", "gordon_precriminal"),
                ("initialstate", "1"),
                ("spawnflags", "1"),
            ]),
        ],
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
    run(&mut r, 1, player_at(-5000.));
    let world = r.world.clone();
    // A spoken question makes the asker wait and his squadmate answer it.
    r.ai.idle_lines.push(IdleLine {
        id: 0,
        group: "METROPOLICE_IDLE_QUEST",
        then: IdleThen::CopAsked(1),
    });
    r.ai.speak_idle_lines(&world, &mut r.scene);
    assert_eq!(r.ai.actors[&0].idle_chatter, COP_CHATTER_WAIT_FOR_RESPONSE);
    assert_eq!(r.ai.actors[&1].idle_chatter, COP_CHATTER_RESPONSE + 1);
    // The answer waits for the squad's sound gate, then comes on the next thinks.
    r.scene.sounds.clear();
    run(&mut r, 400, player_at(-5000.));
    assert!(r
        .scene
        .sounds
        .iter()
        .any(|s| s.name == "#METROPOLICE_IDLE_ANSWER"));
    assert_eq!(r.ai.actors[&0].idle_chatter, COP_CHATTER_ASK_QUESTION);
    assert_eq!(r.ai.actors[&1].idle_chatter, COP_CHATTER_ASK_QUESTION);
    // Harassment is remembered by the whole squad.
    r.ai.idle_lines.push(IdleLine {
        id: 1,
        group: "METROPOLICE_IDLE_HARASS_PLAYER",
        then: IdleThen::CopHarassed,
    });
    r.ai.squads.get_mut("pair").expect("squad").sound_wait = 0.;
    r.ai.sound_wait.clear();
    r.ai.speak_idle_lines(&world, &mut r.scene);
    assert!(r.ai.actors[&0].harassed && r.ai.actors[&1].harassed);
}
#[test]
fn an_npc_spawned_after_the_first_think_is_seen() {
    // A friend cop thinks alone (the sight candidate list is built), then a foe cop
    // is created at runtime in front of him (DESIGN 14r part A).
    let world = World {
        entities: vec![entity(&[
            ("classname", "npc_metropolice"),
            ("origin", "0 0 0"),
            ("angles", "0 0 0"),
            ("additionalequipment", "weapon_pistol"),
        ])],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.enabled = true;
    r.ai.set_player_disposition(0, Some(Disposition::LI));
    run(&mut r, 10, player_at(-3000.));
    assert_eq!(r.ai.actors[&0].npc.enemy, None);
    let foe = entity(&[
        ("classname", "npc_metropolice"),
        ("origin", "300 0 0"),
        ("angles", "0 180 0"),
        ("additionalequipment", "weapon_pistol"),
    ]);
    let id = r.scene.spawn_entity(&mut r.world, foe.clone());
    assert!(r.ai.add_actor(id, &foe));
    r.ai.set_player_disposition(id, Some(Disposition::HT));
    run(&mut r, 20, player_at(-3000.));
    assert_eq!(r.ai.actors[&0].npc.enemy, Some(id));
    assert_eq!(r.ai.actors[&id].npc.enemy, Some(0));
}
#[test]
fn stunstick_swings_strike_only_hated_npcs_in_the_swept_box() {
    let cop = |name: &str, origin: &str, angles: &str| {
        entity(&[
            ("classname", "npc_metropolice"),
            ("targetname", name),
            ("origin", origin),
            ("angles", angles),
            ("additionalequipment", "weapon_stunstick"),
        ])
    };
    let world = World {
        entities: vec![
            cop("friend", "0 0 0", "0 0 0"),
            cop("foe", "40 0 0", "0 180 0"),
            cop("ally", "0 40 0", "0 0 0"),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.set_player_disposition(0, Some(Disposition::LI));
    r.ai.set_player_disposition(1, Some(Disposition::HT));
    r.ai.set_player_disposition(2, Some(Disposition::LI));
    let swing = |end: Vec3| CopRequest::Swing {
        start: Vec3::new(0., 0., 60.),
        end,
        mins: Vec3::new(-16., -16., -40.),
        maxs: Vec3::splat(16.),
        damage: 40.,
    };
    let player = player_at(-3000.);
    // Toward the hated foe 40 units ahead: a hit with a combat sound.
    r.ai.actors
        .get_mut(&0)
        .unwrap()
        .class
        .requests_mut()
        .push(swing(Vec3::new(32., 0., 60.)));
    r.ai.apply_requests(0, &r.world, &mut r.scene, &r.physics, player);
    assert_eq!(r.ai.melee_hits.len(), 1);
    assert_eq!(r.ai.melee_hits[0].victim, 1);
    assert_eq!(r.ai.melee_hits[0].damage, 40.);
    // Toward the liked ally: CTraceFilterMelee passes it (no damage).
    r.ai.melee_hits.clear();
    r.ai.actors
        .get_mut(&0)
        .unwrap()
        .class
        .requests_mut()
        .push(swing(Vec3::new(0., 32., 60.)));
    r.ai.apply_requests(0, &r.world, &mut r.scene, &r.physics, player);
    assert!(r.ai.melee_hits.is_empty());
}
#[test]
fn combine_kick_strikes_the_player_enemy_or_a_hated_npc() {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_combine_s"),
                ("origin", "0 0 0"),
                ("angles", "0 0 0"),
                ("additionalequipment", "weapon_smg1"),
            ]),
            entity(&[
                ("classname", "npc_citizen"),
                ("origin", "50 0 0"),
                ("angles", "0 180 0"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let mut ai = AiRuntime::new(&world, None);
    ai.combine_kick_damage = 10.;
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    let kick = CopRequest::Kick {
        start: Vec3::new(0., 0., 36.),
        forward: Vec3::X,
    };
    // The player as the enemy 40 units ahead: punch (-12, -7, 0), 100 forward + 50 up.
    r.ai.actors.get_mut(&0).unwrap().npc.enemy = Some(PLAYER);
    r.ai.actors
        .get_mut(&0)
        .unwrap()
        .class
        .requests_mut()
        .push(kick.clone());
    r.ai.apply_requests(0, &r.world, &mut r.scene, &r.physics, player_at(40.));
    assert_eq!(r.ai.player_hits.len(), 1);
    assert_eq!(r.ai.player_hits[0].damage, 10.);
    assert_eq!(r.ai.player_hits[0].punch, Vec3::new(-12., -7., 0.));
    assert_eq!(r.ai.player_hits[0].impulse, Vec3::new(100., 0., 50.));
    // A hated rebel in reach takes the kick through the melee hit path.
    r.ai.actors.get_mut(&0).unwrap().npc.enemy = Some(1);
    r.ai.set_player_disposition(0, Some(Disposition::HT));
    r.ai.set_player_disposition(1, Some(Disposition::LI));
    r.ai.actors
        .get_mut(&0)
        .unwrap()
        .class
        .requests_mut()
        .push(kick);
    r.ai.apply_requests(0, &r.world, &mut r.scene, &r.physics, player_at(-3000.));
    assert_eq!(r.ai.melee_hits.len(), 1);
    assert_eq!(
        (r.ai.melee_hits[0].victim, r.ai.melee_hits[0].damage),
        (1, 10.)
    );
}
#[test]
fn player_hits_give_damage_conditions_and_make_the_player_the_enemy() {
    let world = World {
        entities: vec![entity(&[
            ("classname", "npc_combine_s"),
            ("origin", "0 0 0"),
            ("angles", "0 0 0"),
            ("additionalequipment", "weapon_smg1"),
        ])],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.enabled = true;
    // The player stands behind the soldier (outside his view cone).
    let behind = player_at(-300.);
    run(&mut r, 10, behind);
    assert_eq!(r.ai.actors[&0].npc.enemy, None);
    // A 357 round (more than 20): light and heavy damage, the player remembered.
    r.scene
        .npc_damage
        .push(crate::entities::NpcDamage::new(0, true, 40., Vec3::ZERO, 0));
    run(&mut r, 1, behind);
    for _ in 0..10 {
        if r.ai.actors[&0].npc.enemy.is_some() {
            break;
        }
        run(&mut r, 1, behind);
    }
    assert_eq!(r.ai.actors[&0].npc.enemy, Some(PLAYER));
    assert!(r.scene.npc_damage.is_empty());
}
#[test]
fn grenade_throw_and_toss_velocities_land_on_the_target() {
    let world = World::default();
    let physics = Physics::new(&world);
    let start = Vec3::new(0., 0., 64.);
    let target = Vec3::new(400., 100., 0.);
    let land = |v: Vec3| {
        // Time to reach the target's horizontal distance, then the height there.
        let t = (target - start).truncate().length() / v.truncate().length();
        start + v * t - Vec3::Z * 0.5 * GRAVITY * t * t
    };
    let throw = vec_check_throw(&physics, 0, start, target, 650.).expect("throw");
    assert!((land(throw) - target).length() < 0.5);
    // Unjittered high toss (draws 0.5 = no offset): apex 300 above the midpoint.
    let toss = vec_check_toss(&physics, 0, start, target, Vec3::X, [0.5; 4]).expect("toss");
    assert!((land(toss) - target).length() < 0.5);
    assert!((toss.z - GRAVITY * ((300. - 32.) / (0.5 * GRAVITY)).sqrt()).abs() < 0.5);
    // Targets 500 units above the thrower are refused.
    assert!(vec_check_toss(
        &physics,
        0,
        start,
        target + Vec3::Z * 600.,
        Vec3::X,
        [0.5; 4]
    )
    .is_none());
}
#[test]
fn a_soldier_flushes_an_enemy_that_just_dropped_out_of_sight() {
    let world = World {
        entities: vec![entity(&[
            ("classname", "npc_combine_s"),
            ("origin", "0 0 0"),
            ("angles", "0 0 0"),
            ("additionalequipment", "weapon_smg1"),
            ("NumGrenades", "5"),
        ])],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.enabled = true;
    assert!(matches!(&r.ai.actors[&0].class, AiClass::Humanoid(h) if h.grenades == 5));
    // The player was seen 1 s ago at (-300, 0) and now stands behind the soldier,
    // 100 units from there: out of sight, so the soldier tosses at the last seen spot.
    let behind = player_at(-400.);
    r.scene.time = 2.;
    {
        let actor = r.ai.actors.get_mut(&0).unwrap();
        actor.npc.state = NpcState::Combat;
        actor.npc.ideal_state = NpcState::Combat;
        actor.npc.enemy = Some(PLAYER);
        actor
            .npc
            .enemies
            .update(Some(PLAYER), Vec3::new(-300., 0., 0.), 0., true, 1.);
    }
    let mut schedules = Vec::new();
    for _ in 0..20 {
        run(&mut r, 1, behind);
        schedules.push(r.ai.actors[&0].npc.schedule.clone().unwrap_or_default());
    }
    assert!(
        schedules.iter().any(|s| s == "SCHED_COMBINE_RANGE_ATTACK2"),
        "{schedules:?}"
    );
    // COMBINE_AE_GREN_TOSS: a frag with the toss velocity, one grenade fewer.
    r.ai.actors
        .get_mut(&0)
        .unwrap()
        .class
        .requests_mut()
        .push(CopRequest::GrenadeToss);
    r.ai.apply_requests(0, &r.world, &mut r.scene, &r.physics, behind);
    assert_eq!(r.ai.grenade_tosses.len(), 1);
    assert!(r.ai.grenade_tosses[0].2.x < 0.);
    assert!(matches!(&r.ai.actors[&0].class, AiClass::Humanoid(h) if h.grenades == 4));
}
#[test]
fn set_police_goal_enables_policing_warnings_and_goal_outputs() {
    let mut r = rig();
    // logic_auto-style input before the AI is switched on still enables the goal.
    r.scene
        .ai_inputs
        .push((0, "setpolicegoal".into(), "post".into(), usize::MAX));
    run(&mut r, 1, player_at(500.));
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    assert!(cop.policing.is_some());
    r.ai.enabled = true;
    // Inside 2 x PoliceRadius (200) but outside the radius and the shove range.
    run(&mut r, 40, player_at(150.));
    let cop = r.ai.actors[&0].class.cop().expect("cop");
    let policing = cop.policing.as_ref().unwrap();
    assert!(policing.warnings >= 1, "{:?}", r.ai.actors[&0].npc.schedule);
    assert!(r
        .scene
        .sounds
        .iter()
        .any(|s| s.name == "#METROPOLICE_MOVE_ALONG_A"));
    // An unknown goal name is counted, not panicking.
    r.scene
        .ai_inputs
        .push((0, "setpolicegoal".into(), "nowhere".into(), usize::MAX));
    run(&mut r, 1, player_at(150.));
    assert_eq!(r.ai.diagnostics.unknown_goals["nowhere"], 1);
}
#[test]
fn soldier_and_rebel_spawns_fight_each_other_with_their_class_schedules() {
    // Synthetic open ground: an F4-style foe soldier at the origin facing +X and a
    // friendly armed citizen 300 units ahead facing it (owner report: only cops
    // fought; the other classes stood idle with their weapons).
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_combine_s"),
                ("origin", "0 0 0"),
                ("angles", "0 0 0"),
                ("additionalequipment", "weapon_smg1"),
            ]),
            entity(&[
                ("classname", "npc_citizen"),
                ("origin", "300 0 0"),
                ("angles", "0 180 0"),
                ("additionalequipment", "weapon_smg1"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    assert!(r.ai.actors[&0].class.humanoid().is_some());
    assert!(r.ai.actors[&1].class.humanoid().is_some());
    r.ai.set_player_disposition(0, Some(Disposition::HT));
    r.ai.set_player_disposition(1, Some(Disposition::LI));
    r.ai.enabled = true;
    run(&mut r, 30, player_at(-3000.));
    assert_eq!(r.ai.actors[&0].npc.enemy, Some(1));
    assert_eq!(r.ai.actors[&1].npc.enemy, Some(0));
    assert_eq!(r.ai.actors[&0].npc.state, NpcState::Combat);
    let soldier = r.ai.actors[&0].npc.schedule.clone().unwrap_or_default();
    let rebel = r.ai.actors[&1].npc.schedule.clone().unwrap_or_default();
    assert!(soldier.starts_with("SCHED_COMBINE_"), "{soldier}");
    assert!(
        matches!(
            rebel.as_str(),
            "SCHED_RANGE_ATTACK1" | "SCHED_COMBAT_FACE" | "SCHED_WAKE_ANGRY"
        ),
        "{rebel}"
    );
    // Their ammo checks and the weapon's attack conditions run for every class.
    assert!(r.ai.actors[&1]
        .npc
        .unsupported_tasks
        .keys()
        .all(|k| !k.starts_with("schedule ")));
}
#[test]
fn start_active_actbusy_goals_enable_their_actors_at_spawn() {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_metropolice"),
                ("targetname", "plaza_cop"),
                ("origin", "0 0 0"),
            ]),
            entity(&[
                ("classname", "npc_metropolice"),
                ("targetname", "other_cop"),
                ("origin", "300 0 0"),
            ]),
            entity(&[
                ("classname", "ai_goal_actbusy"),
                ("actor", "plaza_cop"),
                ("StartActive", "1"),
                ("busysearchrange", "9999"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.enabled = true;
    run(&mut r, 1, player_at(-3000.));
    let busy = |id: usize| &r.ai.actors[&id].class.cop().unwrap().actbusy;
    assert!(busy(0).enabled);
    assert_eq!((busy(0).goal, busy(0).search_range), (Some(2), 9999.));
    assert!(!busy(1).enabled);
}
#[test]
fn relationships_naming_the_player_class_reach_the_player() {
    let relationship = |subject: &'static str, target: &'static str| {
        entity(&[
            ("classname", "ai_relationship"),
            ("subject", subject),
            ("target", target),
            ("disposition", "4"),
            ("StartActive", "1"),
        ])
    };
    let world = World {
        entities: vec![
            entity(&[("classname", "npc_metropolice"), ("origin", "0 0 0")]),
            entity(&[("classname", "npc_zombie"), ("origin", "300 0 0")]),
            relationship("npc_metropolice", "player"),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.enabled = true;
    run(&mut r, 1, player_at(-3000.));
    assert_eq!(
        r.ai.relationship_overrides.get(&(0, PLAYER)),
        Some(&Disposition::NU)
    );
    assert_eq!(r.ai.relationship_overrides.get(&(1, PLAYER)), None);
}
#[test]
fn a_citizen_forced_to_leave_by_a_spawn_output_walks_off_and_is_removed() {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_citizen"),
                ("targetname", "passerby"),
                ("origin", "0 0 0"),
            ]),
            entity(&[
                ("classname", "ai_goal_actbusy"),
                ("targetname", "leave_goal"),
                ("busysearchrange", "9999"),
            ]),
            entity(&[
                ("classname", "info_node_hint"),
                ("hinttype", "903"),
                ("origin", "30 0 0"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.enabled = true;
    // The output's value is the spawned child, also its activator; no parameter.
    r.scene
        .ai_inputs
        .push((1, "forcethisnpctoleave".into(), String::new(), 0));
    run(&mut r, 1, player_at(-3000.));
    assert!(r.ai.actors[&0].class.humanoid().unwrap().actbusy.leaving);
    // It starts for the exit point (without an animation set the walk fails); the next
    // selection finds it within 64 units: done, with no hint locked.
    run(&mut r, 1, player_at(-3000.));
    r.scene.tick(&r.world, Vec3::splat(9999.), 0.015);
    assert!(!r.scene.states[0].killed);
    run(&mut r, 200, player_at(-3000.));
    r.scene.tick(&r.world, Vec3::splat(9999.), 0.015);
    assert!(r.scene.states[0].killed);
    assert!(r.ai.hint_locks.is_empty());
}
#[test]
fn active_relationships_cover_npcs_spawned_later() {
    let world = World {
        entities: vec![
            entity(&[("classname", "npc_metropolice"), ("origin", "0 0 0")]),
            entity(&[
                ("classname", "ai_relationship"),
                ("subject", "npc_metropolice"),
                ("target", "npc_citizen"),
                ("disposition", "4"),
                ("StartActive", "1"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    let mut r = Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    };
    r.ai.enabled = true;
    run(&mut r, 1, player_at(-3000.));
    let citizen = entity(&[("classname", "npc_citizen"), ("origin", "300 0 0")]);
    let id = r.scene.spawn_entity(&mut r.world, citizen.clone());
    r.ai.add_actor(id, &citizen);
    run(&mut r, 1, player_at(-3000.));
    assert_eq!(
        r.ai.relationship_overrides.get(&(0, id)),
        Some(&Disposition::NU)
    );
}

#[test]
fn a_sequence_started_after_the_last_gather_fires_its_cycle_zero_events() {
    let attack = ("attack".to_owned(), 2.0);
    // The AI started it at 2.0, right after the gather at 2.0: the window opens at the start.
    let seen = ("run1".to_owned(), 1.0);
    assert!(event_window_start(2.0, Some(&seen), &attack) < 2.0);
    // The next gather saw it already: no replay.
    assert_eq!(event_window_start(2.1, Some(&attack), &attack), 2.1);
    // A script started it before the gather that saw it: open window as before.
    assert_eq!(event_window_start(2.0, Some(&attack), &attack), 2.0);
    // Older sequences never reopen.
    let old = ("idle01".to_owned(), 1.5);
    assert_eq!(event_window_start(2.0, None, &old), 2.0);
}

#[test]
fn leaping_headcrabs_bite_hated_npcs_they_touch() {
    let world = World {
        entities: vec![
            entity(&[("classname", "npc_headcrab"), ("origin", "0 0 0")]),
            entity(&[("classname", "npc_metropolice"), ("origin", "60 0 0")]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let mut ai = AiRuntime::new(&world, None);
    scene.time = 1.;
    let leap = |ai: &mut AiRuntime| {
        let actor = ai.actors.get_mut(&0).unwrap();
        actor.fall = Some((Vec3::new(400., 0., 100.), 0.9));
        let AiClass::Headcrab(crab) = &mut actor.class else {
            panic!("not a crab");
        };
        crab.leap_touch = true;
    };
    let bites = |ai: &AiRuntime| match &ai.actors[&0].class {
        AiClass::Headcrab(crab) => (crab.bites, crab.leap_touch),
        _ => unreachable!(),
    };
    // A 40-unit step toward the cop 60 ahead: its box is touched, one bite.
    leap(&mut ai);
    ai.step_falls(&world, &mut scene, &physics, player_at(-3000.));
    assert_eq!(ai.melee_hits.len(), 1);
    assert_eq!(ai.melee_hits[0].victim, 1);
    assert_eq!(bites(&ai), (1, false));
    let fall = ai.actors[&0].fall.unwrap().0;
    assert_eq!((fall.x, fall.y), (0., 0.));
    // Out of reach: no bite, the touch stays armed.
    ai.melee_hits.clear();
    scene.states[1].origin = Vec3::new(300., 0., 0.);
    scene.states[0].origin = Vec3::ZERO;
    leap(&mut ai);
    ai.step_falls(&world, &mut scene, &physics, player_at(-3000.));
    assert!(ai.melee_hits.is_empty());
    assert_eq!(bites(&ai), (1, true));
}

#[test]
fn leaping_headcrabs_stop_at_the_player_box_instead_of_entering_it() {
    // Owner playtest (session 38): a crab that reached the player landed inside his
    // box and he could not move. PhysicsTryMove's trace stops it at his box.
    let world = World {
        entities: vec![entity(&[
            ("classname", "npc_headcrab"),
            ("origin", "0 0 0"),
        ])],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let mut ai = AiRuntime::new(&world, None);
    scene.time = 1.;
    {
        let actor = ai.actors.get_mut(&0).unwrap();
        actor.npc.enemy = Some(PLAYER);
        actor.fall = Some((Vec3::new(400., 0., 100.), 0.9));
        let AiClass::Headcrab(crab) = &mut actor.class else {
            panic!("not a crab");
        };
        crab.leap_touch = true;
    }
    // The player's box spans x 34..66: the 40-unit step stops at x 22 and bites once.
    ai.step_falls(&world, &mut scene, &physics, player_at(50.));
    let crab = scene.states[0].origin;
    assert!(crab.x > 21.9 && crab.x + 12. <= 34., "{crab}");
    assert_eq!(ai.player_hits.len(), 1);
    // ClipVelocity: no motion into the box remains; it slides down beside him.
    assert_eq!(ai.actors[&0].fall.unwrap().0.x, 0.);
    for _ in 0..30 {
        scene.time += 0.015;
        ai.step_falls(&world, &mut scene, &physics, player_at(50.));
        assert!(scene.states[0].origin.x + 12. <= 34.);
    }
    assert_eq!(ai.player_hits.len(), 1);
    // A crab a tick-order overlap left 3 units inside the box is pushed out sideways.
    scene.states[0].origin = Vec3::new(25., 0., 10.);
    ai.actors.get_mut(&0).unwrap().fall = Some((Vec3::ZERO, scene.time));
    scene.time += 0.015;
    ai.step_falls(&world, &mut scene, &physics, player_at(50.));
    assert!(
        scene.states[0].origin.x + 12. < 34.,
        "{}",
        scene.states[0].origin
    );
    assert_eq!(ai.diagnostics.player_box_pushouts, 1);
    // Dropped onto his head it is moved off his nearest side and keeps falling.
    scene.states[0].origin = Vec3::new(40., 0., 80.);
    ai.actors.get_mut(&0).unwrap().fall = Some((Vec3::new(0., 0., -200.), scene.time));
    scene.time += 0.05;
    ai.step_falls(&world, &mut scene, &physics, player_at(50.));
    let off = scene.states[0].origin;
    assert!((off.z - 72.).abs() < 0.1 && off.x + 12. < 34., "{off}");
    assert!(ai.actors[&0].fall.is_some());
    assert_eq!(ai.diagnostics.player_box_pushouts, 2);
    scene.time += 0.05;
    ai.step_falls(&world, &mut scene, &physics, player_at(50.));
    assert!(scene.states[0].origin.z < 71.9);
}

#[test]
fn citizen_autosquads_to_a_close_player_and_gains_follow_state() {
    let mut r = npc_rig("npc_citizen", &[]);
    run(&mut r, 10, player_at(50.));
    assert_eq!(r.ai.actors[&0].squad.as_deref(), Some("player_squad"));
    assert!(r.ai.squads["player_squad"].members.contains(&0));
    let AiClass::Humanoid(h) = &r.ai.actors[&0].class else {
        panic!("humanoid");
    };
    let follow = h.follow.as_ref().expect("follow state");
    assert!(follow.joined_at > 0. && follow.was_in_squad);
    // The follow point is supplied as the think's target.
    let ctx =
        r.ai.context(0, &r.world, &r.scene, player_at(50.), r.scene.time, 0.);
    assert_eq!(ctx.target, Some(Vec3::new(50., 0., 0.)));
}

#[test]
fn citizen_beyond_join_range_never_joins() {
    let mut world = World {
        entities: vec![entity(&[
            ("classname", "npc_citizen"),
            ("origin", "2000 0 0"),
        ])],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    ai.enabled = true;
    let mut r = Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        controller: Controller::new(None, Default::default()),
        world: std::mem::take(&mut world),
        ai,
    };
    run(&mut r, 200, player_at(0.));
    assert_eq!(r.ai.actors[&0].squad, None);
}

#[test]
fn sf_citizen_follow_follows_without_membership() {
    let mut world = World {
        entities: vec![entity(&[
            ("classname", "npc_citizen"),
            ("origin", "500 0 0"),
            ("spawnflags", "65536"),
        ])],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    ai.enabled = true;
    let mut r = Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        controller: Controller::new(None, Default::default()),
        world: std::mem::take(&mut world),
        ai,
    };
    run(&mut r, 200, player_at(0.));
    assert_eq!(
        r.ai.actors[&0].squad, None,
        "follow-only: no membership at 500 units"
    );
    let AiClass::Humanoid(h) = &r.ai.actors[&0].class else {
        panic!("humanoid");
    };
    assert!(h.follow.as_ref().is_some_and(|f| f.sf_follow));
    let ctx =
        r.ai.context(0, &r.world, &r.scene, player_at(0.), r.scene.time, 0.);
    assert_eq!(ctx.target, Some(Vec3::ZERO));
}

fn squad_rig() -> Rig {
    let ground = modkit_core::Brush {
        contents: 1,
        planes: [
            (Vec3::X, 10000.),
            (-Vec3::X, 10000.),
            (Vec3::Y, 10000.),
            (-Vec3::Y, 10000.),
            (Vec3::Z, 0.),
            (-Vec3::Z, 10000.),
        ]
        .into_iter()
        .map(|(normal, distance)| modkit_core::Plane { normal, distance })
        .collect(),
    };
    let world = World {
        entities: vec![
            entity(&[("classname", "worldspawn"), ("origin", "0 0 0")]),
            entity(&[("classname", "npc_citizen"), ("origin", "0 0 0")]),
        ],
        brushes: vec![ground],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    ai.enabled = true;
    // SEND now interrupts the standing schedule and actually requests a path.
    let mut controller = Controller::new(None, Default::default());
    let ground = crate::npc::ground_for_hull(crate::ai_hull::HullType::Human, 1., 18., 1.).unwrap();
    controller
        .register_ai_actor(
            1,
            1.,
            ground,
            crate::npc::tests::named_locomotion("walk_all"),
        )
        .unwrap();
    Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        controller,
        world,
        ai,
    }
}

fn player_aiming_down() -> PlayerState {
    PlayerState {
        feet: Vec3::new(50., 0., 0.),
        facing: Vec3::new(0.7, 0., -0.7).normalize(),
        on_ground: true,
        ..Default::default()
    }
}

fn command_goal_of(r: &Rig, id: usize) -> Option<Vec3> {
    let AiClass::Humanoid(h) = &r.ai.actors[&id].class else {
        panic!("humanoid");
    };
    h.follow.as_ref().and_then(|f| f.command_goal)
}

#[test]
fn player_squad_rejects_hidden_hostile_and_obstructed_citizens() {
    let mut hidden = npc_rig("npc_citizen", &[]);
    hidden.scene.states[0].visible = false;
    run(&mut hidden, 1, player_at(50.));
    assert_eq!(hidden.ai.actors[&0].squad, None);

    let mut hostile = npc_rig("npc_citizen", &[]);
    hostile.ai.set_player_disposition(0, Some(Disposition::HT));
    run(&mut hostile, 1, player_at(50.));
    assert_eq!(hostile.ai.actors[&0].squad, None);

    let mut wall = squad_rig();
    let planes = &mut wall.world.brushes[0].planes;
    planes[0].distance = 30.;
    planes[1].distance = -20.;
    planes[4].distance = 128.;
    wall.physics = Physics::new(&wall.world);
    run(&mut wall, 1, player_at(50.));
    assert_eq!(wall.ai.actors[&1].squad, None);
}

#[test]
fn autosquad_transfers_a_citizen_out_of_the_original_group() {
    let mut r = npc_rig("npc_citizen", &[("squadname", "old")]);
    run(&mut r, 1, player_at(50.));
    assert!(r.ai.squads["old"].members.is_empty());
    assert_eq!(r.ai.squads["player_squad"].members, [0]);
}

#[test]
fn uncommandable_authored_member_is_absent_from_hud_and_orders() {
    let mut r = npc_rig(
        "npc_citizen",
        &[("squadname", "player_squad"), ("spawnflags", "1048576")],
    );
    r.ai.queue_commander_press(0.);
    run(&mut r, 30, player_aiming_down());
    assert_eq!(r.ai.player_squad_status(&r.scene), (0, 0, true));
    assert!(r.scene.sounds.iter().any(|s| s.name == "HL2Player.UseDeny"));
}

#[test]
fn first_squad_press_at_map_start_is_a_send() {
    let mut r = squad_rig();
    r.ai.queue_commander_press(0.);
    run(&mut r, 10, player_aiming_down());
    assert_eq!(command_goal_of(&r, 1), None);
    run(&mut r, 8, player_aiming_down());
    assert!(command_goal_of(&r, 1).is_some());
}

#[test]
fn impulse50_sends_the_squad_to_the_aimed_ground() {
    let mut r = squad_rig();
    run(&mut r, 70, player_aiming_down());
    assert_eq!(r.ai.actors[&1].squad.as_deref(), Some("player_squad"));
    r.ai.queue_commander_press(r.scene.time);
    run(&mut r, 30, player_aiming_down());
    assert!(
        r.ai.diagnostics.blocked_moves.is_empty(),
        "{:?}",
        r.ai.diagnostics.blocked_moves
    );
    assert!(r.ai.actors[&1].goal.is_some(), "the squad started moving");
    let goal = command_goal_of(&r, 1).expect("squad sent to the aimed ground");
    assert!(goal.x > 90. && goal.x < 150. && goal.z.abs() < 1., "{goal}");
}

#[test]
fn impulse50_double_press_recalls_the_squad() {
    let mut r = squad_rig();
    run(&mut r, 70, player_aiming_down());
    r.ai.queue_commander_press(r.scene.time);
    run(&mut r, 30, player_aiming_down());
    assert!(command_goal_of(&r, 1).is_some());
    r.ai.queue_commander_press(r.scene.time);
    run(&mut r, 2, player_aiming_down());
    r.ai.queue_commander_press(r.scene.time);
    run(&mut r, 5, player_aiming_down());
    assert_eq!(
        command_goal_of(&r, 1),
        None,
        "double press recalls to follow"
    );
}

#[test]
fn a_scripted_path_leads_from_corner_to_corner() {
    let corner = |name: &str, origin: &str, target: &str, on_pass: &str| {
        entity(&[
            ("classname", "path_corner"),
            ("targetname", name),
            ("origin", origin),
            ("target", target),
            ("OnPass", on_pass),
        ])
    };
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_metropolice"),
                ("targetname", "cop1"),
                ("origin", "450 0 0"),
            ]),
            entity(&[
                ("classname", "aiscripted_schedule"),
                ("m_iszEntity", "npc_metropolice"),
                ("m_flRadius", "68"),
                ("origin", "440 0 0"),
                ("goalent", "c1"),
                ("schedule", "4"),
            ]),
            corner("c1", "300 0 0", "c2", ""),
            corner("c2", "300 200 0", "", "!activator,Kill,,0,-1"),
        ],
        ..Default::default()
    };
    let mut r = Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        controller: Controller::new(None, Default::default()),
        ai: AiRuntime::new(&world, None),
        world,
    };
    let far = player_at(-2000.);
    r.scene
        .ai_inputs
        .push((1, "startschedule".into(), String::new(), usize::MAX));
    run(&mut r, 1, far);
    let goal = |r: &Rig| r.ai.actors[&0].npc.script_goal;
    assert_eq!(goal(&r), Some((Vec3::new(300., 0., 0.), false)));
    // Passing the first corner sends it on to the second.
    r.scene.states[0].origin = Vec3::new(305., 0., 0.);
    r.ai.think_path_walks(&r.world, &mut r.scene, &r.controller);
    assert_eq!(goal(&r), Some((Vec3::new(300., 200., 0.), false)));
    assert!(!r.scene.states[0].killed);
    // The last corner's OnPass removes it.
    r.scene.states[0].origin = Vec3::new(300., 195., 0.);
    r.ai.think_path_walks(&r.world, &mut r.scene, &r.controller);
    r.scene.tick(&r.world, Vec3::ZERO, 0.1);
    assert!(r.scene.states[0].killed);
}

#[test]
fn a_script_makes_the_player_an_enemy_and_a_run_that_nothing_interrupts() {
    // d1_canals_01a's sewercop_sched (3, combat) and ss_room3_cop2_hate_player (6, death only).
    let rig = |schedule: &str, more: [(&str, &str); 2]| {
        let script = [
            ("classname", "aiscripted_schedule"),
            ("m_iszEntity", "cop1"),
            ("goalent", "!player"),
            ("schedule", schedule),
        ];
        let script: Vec<_> = script.into_iter().chain(more).collect();
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "npc_metropolice"),
                    ("targetname", "cop1"),
                    ("origin", "450 0 0"),
                ]),
                entity(&script),
            ],
            ..Default::default()
        };
        let mut r = Rig {
            scene: Scene::new(&world),
            physics: Physics::new(&world),
            controller: Controller::new(None, Default::default()),
            ai: AiRuntime::new(&world, None),
            world,
        };
        let start = (1, "startschedule".into(), String::new(), usize::MAX);
        r.scene.ai_inputs.push(start);
        run(&mut r, 1, player_at(-900.));
        r
    };
    let r = rig("3", [("forcestate", "3"), ("interruptability", "0")]);
    let npc = &r.ai.actors[&0].npc;
    assert_eq!((npc.enemy, npc.state), (Some(PLAYER), NpcState::Combat));
    assert!(npc.enemies.known() == [(PLAYER, Vec3::new(-900., 0., 0.))]);
    assert_eq!(npc.schedule, None);
    assert_eq!(r.ai.actors[&0].npc.script_goal, None);

    let mut r = rig("6", [("forcestate", "0"), ("interruptability", "2")]);
    let actor = r.ai.actors.get_mut(&0).unwrap();
    assert_eq!(actor.npc.enemy, Some(PLAYER));
    let goal = Some((Vec3::new(-900., 0., 0.), true));
    assert_eq!(actor.npc.script_goal, goal);
    assert_eq!(
        actor.npc.schedule.as_deref(),
        Some("SCHED_AISCRIPTED_MOVE_TO_GOAL")
    );
}

#[test]
fn impulse50_without_a_squad_is_denied() {
    let mut r = npc_rig("npc_citizen", &[("spawnflags", "1048576")]);
    run(&mut r, 70, player_aiming_down());
    assert_eq!(r.ai.actors[&0].squad, None);
    r.ai.queue_commander_press(r.scene.time);
    run(&mut r, 30, player_aiming_down());
    assert!(
        r.scene.sounds.iter().any(|s| s.name == "HL2Player.UseDeny"),
        "denied without a representative: {:?}",
        r.scene.sounds
    );
    assert_eq!(command_goal_of(&r, 0), None);
}

#[test]
fn squad_status_counts_members_medics_and_follow_mode() {
    let mut r = npc_rig(
        "npc_citizen",
        &[("spawnflags", "131072"), ("squadname", "player_squad")],
    );
    run(&mut r, 5, player_at(2000.));
    assert_eq!(r.ai.player_squad_status(&r.scene), (1, 1, true));
    // A command goal flips the representative out of follow mode.
    if let Some(AiClass::Humanoid(h)) = r.ai.actors.get_mut(&0).map(|a| &mut a.class) {
        h.follow.as_mut().unwrap().command_goal = Some(Vec3::X * 300.);
    }
    assert_eq!(r.ai.player_squad_status(&r.scene), (1, 1, false));
}

#[test]
fn authored_player_squad_member_gains_follow_at_once() {
    let mut r = npc_rig("npc_citizen", &[("squadname", "player_squad")]);
    run(&mut r, 5, player_at(2000.));
    assert_eq!(r.ai.actors[&0].squad.as_deref(), Some("player_squad"));
    let AiClass::Humanoid(h) = &r.ai.actors[&0].class else {
        panic!("humanoid");
    };
    assert!(h.follow.as_ref().is_some_and(|f| f.joined_at > 0.));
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
