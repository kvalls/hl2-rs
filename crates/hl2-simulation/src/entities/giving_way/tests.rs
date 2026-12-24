use super::*;
use crate::npc_probe::HullTrace;
use modkit_core::Entity;

/// A floor at height 0, and a wall that nothing passes beyond `wall` on the y axis.
struct Room {
    wall: f32,
}
impl NpcCollisionWorld for Room {
    fn npc_trace_hull(&self, start: Vec3, end: Vec3, hull: Hull, _: Query<'_>) -> HullTrace {
        let mut hit = HullTrace::clear();
        let limit = self.wall - hull.mins.y;
        if end.y < limit && start.y > end.y {
            hit.trace.fraction = ((start.y - limit) / (start.y - end.y)).clamp(0., 1.);
        }
        if end.z < 0. && start.z >= 0. {
            hit.trace.fraction = hit.trace.fraction.min(start.z / (start.z - end.z));
        }
        hit
    }
}

/// A player at the origin and an NPC at `feet` that walks at `velocity` through them.
fn meeting(feet: Vec3, velocity: Vec3) -> (Scene, Player) {
    let world = World {
        entities: vec![Entity {
            properties: vec![("classname".into(), "npc_barney".into())],
        }],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.scene_actors.near.push(Near {
        entity: 0,
        feet,
        velocity,
        forward: Vec3::X,
        walking: velocity != Vec3::ZERO,
        hull: Hull {
            mins: Vec3::new(-13., -13., 0.),
            maxs: Vec3::new(13., 13., 72.),
        },
        passing: true,
    });
    (scene, Player::new(Vec3::new(0., 0., 64.)))
}

/// The way the input moves the player, in world space.
fn way(input: Input) -> Vec3 {
    let ahead = Vec3::new(input.yaw.cos(), input.yaw.sin(), 0.);
    let right = Vec3::new(input.yaw.sin(), -input.yaw.cos(), 0.);
    ahead * input.forward + right * input.side
}

#[test]
fn a_standing_player_goes_to_the_side_of_the_path_they_stand_on() {
    let open = Room { wall: -1000. };
    // From the west, a little to the north of the player: they are right of its path.
    let (scene, player) = meeting(Vec3::new(-20., 5., 0.), Vec3::new(80., 0., 0.));
    let gone = way(scene.give_way(Input::default(), &player, &open));
    assert!(gone.y < -1. && gone.x.abs() < 0.01, "{gone}");
    // From a little to the south: left.
    let (scene, player) = meeting(Vec3::new(-20., -5., 0.), Vec3::new(80., 0., 0.));
    let gone = way(scene.give_way(Input::default(), &player, &open));
    assert!(gone.y > 1. && gone.x.abs() < 0.01, "{gone}");
}

#[test]
fn a_wall_on_that_side_sends_the_player_to_the_other() {
    let narrow = Room { wall: -20. };
    let (scene, player) = meeting(Vec3::new(-20., 5., 0.), Vec3::new(80., 0., 0.));
    let gone = way(scene.give_way(Input::default(), &player, &narrow));
    assert!(gone.y > 1. && gone.x.abs() < 0.01, "{gone}");
}

#[test]
fn an_npc_out_of_reach_or_not_passing_leaves_the_input_alone() {
    let open = Room { wall: -1000. };
    let held = Input {
        forward: 1.,
        ..Default::default()
    };
    // Diagonally at the corner of the boxes: 41 units away, the player looks 32 far.
    let (scene, player) = meeting(Vec3::new(-29., 29., 0.), Vec3::new(80., 0., 0.));
    assert_eq!(
        way(scene.give_way(Input::default(), &player, &open)),
        Vec3::ZERO
    );
    let (mut scene, player) = meeting(Vec3::new(-20., 5., 0.), Vec3::new(80., 0., 0.));
    scene.scene_actors.near[0].passing = false;
    assert_eq!(way(scene.give_way(held, &player, &open)), Vec3::X);
    // One that stands still pushes only a player who is inside it.
    let (scene, player) = meeting(Vec3::new(-25., 0., 0.), Vec3::ZERO);
    assert_eq!(
        way(scene.give_way(Input::default(), &player, &open)),
        Vec3::ZERO
    );
}

#[test]
fn a_player_who_walks_veers_off() {
    let open = Room { wall: -1000. };
    // Towards each other: the player looks 41 units far and goes mostly sideways.
    let (scene, player) = meeting(Vec3::new(30., 5., 0.), Vec3::new(-80., 0., 0.));
    let held = Input {
        forward: 1.,
        ..Default::default()
    };
    let gone = way(scene.give_way(held, &player, &open));
    assert!(gone.x > 0. && gone.y < -gone.x, "{gone}");
}
