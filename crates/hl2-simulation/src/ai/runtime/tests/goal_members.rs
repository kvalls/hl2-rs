//! Whom an active goal takes in, and when (`goal_inputs::members`, SDK 2013 ai_goalentity.cpp).
use super::{entity, player_at, run, Rig};
use crate::ai::actbusy::ActBusy;
use crate::ai::runtime::AiRuntime;
use crate::entities::Scene;
use crate::npc::Controller;
use crate::physics::Physics;
use modkit_core::{Entity, World};

const GOAL: usize = 2;

fn cop(name: &str, y: &str) -> Entity {
    entity(&[
        ("classname", "npc_metropolice"),
        ("targetname", name),
        ("origin", &format!("450 {y} 0")),
        ("additionalequipment", "weapon_pistol"),
    ])
}
/// d1_canals_01a's gallery in small: an assault for the cops that makers will name.
fn gallery() -> Rig {
    let world = World {
        entities: vec![
            cop("gallery_cop", "0"),
            cop("bystander", "200"),
            entity(&[
                ("classname", "ai_goal_assault"),
                ("targetname", "assault"),
                ("actor", "gallery_*"),
                ("rallypoint", "rally"),
                ("AssaultCue", "1"),
                ("StartActive", "1"),
            ]),
            entity(&[
                ("classname", "ai_goal_actbusy"),
                ("targetname", "busy"),
                ("actor", "npc_citizen"),
                ("SearchType", "1"),
                ("StartActive", "1"),
            ]),
            entity(&[
                ("classname", "assault_rallypoint"),
                ("targetname", "rally"),
                ("origin", "632 0 32"),
                ("assaultpoint", "point"),
            ]),
            entity(&[
                ("classname", "assault_rallypoint"),
                ("targetname", "rally"),
                ("origin", "632 200 32"),
                ("assaultpoint", "point"),
            ]),
            entity(&[
                ("classname", "assault_assaultpoint"),
                ("targetname", "point"),
                ("origin", "832 0 8"),
            ]),
        ],
        ..Default::default()
    };
    let mut ai = AiRuntime::new(&world, None);
    ai.enabled = true;
    ai.ignore_player = true;
    Rig {
        scene: Scene::new(&world),
        physics: Physics::new(&world),
        controller: Controller::new(None, Default::default()),
        ai,
        world,
    }
}
fn comes(r: &mut Rig, entity: Entity) -> usize {
    let id = r.scene.spawn_entity(&mut r.world, entity);
    r.ai.add_actor(id, &r.world.entities[id]);
    id
}
fn wait(r: &mut Rig, ticks: usize) {
    run(r, ticks, player_at(-2000.));
}
fn assaults(r: &Rig, id: usize) -> bool {
    let assault = r.ai.actors[&id].class.assault();
    assault.is_some_and(|a| a.goal == GOAL && a.active())
}
fn send(r: &mut Rig, input: &str) {
    let message = (GOAL, input.to_owned(), String::new(), usize::MAX);
    r.scene.ai_inputs.push(message);
    wait(r, 1);
}

#[test]
fn an_active_goal_takes_in_a_cop_a_tenth_of_a_second_after_it_came() {
    let mut r = gallery();
    wait(&mut r, 20);
    assert!(assaults(&r, 0) && !assaults(&r, 1));
    let late = comes(&mut r, cop("gallery_left_cop", "300"));
    let busy = comes(&mut r, entity(&[("classname", "npc_citizen")]));
    wait(&mut r, 6);
    assert!(!assaults(&r, late), "not at once");
    wait(&mut r, 3);
    assert!(assaults(&r, late) && !assaults(&r, 1));
    let citizen = r.ai.actors.get_mut(&busy).unwrap();
    assert!(citizen.class.actbusy_mut().unwrap().enabled);
}

#[test]
fn a_finished_assault_does_not_begin_again_for_a_newcomer_or_an_update() {
    let mut r = gallery();
    wait(&mut r, 20);
    let assault = r.ai.actors.get_mut(&0).unwrap().class.assault_mut();
    assault.as_mut().unwrap().disable();
    comes(&mut r, cop("bystander_2", "300"));
    wait(&mut r, 20);
    assert!(!assaults(&r, 0));
    send(&mut r, "updateactors");
    // The goal is active: Activate asks nothing of it.
    send(&mut r, "activate");
    assert!(!assaults(&r, 0));
    send(&mut r, "deactivate");
    send(&mut r, "updateactors");
    assert!(!assaults(&r, 0), "an inactive goal switches nobody on");
    send(&mut r, "activate");
    assert!(assaults(&r, 0));
}

#[test]
fn a_removed_goal_lets_its_members_go() {
    let mut r = gallery();
    wait(&mut r, 20);
    assert!(assaults(&r, 0));
    r.scene.states[GOAL].killed = true;
    wait(&mut r, 1);
    assert!(!assaults(&r, 0) && r.ai.rally_locks.is_empty());
}

/// Two cops and a busy goal for the first of them.
fn plaza(start_active: &str) -> Rig {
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
                ("StartActive", start_active),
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
    r
}
fn busy(r: &Rig, id: usize) -> &ActBusy {
    &r.ai.actors[&id].class.cop().unwrap().actbusy
}

#[test]
fn start_active_actbusy_goals_enable_their_actors_at_spawn() {
    let r = plaza("1");
    let cop = busy(&r, 0);
    assert!(cop.enabled);
    assert_eq!((cop.goal, cop.search_range), (Some(GOAL), 9999.));
    assert!(!busy(&r, 1).enabled);
}

#[test]
fn a_busy_goal_that_never_was_active_lets_go_whom_it_forced() {
    // d1_trainstation_03: the woman at the kitchen door leaves it as the player comes.
    let mut r = plaza("0");
    assert!(!busy(&r, 0).enabled);
    let order = "forcenpctoactbusy".to_owned();
    (r.scene.ai_inputs).push((GOAL, order, "plaza_cop".into(), usize::MAX));
    wait(&mut r, 1);
    assert!(busy(&r, 0).enabled && !busy(&r, 1).enabled);
    send(&mut r, "deactivate");
    assert!(!busy(&r, 0).enabled);
}
