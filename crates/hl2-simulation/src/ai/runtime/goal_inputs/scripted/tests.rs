use super::{named, AiRuntime, Scene, MOVE};
use crate::ai::runtime::helicopters::tests::{entity, Rig};
use glam::Vec3;
use modkit_core::{Entity, World};

const PLAYER_AT: Vec3 = Vec3::new(0., 180., 0.);

fn hint(group: &str, origin: &str) -> Entity {
    entity(&[
        ("classname", "info_node_hint"),
        ("Group", group),
        ("origin", origin),
    ])
}

fn actors(goal: &str, schedule: &str, destinations: impl IntoIterator<Item = Entity>) -> Rig {
    let cop = |name| entity(&[("classname", "npc_metropolice"), ("targetname", name)]);
    let mut entities = vec![
        cop("guard_1"),
        cop("guard_2"),
        entity(&[
            ("classname", "aiscripted_schedule"),
            ("m_iszEntity", "guard_*"),
            ("goalent", goal),
            ("schedule", schedule),
            ("graball", "1"),
            ("spawnflags", "4"),
        ]),
    ];
    entities.extend(destinations);
    Rig::new(World {
        entities,
        ..Default::default()
    })
}

fn start(r: &mut Rig) -> Option<(Vec3, bool)> {
    r.ai.scripted_schedule_input(&r.world, &mut r.scene, (2, "startschedule"), PLAYER_AT);
    r.ai.actors[&0].npc.script_goal
}

#[test]
fn group_run_uses_the_first_available_hint_even_without_a_busy_type() {
    let mut r = actors(
        "Shelter",
        "2",
        [
            hint("elsewhere", "10 0 0"),
            hint("shelter", "240 0 0"),
            hint("shelter", "40 0 0"),
        ],
    );
    let goal = Some((Vec3::X * 240., true));
    assert_eq!(start(&mut r), goal);
    assert_eq!(r.ai.actors[&1].npc.script_goal, goal);
    assert_eq!(r.ai.actors[&1].npc.schedule.as_deref(), Some(MOVE));
    assert!(r.ai.hint_locks.is_empty());
    assert!(r.ai.diagnostics.unknown_goals.is_empty());
}

#[test]
fn only_enabled_live_unoccupied_nodes_can_supply_a_group_goal() {
    let mut r = actors(
        "post",
        "2",
        [
            hint("post", "10 0 0"),
            hint("post", "20 0 0"),
            entity(&[
                ("classname", "info_node_hint"),
                ("Group", "post"),
                ("origin", "30 0 0"),
                ("StartHintDisabled", "1"),
            ]),
        ],
    );
    r.scene.states[3].killed = true;
    r.ai.hint_locks.insert(4, 0);
    assert_eq!(start(&mut r), None);
    assert_eq!(r.ai.diagnostics.unknown_goals["aiscripted goal post"], 1);
    r.ai.switch_hint(5, true);
    assert_eq!(start(&mut r), Some((Vec3::X * 30., true)));
    r.ai.hint_locks.remove(&4);
    assert_eq!(start(&mut r), Some((Vec3::X * 20., true)));
}

#[test]
fn direct_goals_still_win_over_a_group_with_the_same_name() {
    let mut named = actors(
        "post",
        "2",
        [
            hint("post", "10 0 0"),
            entity(&[
                ("classname", "info_target"),
                ("targetname", "Post"),
                ("origin", "120 0 0"),
            ]),
        ],
    );
    assert_eq!(start(&mut named), Some((Vec3::X * 120., true)));
    let mut player = actors("!player", "2", [hint("!player", "10 0 0")]);
    assert_eq!(start(&mut player), Some((PLAYER_AT, true)));
}

#[test]
fn an_empty_goal_a_class_or_a_different_order_never_takes_a_group_hint() {
    for (goal, order) in [
        ("", "2"),
        ("npc_metropolice", "2"),
        ("path", "5"),
        ("walk", "1"),
    ] {
        let mut r = actors(goal, order, [hint(goal, "100 0 0")]);
        assert_eq!(start(&mut r), None, "{goal} order {order}");
        assert_eq!(r.ai.diagnostics.unknown_goals.len(), 1);
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_group_runs_are_in_city_17_and_absent_from_the_station() {
    let maps = source_assets::install::discover().unwrap().join("hl2/maps");
    for (map, expected) in [
        ("d1_trainstation_01", 0),
        ("d1_trainstation_02", 0),
        ("d1_trainstation_03", 0),
        ("d1_trainstation_04", 0),
        ("d1_trainstation_05", 0),
        ("d1_trainstation_06", 0),
        ("d3_c17_05", 2),
        ("d3_c17_06a", 1),
        ("d3_c17_07", 1),
    ] {
        let world = World {
            entities: source_assets::bsp::read_entities(&maps.join(format!("{map}.bsp"))).unwrap(),
            ..Default::default()
        };
        let scene = Scene::new(&world);
        let ai = AiRuntime::new(&world, None);
        let mut count = 0;
        for script in world
            .entities
            .iter()
            .filter(|e| e.class() == "aiscripted_schedule")
        {
            let group = script.get("goalent").unwrap_or("");
            if group.eq_ignore_ascii_case("!player") || named(&world, group).is_some() {
                continue;
            }
            if let Some(id) = ai.run_goal_hint(&world, &scene, script, group) {
                assert_eq!(world.entities[id].get("Group"), Some(group), "{map}");
                count += 1;
            }
        }
        assert_eq!(count, expected, "{map}");
    }
}
