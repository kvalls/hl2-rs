//! Routes over the installed game's maps.
use super::super::*;
use crate::entities::Scene;
use crate::physics::Physics;

/// d1_trainstation_04's open elevator: the link into it is not in the graph file, its nodes were
/// kept from dropping to the shaft's floor, and Alyx's mark lies inside the elevator's.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_elevator_has_a_route_once_it_is_open() {
    let name = "d1_trainstation_04";
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
    let mut world = (source_assets::bsp::Bsp::parse(&data).unwrap())
        .world(name)
        .unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    source_assets::bone_followers::resolve(&mut world, &vfs);
    let mut scene = Scene::new(&world);
    let mut physics = Physics::new(&world);
    let revision = u32::from_le_bytes(data[1032..1036].try_into().unwrap());
    let mut controller = crate::actors::prepare_npcs(&mut world, &vfs, name, revision, &scene);
    let named = |name: &str| {
        let entities = world.entities.iter();
        let mut found = entities
            .enumerate()
            .filter(move |(_, e)| e.get("targetname") == Some(name));
        found.next().unwrap().0
    };
    let alyx = named("alyx");
    let mark = world.entities[named("mark_alyx_walk_to_elevator2")].origin();
    scene.send_named("relay_elevator_1", "Trigger", "", 0.);
    for _ in 0..400 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    for (id, s) in scene.states.iter().enumerate() {
        physics.set_entity(id, s.origin, s.rotation, s.collides());
    }
    crate::posed_colliders::pose(&world, &scene, &mut physics);
    physics.refresh_queries();
    let request = |controller: &mut Controller| {
        let key = GoalKey {
            scene: 1,
            event: 1,
            actor: alyx,
        };
        let request = MoveRequest {
            target_entity: 0,
            target_feet: mark,
            style: MoveStyle::Walk,
            event_distance: 0.,
            tolerance: Tolerance::Event,
            arrival_yaw: None,
        };
        let pose = ActorPose {
            entity: alyx,
            feet: Vec3::new(-7625.9, -4005., 384.1),
            yaw_degrees: 0.,
            scripted_by: None,
        };
        controller.request(key, request, pose, &physics, &[])
    };
    let off = request(&mut controller);
    assert_eq!(off, GoalState::Blocked(GoalBlockReason::NoRoute));
    for (id, input, ..) in &scene.ai_inputs {
        if input == "turnon" {
            assert!(controller.set_dynamic_link(*id, true));
        }
    }
    assert_eq!(request(&mut controller), GoalState::Moving);
}
