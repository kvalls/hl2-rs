use super::{entity, npc_rig, player_at, run, Rig};
use crate::ai::humanoid::follow::Directive;
use crate::entities::Scene;
use glam::Vec3;

fn setup(flags: &str) -> Rig {
    let mut r = npc_rig("npc_barney", &[("targetname", "guide")]);
    r.world.entities.extend([
        entity(&[
            ("classname", "ai_goal_follow"),
            ("actor", "gui*"),
            ("StartActive", "1"),
        ]),
        entity(&[
            ("classname", "ai_goal_lead"),
            ("actor", "guide"),
            ("Goal", "finish"),
            ("spawnflags", flags),
            ("LeadDistance", "100"),
            ("Retrieve", "1"),
            ("RetrieveDistance", "50"),
            ("Run", "1"),
            ("OnArrival", "sink,Trigger,,1,-1"),
            ("OnArrivalDone", "sink,Trigger,,1,-1"),
            ("OnSuccess", "sink,Trigger,,1,-1"),
            ("OnDone", "sink,Trigger,,1,-1"),
        ]),
        entity(&[
            ("classname", "info_target"),
            ("targetname", "finish"),
            ("origin", "600 0 0"),
        ]),
    ]);
    r.scene = Scene::new(&r.world);
    r
}

fn input(r: &mut Rig, id: usize, name: &str) {
    r.scene.send(id, name, "");
    r.scene.tick(&r.world, Vec3::ZERO, 0.015);
    assert!(!r
        .scene
        .diagnostics
        .unsupported
        .keys()
        .any(|k| k.starts_with("ai_goal_")));
}

fn step(r: &mut Rig, x: f32) -> Option<Directive> {
    run(r, 1, player_at(x));
    r.ai.actors[&0].class.humanoid()?.follow.as_ref()?.authored
}

/// A goal made on the running map (an extension's swap, `ent_create`) takes hold at once, and
/// lets go when it is taken off.
#[test]
fn a_follow_goal_added_after_the_start_is_followed_until_it_goes() {
    let mut r = npc_rig("npc_barney", &[("targetname", "guide")]);
    assert!(step(&mut r, 260.).is_none());
    let goal = entity(&[
        ("classname", "ai_goal_follow"),
        ("actor", "guide"),
        ("goal", "!player"),
        ("startactive", "1"),
    ]);
    let id = r.scene.spawn_entity(&mut r.world, goal);
    r.scene.follow_map_entities(&r.world, &[], &[id]);
    let route = step(&mut r, 260.).unwrap();
    assert_eq!((route.phase, route.target.x), ("follow", 260.));
    r.scene.remove_now(id);
    assert!(step(&mut r, 260.).is_none());
}

#[test]
fn wildcard_follow_tracks_player_without_joining_squad_and_deactivates() {
    let mut r = setup("0");
    assert_eq!(step(&mut r, 120.).unwrap().phase, "follow");
    assert_eq!(step(&mut r, 260.).unwrap().target.x, 260.);
    assert!(r.ai.actors[&0].squad.is_none());
    input(&mut r, 1, "Deactivate");
    assert!(step(&mut r, 200.).is_none());
    input(&mut r, 1, "UpdateActors");
    assert!(step(&mut r, 200.).is_none());
    input(&mut r, 1, "Activate");
    assert_eq!(step(&mut r, 200.).unwrap().goal, 1);
    r.scene.states[1].killed = true;
    assert!(step(&mut r, 200.).is_none());
}

#[test]
fn named_target_tracks_live_pose_and_class_search_rejects_missing_targets() {
    let mut r = setup("0");
    r.world.entities[1] = entity(&[
        ("classname", "ai_goal_follow"),
        ("actor", "npc_barney"),
        ("SearchType", "1"),
        ("StartActive", "1"),
        ("goal", "finish"),
        ("formation", "4"),
    ]);
    let route = step(&mut r, 0.).unwrap();
    assert_eq!((route.target.x, route.tolerance), (600., 48.));
    r.scene.states[3].origin = Vec3::X * 310.;
    assert_eq!(step(&mut r, 0.).unwrap().target.x, 310.);
    r.scene.states[3].killed = true;
    assert!(step(&mut r, 0.).is_none());
    input(&mut r, 1, "Activate");
    assert!(step(&mut r, 0.).is_none());
}

#[test]
fn lead_retrieves_lagging_player_then_arrives_and_resumes_follow_once() {
    let mut r = setup("0");
    input(&mut r, 2, "Activate");
    assert_eq!(step(&mut r, -200.).unwrap().phase, "collect");
    assert_eq!(step(&mut r, -90.).unwrap().phase, "lead");
    let retrieve = step(&mut r, -440.).unwrap();
    assert_eq!((retrieve.phase, retrieve.tolerance), ("retrieve", 124.));
    assert_eq!(step(&mut r, -175.).unwrap().phase, "retrieve");
    assert_eq!(step(&mut r, -120.).unwrap().phase, "lead");
    r.scene.states[0].origin = Vec3::X * 580.;
    assert_eq!(step(&mut r, 390.).unwrap().phase, "arrived");
    assert_eq!(r.scene.diagnostics.outputs_fired, 2);
    assert_eq!(step(&mut r, 555.).unwrap().phase, "follow");
    step(&mut r, 555.);
    assert_eq!(r.scene.diagnostics.outputs_fired, 4);
}

