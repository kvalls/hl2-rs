//! How often an NPC decides, near the player and far from them.
use super::{npc_rig, player_at, run, PlayerState, THINK_INTERVAL};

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
