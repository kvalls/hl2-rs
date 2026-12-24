//! Routes over the installed game's maps.
use super::super::*;
use crate::entities::Scene;
use crate::physics::Physics;

/// An installed map with its physics after `seconds` in which the input was delivered.
struct Map {
    world: modkit_core::World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
}
impl Map {
    fn after(name: &str, (target, input): (&str, &str), seconds: f32) -> Self {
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
        let controller = crate::actors::prepare_npcs(&mut world, &vfs, name, revision, &scene);
        scene.send_named(target, input, "", 0.);
        for _ in 0..(seconds / 0.015) as usize {
            scene.tick(&world, Vec3::ZERO, 0.015);
        }
        for (id, s) in scene.states.iter().enumerate() {
            physics.set_entity(id, s.origin, s.rotation, s.collides());
        }
        crate::posed_colliders::pose(&world, &scene, &mut physics);
        physics.refresh_queries();
        Self {
            world,
            scene,
            physics,
            controller,
        }
    }
    fn named(&self, name: &str) -> usize {
        (self.world.entities.iter())
            .position(|e| e.is_named(name))
            .unwrap()
    }
    /// `actor` stands at `feet` and is asked to walk to the entity `mark`.
    fn walk(&mut self, actor: &str, feet: Vec3, mark: &str, tolerance: Tolerance) -> GoalState {
        let entity = self.named(actor);
        let key = GoalKey {
            scene: 1,
            event: 1,
            actor: entity,
        };
        let request = MoveRequest {
            target_entity: 0,
            target_feet: self.world.entities[self.named(mark)].origin(),
            style: MoveStyle::Walk,
            event_distance: 0.,
            tolerance,
            arrival_yaw: None,
        };
        let pose = ActorPose {
            entity,
            feet,
            yaw_degrees: 0.,
            scripted_by: None,
        };
        (self.controller).request(key, request, pose, &self.physics, &[])
    }
}

/// d1_trainstation_05: Kleiner's lift has brought him up; he walks off it to his console.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_kleiner_walks_off_his_lift() {
    let mut map = Map::after("d1_trainstation_05", ("kleiner_console_lift_1", "Open"), 3.);
    let lift = map.named("kleiner_console_lift_1");
    let height = map.scene.states[lift].origin.z;
    assert!((height - 92.).abs() < 0.1, "{height}");
    let feet = Vec3::new(-7103., -1505., 94.1);
    let state = map.walk(
        "kleiner",
        feet,
        "kleiner_console_lift_ss_2",
        Tolerance::Short,
    );
    assert_eq!(state, GoalState::Moving);
}

/// d1_trainstation_04's open elevator: the link into it is not in the graph file, its nodes were
/// kept from dropping to the shaft's floor, and Alyx's mark lies inside the elevator's.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_elevator_has_a_route_once_it_is_open() {
    let mut map = Map::after("d1_trainstation_04", ("relay_elevator_1", "Trigger"), 6.);
    let feet = Vec3::new(-7625.9, -4005., 384.1);
    let mark = "mark_alyx_walk_to_elevator2";
    let off = map.walk("alyx", feet, mark, Tolerance::Event);
    assert_eq!(off, GoalState::Blocked(GoalBlockReason::NoRoute));
    for (id, input, ..) in &map.scene.ai_inputs {
        if input == "turnon" {
            assert!(map.controller.set_dynamic_link(*id, true));
        }
    }
    assert_eq!(
        map.walk("alyx", feet, mark, Tolerance::Event),
        GoalState::Moving
    );
}
