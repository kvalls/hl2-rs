use super::{npc_rig, player_at, run, Rig};

fn press_use(r: &mut Rig) {
    r.ai.player_used(0, &r.world, &mut r.scene, &r.physics, player_at(50.));
}

fn in_squad(r: &Rig) -> bool {
    r.ai.actors[&0].squad.as_deref() == Some("player_squad")
}

/// A citizen too far away for autosquadding.
fn far_citizen() -> Rig {
    let mut r = npc_rig("npc_citizen", &[]);
    run(&mut r, 1, player_at(2000.));
    assert!(!in_squad(&r));
    r
}

#[test]
fn use_does_not_change_squad_membership_by_default() {
    let mut r = far_citizen();
    press_use(&mut r);
    assert!(!in_squad(&r));

    let mut member = npc_rig("npc_citizen", &[("squadname", "player_squad")]);
    run(&mut member, 1, player_at(50.));
    press_use(&mut member);
    assert!(in_squad(&member));
}

#[test]
fn allowed_use_only_adds_a_citizen_who_may_join() {
    let mut r = far_citizen();
    r.ai.set_squad_allow_use(true);
    press_use(&mut r);
    assert!(in_squad(&r));
    press_use(&mut r);
    assert!(in_squad(&r), "a member never leaves by Use");

    // SF_CITIZEN_NOT_COMMANDABLE.
    let mut refuses = npc_rig("npc_citizen", &[("spawnflags", "1048576")]);
    run(&mut refuses, 1, player_at(50.));
    refuses.ai.set_squad_allow_use(true);
    press_use(&mut refuses);
    assert!(!in_squad(&refuses));
}
