use super::{command_goal_of, entity, player_aiming_down, player_at, run, squad_rig, Rig};
use crate::ai::runtime::{AiRuntime, PLAYER};
use crate::entities::Scene;
use crate::physics::Physics;
use glam::Vec3;

fn send(r: &mut Rig) {
    r.ai.queue_commander_press(r.scene.time);
    run(r, 30, player_aiming_down());
    assert!(command_goal_of(r, 1).is_some());
}

fn check(r: &mut Rig, time: f64, x: f32, following: bool) {
    r.scene.time = time;
    run(r, 1, player_at(x));
    assert_eq!(r.ai.player_squad_status(&r.scene).2, following, "at {time}");
}

#[test]
fn orders_expire_even_when_the_player_has_not_moved() {
    let mut r = squad_rig();
    send(&mut r);
    check(&mut r, 13., 50., false);
    check(&mut r, 16., 50., true);
}

#[test]
fn a_new_order_resets_the_grace_period_even_after_a_long_move() {
    let mut r = squad_rig();
    send(&mut r);
    r.scene.time = 4.;
    send(&mut r);
    check(&mut r, 7., 600., false);
    check(&mut r, 10., 600., true);
}

#[test]
fn moderate_separation_only_recalls_when_cover_hides_the_goal() {
    let mut r = squad_rig();
    send(&mut r);
    check(&mut r, 6., 350., false);
    let mut wall = r.world.brushes[0].clone();
    wall.planes[0].distance = 220.;
    wall.planes[1].distance = -200.;
    wall.planes[4].distance = 128.;
    r.world.brushes.push(wall);
    r.physics = Physics::new(&r.world);
    check(&mut r, 9., 350., true);
}

fn under_fire() -> Rig {
    let mut r = squad_rig();
    r.world.entities.push(entity(&[
        ("classname", "npc_combine_s"),
        ("origin", "7000 0 0"),
    ]));
    r.ai = AiRuntime::new(&r.world, None);
    r.ai.enabled = true;
    r.scene = Scene::new(&r.world);
    send(&mut r);
    let npc = &mut r.ai.actors.get_mut(&2).unwrap().npc;
    npc.enemy = Some(PLAYER);
    npc.enemies.update(Some(PLAYER), Vec3::ZERO, 0., true, 0.4);
    r
}

#[test]
fn a_recent_threat_blocks_recall_until_contact_is_lost() {
    let mut r = under_fire();
    check(&mut r, 6., 600., false);
    check(&mut r, 9., 600., true);
}

#[test]
fn extreme_separation_overrides_recent_combat() {
    let mut r = under_fire();
    check(&mut r, 6., 2600., true);
}

#[test]
fn extreme_separation_still_waits_out_recent_combat_after_the_long_wait() {
    // SDK ShouldAutoSummon: past 2x grace the long-time branch sets follow
    // first, so the extreme branch (which clears bTestEnemies) never runs and
    // recent combat still blocks the recall — until the contact ages out.
    let mut r = under_fire();
    let npc = &mut r.ai.actors.get_mut(&2).unwrap().npc;
    npc.enemies.update(Some(PLAYER), Vec3::ZERO, 0., true, 20.);
    check(&mut r, 20., 2600., false);
    check(&mut r, 29., 2600., true);
}

#[test]
fn a_walking_approach_extends_the_grace_period() {
    check_approach(false);
}

#[test]
fn a_blocked_approach_extends_grace_before_the_actor_handles_failure() {
    check_approach(true);
}

fn check_approach(blocked: bool) {
    use crate::npc::{ActorPose, GoalState, MoveRequest, MoveStyle};
    let mut r = squad_rig();
    send(&mut r);
    // Still travelling to the command point, but on foot this time.
    r.scene.states[1].origin = Vec3::new(2000., 0., 0.);
    run(&mut r, 10, player_at(50.));
    let key = r.ai.actors[&1].goal.expect("follower goal");
    let feet = r.scene.states[1].origin;
    // The elevated destination has no supporting floor, so the controller
    // must retry the route. The level route is immediately available.
    let request = MoveRequest {
        target_entity: 1,
        target_feet: feet + Vec3::new(100., 0., if blocked { 50. } else { 0. }),
        style: MoveStyle::Walk,
        event_distance: 0.,
        tolerance: Default::default(),
        arrival_yaw: None,
    };
    let pose = ActorPose {
        entity: 1,
        feet,
        yaw_degrees: 0.,
        scripted_by: None,
    };
    let status = r.controller.request(key, request, pose, &r.physics, &[]);
    if blocked {
        assert!(matches!(status, GoalState::Blocked(_)), "{status:?}");
    } else {
        assert_eq!(status, GoalState::Moving);
    }
    r.ai.actors.get_mut(&1).unwrap().npc.schedule = Some("SCHED_FOLLOWER_WALK".into());
    r.scene.time = r.ai.commander.recall_after + 0.1;
    r.ai.commander.update_at = 0.;
    let tick_time = r.scene.time;
    run(&mut r, 1, player_at(50.));
    assert!(
        (r.ai.commander.recall_after - (tick_time + 5.)).abs() < 0.02,
        "approach must push recall_after to {} + grace, got {}",
        tick_time,
        r.ai.commander.recall_after
    );
    // Squad review runs first. Later in the same tick a failed movement
    // releases this actor's order independently (Follow::note_failure).
    assert_eq!(r.ai.player_squad_status(&r.scene), (1, 0, blocked));
    assert_eq!(command_goal_of(&r, 1).is_none(), blocked);
}
