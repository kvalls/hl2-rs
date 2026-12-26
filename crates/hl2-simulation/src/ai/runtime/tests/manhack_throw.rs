use super::*;

/// A cop with a manhack in his hand lets go: it flies up, falls until its engine starts, and is
/// after his enemy with his squad. When he dies with it in his hand it drops.
#[test]
fn a_thrown_manhack_goes_up_and_after_the_cops_enemy() {
    for dies in [false, true] {
        let mut r = rig();
        r.ai.enabled = true;
        let flags = crate::ai::manhack::carried_flags(&r.world.entities[0]);
        let manhack = entity(&[
            ("classname", "npc_manhack"),
            ("origin", "0 0 400"),
            ("spawnflags", &flags.to_string()),
        ]);
        let id = r.scene.spawn_entity(&mut r.world, manhack.clone());
        r.ai.add_actor(id, &manhack);
        let cop = r.ai.actors.get_mut(&0).unwrap();
        cop.npc.set_enemy(Some(PLAYER), 0.);
        cop.squad_name = Some("cops".into());
        r.ai.hand_manhack(&r.world, &mut r.scene, 0, id);
        run(&mut r, 1, player_at(300.));
        let height = |r: &Rig| r.scene.states[id].origin.z;
        let before = height(&r);
        r.scene.set_parent(&r.world, id, 0, None, true);
        if dies {
            r.scene.states[0].killed = true;
        } else {
            r.ai.throw_manhack(&mut r.scene, 0);
        }
        run(&mut r, 14, player_at(300.));
        let AiClass::Manhack(m) = &r.ai.actors[&id].class else {
            panic!("no manhack")
        };
        assert!(!m.carried && m.falls && !m.waits);
        assert_eq!(height(&r) > before + 20., !dies, "{}", height(&r));
        assert!(r.scene.states[id].parent.is_none());
        assert_eq!(r.ai.actors[&id].npc.enemy, Some(PLAYER));
        assert_eq!(r.ai.actors[&id].squad.as_deref(), Some("cops"));
    }
}
