use super::*;
use crate::{
    movement::{Input, TICK},
    Brush, Plane, World,
};

/// A floor at 0 and, from x = 40 on, a box of this height.
fn ground_and_box(height: f32) -> World {
    let solid = |mins: Vec3, maxs: Vec3| {
        let sides = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|axis| {
            [(axis, axis.dot(maxs)), (-axis, -axis.dot(mins))]
                .map(|(normal, distance)| Plane { normal, distance })
        });
        Brush {
            planes: sides.collect(),
            contents: 1,
        }
    };
    World {
        brushes: vec![
            solid(Vec3::new(-900., -900., -16.), Vec3::new(900., 900., 0.)),
            solid(Vec3::new(40., -900., 0.), Vec3::new(900., 900., height)),
        ],
        ..World::default()
    }
}

/// Stands on the floor at x = -200, or at the foot of the box.
fn standing(world: &World, x: f32) -> Player {
    let mut player = Player::new(Vec3::new(x, 0., 64.05));
    for _ in 0..4 {
        player.step(Input::default(), world, TICK);
    }
    assert!(player.grounded && player.eye_height == 64.);
    player
}

/// Runs at the box and jumps before it; `crouch` tells from the tick since the jump whether
/// the key is down. Where the feet are after two seconds.
fn jumps_at(height: f32, crouch: impl Fn(i32) -> bool) -> Vec3 {
    let world = ground_and_box(height);
    let mut player = standing(&world, -200.);
    let mut since = None;
    for tick in 0..134 {
        if since.is_none() && player.feet.x > -24. {
            since = Some(tick);
        }
        let now = since.map_or(-1, |at| tick - at);
        let input = Input {
            forward: 1.,
            jump: (0..8).contains(&now),
            crouch: now >= 0 && crouch(now),
            ..Input::default()
        };
        player.step(input, &world, TICK);
    }
    player.feet
}

#[test]
fn a_plain_jump_clears_57_units_and_not_more() {
    for height in [18., 40., 56.] {
        let feet = jumps_at(height, |_| false);
        assert!(
            feet.x > 60. && (feet.z - height).abs() < 0.1,
            "{height}: {feet}"
        );
    }
    let feet = jumps_at(60., |_| false);
    assert!(feet.x < 24.1 && feet.z < 0.1, "{feet}");
}

#[test]
fn the_crouch_key_makes_a_jump_no_higher_and_keeps_him_down() {
    let world = ground_and_box(40.);
    // With the jump, or a moment after it.
    for from in [0, 3, 10] {
        let feet = jumps_at(40., |now| now >= from);
        assert!(feet.x > 30. && (feet.z - 40.).abs() < 0.1, "{from}: {feet}");
    }
    // Who is all the way down before he jumps gets 21 units and no more.
    let mut player = standing(&world, 23.);
    let input = Input {
        crouch: true,
        ..Input::default()
    };
    for _ in 0..30 {
        player.step(input, &world, TICK);
    }
    let mut top = 0f32;
    for tick in 0..60 {
        let jump = Input {
            jump: tick == 0,
            forward: 1.,
            ..input
        };
        player.step(jump, &world, TICK);
        assert!(player.crouched);
        top = top.max(player.feet.z);
    }
    assert!((20. ..22.).contains(&top) && player.feet.x < 24.1, "{top}");
}

#[test]
fn the_view_does_not_notice_the_legs() {
    let world = ground_and_box(0.);
    let mut player = standing(&world, -200.);
    let mut drawn_up = 0;
    let mut height = player.eye().z;
    let mut speed = 0f32;
    for tick in 0..60 {
        let input = Input {
            jump: tick == 0,
            ..Input::default()
        };
        player.step(input, &world, TICK);
        drawn_up += usize::from(player.crouched);
        let went = player.eye().z - height;
        // Up at 151 units a second at most, and down no faster than he fell.
        assert!(went.abs() < 2.7, "{tick}: {went}");
        speed = speed.min(went);
        height = player.eye().z;
    }
    assert!(speed < -1.5);
    assert_eq!((player.eye_height, player.feet.z < 0.1), (64., true));
    // From the tick after the jump until he comes down.
    assert!((30..=34).contains(&drawn_up), "{drawn_up}");
}

/// How many ticks the player waits on the ground for each jump after his first, pressing the key
/// anew every other tick and running from here.
fn waits(world: &World, from: f32) -> Vec<i32> {
    let mut player = standing(world, from);
    let (mut waits, mut landed) = (Vec::new(), None);
    for tick in 0..120 {
        let input = Input {
            forward: 1.,
            jump: tick % 2 == 0,
            ..Input::default()
        };
        player.step(input, world, TICK);
        if player.jumped {
            waits.push(tick - landed.take().unwrap_or(tick));
        } else if player.grounded {
            landed = landed.or(Some(tick));
        }
    }
    waits.split_off(1)
}

#[test]
fn the_next_jump_waits_for_the_view_to_come_up() {
    // Down on what he jumped from, the legs had their whole way: hardly any wait.
    let flat = waits(&ground_and_box(0.), -800.);
    assert!(
        flat.len() > 1 && flat.iter().all(|wait| (0..=3).contains(wait)),
        "{flat:?}"
    );
    // Onto a box they had next to nothing of it.
    let box_top = waits(&ground_and_box(40.), -30.);
    let longest = box_top.iter().max().unwrap();
    assert!((5..=14).contains(longest), "{box_top:?}");
}

#[test]
fn a_crouch_takes_its_time_on_the_ground() {
    let world = ground_and_box(0.);
    let mut player = standing(&world, -200.);
    let down = Input {
        crouch: true,
        ..Input::default()
    };
    let mut ticks = 0;
    while !player.crouched {
        assert!(player.eye_height > 28. && player.hull_maxs().z == 72.);
        player.step(down, &world, TICK);
        ticks += 1;
    }
    // Past 0.4 s.
    assert_eq!((ticks, player.eye_height), (28, 28.));
    ticks = 0;
    while player.crouched {
        assert!(player.hull_maxs().z == 36.);
        player.step(Input::default(), &world, TICK);
        ticks += 1;
    }
    assert_eq!((ticks, player.eye_height), (15, 64.));
    assert!(player.feet.z < 0.1);
}

#[test]
fn letting_go_early_turns_the_crouch_round() {
    let world = ground_and_box(0.);
    let mut player = standing(&world, -200.);
    for _ in 0..14 {
        let down = Input {
            crouch: true,
            ..Input::default()
        };
        player.step(down, &world, TICK);
    }
    let half = player.eye_height;
    assert!((44. ..50.).contains(&half), "{half}");
    player.step(Input::default(), &world, TICK);
    assert!((player.eye_height - half).abs() < 6.);
    let mut ticks = 1;
    while player.eye_height < 64. {
        player.step(Input::default(), &world, TICK);
        ticks += 1;
    }
    assert!((6..=9).contains(&ticks) && !player.crouched, "{ticks}");
}
