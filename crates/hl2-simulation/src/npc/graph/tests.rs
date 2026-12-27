//! Routes, most of them over the installed game's maps.
use super::super::tests::{key, make_controller, pose, request, world};
use super::super::*;
use crate::entities::Scene;
use crate::npc_probe::ActorHull;
use crate::physics::Physics;

/// An installed map with its physics after `seconds` in which the input was delivered.
struct Map {
    world: modkit_core::World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
}
impl Map {
    fn after(name: &str, input: (&str, &str), seconds: f32) -> Self {
        Self::of("hl2", name, input, seconds)
    }
    fn of(folder: &str, name: &str, (target, input): (&str, &str), seconds: f32) -> Self {
        let game = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount_game(&game, folder).unwrap();
        let data = std::fs::read(game.join(format!("{folder}/maps/{name}.bsp"))).unwrap();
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
        self.go(actor, feet, mark, (MoveStyle::Walk, tolerance))
    }
    fn go(
        &mut self,
        actor: &str,
        feet: Vec3,
        mark: &str,
        (style, tolerance): (MoveStyle, Tolerance),
    ) -> GoalState {
        let entity = self.named(actor);
        let key = GoalKey {
            scene: 1,
            event: 1,
            actor: entity,
        };
        let request = MoveRequest {
            target_entity: 0,
            target_feet: self.world.entities[self.named(mark)].origin(),
            style,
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

/// d1_trainstation_03's raid: a citizen runs from the doorway to his mark, past the one who stands
/// just inside.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_runner_goes_round_the_man_in_the_doorway() {
    let mut map = Map::after("d1_trainstation_03", ("nobody", "Use"), 0.03);
    let runner = map.named("fleeing_citizen_1");
    let peeker = map.named("citizen_PreRaid_Peeker");
    let others = [ActorHull {
        entity: Some(peeker),
        feet: Vec3::new(-3904., -4440., 384.03),
        hull: map.controller.actors[&peeker].ground.hull,
    }];
    let mut feet = Vec3::new(-3616., -4704., 384.03);
    let style = MoveStyle::parse("run_protected_all").unwrap();
    let (mark, how) = ("mark_RaidRoom_02", (style, Tolerance::Event));
    map.go("fleeing_citizen_1", feet, mark, how);
    let mut way = Vec::new();
    for tick in 0..600 {
        let pose = ActorPose {
            entity: runner,
            feet,
            yaw_degrees: 90.,
            scripted_by: None,
        };
        for step in (map.controller).tick(&map.physics, &[pose], &others, 0.015, false) {
            feet = step.feet;
            if tick % 12 == 0 {
                way.push((tick, feet.truncate().round(), format!("{:?}", step.state)));
            }
        }
    }
    let mark = Vec3::new(-4002., -4135., 384.03);
    assert!(feet.distance(mark) < 40., "{feet}: {way:?}");
}

/// d1_trainstation_05: Eli's walk to his workstation begins 1.7 units from it.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_eli_is_at_his_workstation_already() {
    let mut map = Map::after("d1_trainstation_05", ("nobody", "Use"), 0.03);
    let feet = Vec3::new(-11505.6, -610.299, 0.03);
    let state = map.walk("eli", feet, "marks_eli_workstation_1", Tolerance::Event);
    assert_eq!(state, GoalState::Arrived);
}

/// d1_trainstation_05: the teleporter's switch is a small brush in its lever's model.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_switch_is_found_in_its_lever() {
    use crate::player_use::UseView;
    let map = Map::after("d1_trainstation_05", ("tport_switch_cover_1", "Open"), 4.);
    let feet = Vec3::new(-7122.66, -1299.79, 0.03);
    let eye = feet + Vec3::Z * 64.;
    let forward = (Vec3::new(-7079., -1273., 55.) - eye).normalize();
    let view = UseView::new(eye, forward, feet, false);
    let used = map.scene.find_use(&map.world, &map.physics, &view);
    let used = used.map(|found| found.entity);
    assert_eq!(used, Some(map.named("tport_switch")));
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

/// Barney runs from his room, through its door, to the railing where he throws the crowbar. The
/// graph of this map is two revisions behind the map, as it came with the game.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_graph_older_than_its_map_leads_barney_to_the_railing() {
    let mut map = Map::after("d1_trainstation_06", ("nobody", "Use"), 0.03);
    let feet = Vec3::new(-9552., -3668., 464.03);
    let how = (MoveStyle::parse("ACT_RUN").unwrap(), Tolerance::Event);
    let way = map.go("barney", feet, "hint_railing", how);
    assert!(way.is_moving(), "{way:?}");
}

#[test]
fn a_mark_over_the_floor_is_walked_to_and_one_on_a_ledge_is_not() {
    // The mark of Alyx's climb in ep1_citadel_00 hangs over the rubble; half a hull's height
    // (36) is the most a goal may hang.
    let physics = Physics::new(&world(vec![]));
    for (height, arrives) in [(16., true), (35., true), (40., false)] {
        let mut controller = make_controller(None);
        let mut feet = Vec3::ZERO;
        let mark = Vec3::new(74., 0., height);
        controller.request(key(1), request(mark), pose(feet), &physics, &[]);
        for _ in 0..200 {
            for moved in controller.tick(&physics, &[pose(feet)], &[], 0.015, false) {
                feet = moved.feet;
            }
        }
        let state = controller.status(key(1)).unwrap();
        assert_eq!(state.is_arrived(), arrives, "{height} {state:?} {feet}");
    }
}