#[test]
fn manual_success_and_cancellation_do_not_complete_each_other() {
    let mut r = setup("1");
    input(&mut r, 2, "Activate");
    assert_eq!(step(&mut r, 20.).unwrap().phase, "lead");
    input(&mut r, 2, "Deactivate");
    assert_eq!(step(&mut r, 20.).unwrap().phase, "follow");
    assert_eq!(r.scene.diagnostics.outputs_fired, 0);
    input(&mut r, 2, "Activate");
    r.scene.states[0].origin = Vec3::X * 600.;
    assert_eq!(step(&mut r, 575.).unwrap().phase, "arrived");
    input(&mut r, 2, "SetFailure");
    assert_eq!(step(&mut r, 575.).unwrap().phase, "arrived");
    input(&mut r, 2, "SetSuccess");
    assert_eq!(step(&mut r, 575.).unwrap().phase, "follow");
    assert_eq!(r.scene.diagnostics.outputs_fired, 4);
}

#[test]
#[ignore = "requires an owned HL2 installation"]
fn owned_city_escort_route() {
    use crate::npc_probe::{ground_move, Query};
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join("hl2/maps/d3_c17_10b.bsp")).unwrap();
    let world = source_assets::bsp::Bsp::parse(&data)
        .unwrap()
        .world("d3_c17_10b")
        .unwrap();
    let physics = crate::physics::Physics::new(&world);
    let ground = crate::npc::normal_human(1., 18., 1.).unwrap();
    let find = |name: &str| {
        world
            .entities
            .iter()
            .position(|e| e.get("targetname") == Some(name))
            .unwrap()
    };
    let goal = find("barney_lead_exit");
    let actor = find("barney");
    let end = world.entities[goal].origin();
    let start = Vec3::new(2378., 1072., 257.);
    let route = ground_move(&physics, start, end, ground, Query::default());
    assert!(route.completed);
    // Exercise the installed goal -> relay -> Deactivate chain, isolated from the
    // rest of the level. The goal is itself the named destination.
    let mut r = npc_rig("npc_barney", &[("targetname", "barney")]);
    let relay = find("barney_lead_exit_relay");
    r.world
        .entities
        .extend([world.entities[goal].clone(), world.entities[relay].clone()]);
    assert_eq!(world.entities[actor].class(), r.world.entities[0].class());
    r.scene = Scene::new(&r.world);
    r.scene.states[0].origin = start;
    input(&mut r, 1, "Activate");
    let mut player = player_at(start.x);
    player.feet = start;
    run(&mut r, 1, player);
    assert_eq!(r.ai.actors[&0].movement_target(&r.scene, player), Some(end));
    r.scene.states[0].origin = route.end;
    run(&mut r, 1, player);
    assert_eq!(r.scene.diagnostics.outputs_fired, 1);
    r.scene.tick(&r.world, start, 0.015);
    run(&mut r, 1, player);
    // One arrival plus all four OnTrigger connections, including Deactivate.
    assert_eq!(r.scene.diagnostics.outputs_fired, 5);
    assert!(r.ai.actors[&0].movement_target(&r.scene, player).is_none());
}

#[test]
fn waits_at_named_point_then_pauses_when_retrieval_is_off() {
    let mut r = setup("0");
    r.world.entities.push(entity(&[
        ("classname", "info_target"),
        ("targetname", "wait"),
        ("origin", "50 0 0"),
    ]));
    let goal = &mut r.world.entities[2];
    goal.properties.retain(|(k, _)| k != "Retrieve");
    goal.properties.extend([
        ("WaitPointName".into(), "wait".into()),
        ("WaitDistance".into(), "120".into()),
    ]);
    r.scene = Scene::new(&r.world);
    input(&mut r, 2, "Activate");
    assert_eq!(step(&mut r, 300.).unwrap().target.x, 50.);
    assert_eq!(step(&mut r, 110.).unwrap().phase, "lead");
    assert_eq!(step(&mut r, -500.).unwrap().phase, "wait");
    assert_eq!(step(&mut r, 50.).unwrap().phase, "lead");
}

#[test]
fn first_tick_deactivation_overrides_spawn_activation() {
    let mut r = setup("0");
    input(&mut r, 1, "Deactivate");
    assert!(step(&mut r, 300.).is_none());
}

/// Hints and actbusy goals made on the running map are there for the search.
#[test]
fn hints_and_actbusy_goals_added_after_the_start_are_known() {
    let mut r = npc_rig("npc_citizen", &[]);
    let hint = entity(&[("classname", "info_node_hint"), ("Group", "seats")]);
    r.ai.add_actor(7, &hint);
    let goal = entity(&[("classname", "ai_goal_actbusy"), ("busysearchrange", "96")]);
    r.ai.add_actor(8, &goal);
    assert_eq!(r.ai.busy_hints.last().map(|h| h.entity), Some(7));
    assert_eq!(r.ai.actbusy_ranges.get(&8), Some(&96.));
}
