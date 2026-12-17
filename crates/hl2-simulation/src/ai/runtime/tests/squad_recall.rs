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
