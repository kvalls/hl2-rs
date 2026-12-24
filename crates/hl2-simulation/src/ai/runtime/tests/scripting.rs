use super::{npc_rig, player_at, rig, run, NpcState, Rig, Vec3};
use crate::ai::conditions::COND_PROVOKED;

fn send(r: &mut Rig, input: &str) {
    r.scene.send(0, input, "");
    r.scene.tick(&r.world, Vec3::ZERO, 0.);
}

fn visibility(r: &mut Rig, seen: bool, sleeping: bool) {
    let pvs = if seen { [0].into() } else { Default::default() };
    r.scene.look_targets.set_pvs(pvs, r.scene.time + 0.015);
    run(r, 1, player_at(2000.));
    assert_eq!(r.scene.states[0].ai_sleeping, sleeping);
}

#[test]
fn map_scripting_delays_auto_sleep_without_taking_control_or_forcing_wake() {
    let mut r = npc_rig("npc_alyx", &[("sleepstate", "4")]);
    send(&mut r, "StartScripting");
    visibility(&mut r, false, false);
    assert!(r.ai.actors[&0].decisions.count > 0);
    send(&mut r, "StopScripting");
    visibility(&mut r, false, true);
    send(&mut r, "StartScripting");
    visibility(&mut r, false, true);
    visibility(&mut r, true, false);
    visibility(&mut r, false, false);
    assert!(!r
        .scene
        .diagnostics
        .unsupported
        .keys()
        .any(|k| k.ends_with("Scripting")));
}

#[test]
fn seeing_a_scripted_actor_does_not_arm_auto_sleep() {
    let mut r = npc_rig("npc_combine_s", &[("sleepstate", "5")]);
    send(&mut r, "StartScripting");
    visibility(&mut r, true, false);
    send(&mut r, "StopScripting");
    visibility(&mut r, false, false);
    visibility(&mut r, true, false);
    visibility(&mut r, false, true);
    send(&mut r, "EnableSpeakWhileScripting");
    assert_eq!(
        r.scene
            .diagnostics
            .unsupported
            .get("npc_combine_s.EnableSpeakWhileScripting"),
        Some(&1)
    );
}

#[test]
fn ally_speech_override_is_independent_of_both_script_states() {
    let mut r = npc_rig("npc_citizen", &[]);
    let check = |r: &mut Rig, blocked| {
        r.ai.diagnostics.ally_speech.clear();
        r.ai.ally_say(
            0,
            "TLK_WOUND",
            &r.world,
            &mut r.scene,
            (player_at(50.), false),
        );
        // Without a talker database an allowed attempt reaches rule selection.
        let reason = if blocked {
            "TLK_WOUND:scripting"
        } else {
            "TLK_WOUND:no_rule"
        };
        assert_eq!(r.ai.diagnostics.ally_speech.get(reason), Some(&1));
    };
    send(&mut r, "StartScripting");
    check(&mut r, true);
    send(&mut r, "EnableSpeakWhileScripting");
    check(&mut r, false);
    send(&mut r, "DisableSpeakWhileScripting");
    check(&mut r, true);
    send(&mut r, "StopScripting");
    check(&mut r, false);
    r.ai.actors.get_mut(&0).unwrap().npc.state = NpcState::Script;
    check(&mut r, true);
    send(&mut r, "EnableSpeakWhileScripting");
    check(&mut r, false);
    assert!(r.scene.diagnostics.unsupported.is_empty());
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
