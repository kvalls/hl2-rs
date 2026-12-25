use super::*;
use crate::movement::TICK;
use crate::{Brush, Plane, World, CONTENTS_SLIME};

fn block(min: Vec3, max: Vec3, contents: u32) -> Brush {
    let sides = Vec3::AXES.into_iter().enumerate();
    let planes = sides.flat_map(|(axis, unit)| {
        [(unit, max[axis]), (-unit, -min[axis])]
            .map(|(normal, distance)| Plane { normal, distance })
    });
    Brush {
        planes: planes.collect(),
        contents,
    }
}

/// Water with the surface at 0, `depth` deep, and in the east a shore of the
/// given height.
fn basin(depth: f32, shore: f32, contents: u32) -> World {
    let floor = block(
        Vec3::new(-999., -999., -depth - 16.),
        Vec3::new(999., 999., -depth),
        1,
    );
    let land = block(
        Vec3::new(300., -999., -depth),
        Vec3::new(999., 999., shore),
        1,
    );
    World {
        brushes: vec![floor, land],
        water_brushes: vec![block(
            Vec3::new(-999., -999., -depth),
            Vec3::new(999., 999., 0.),
            contents,
        )],
        ..Default::default()
    }
}

fn at(feet: Vec3) -> Player {
    Player::new(feet + Vec3::Z * 64.)
}

fn run(player: &mut Player, input: Input, world: &World, ticks: usize) {
    for _ in 0..ticks {
        player.step(input, world, TICK);
    }
}

#[test]
fn depth_is_told_at_the_feet_the_middle_and_the_eyes() {
    let world = basin(200., 0., 0x20);
    let depth = |feet: f32| {
        let mut player = at(Vec3::Z * feet);
        player.check_water(&world);
        (player.water, player.liquid)
    };
    assert_eq!(depth(0.), (0, None));
    assert_eq!(depth(-10.), (FEET, Some(Liquid::Water)));
    assert_eq!(depth(-40.), (WAIST, Some(Liquid::Water)));
    assert_eq!(depth(-70.), (EYES, Some(Liquid::Water)));
}

#[test]
fn he_sinks_slowly_and_a_long_fall_ends_softly() {
    let world = basin(900., 0., 0x20);
    let mut player = at(Vec3::Z * 600.);
    let mut landed = false;
    let mut fastest = 0f32;
    for _ in 0..600 {
        player.step(Input::default(), &world, TICK);
        landed |= player.landed.is_some();
        fastest = fastest.min(player.velocity.z);
    }
    assert!(fastest < -800., "{fastest}");
    assert!(!landed && !player.grounded && player.water == EYES);
    // 60 wished downwards, of which water leaves 80 %.
    assert!(
        (player.velocity.z + 48.).abs() < 0.01,
        "{}",
        player.velocity
    );
}

#[test]
fn he_swims_where_he_looks_and_rises_with_the_jump_key() {
    let world = basin(900., 0., 0x20);
    let mut player = at(Vec3::new(-900., 0., -500.));
    let ahead = Input {
        forward: 1.,
        ..Input::default()
    };
    run(&mut player, ahead, &world, 100);
    assert!(
        (player.velocity - Vec3::X * 152.).length() < 0.1,
        "{}",
        player.velocity
    );
    let down = Input {
        pitch: -1.,
        ..ahead
    };
    run(&mut player, down, &world, 100);
    let slope = player.velocity.z / player.velocity.x;
    assert!((slope + 1f32.tan()).abs() < 0.01, "{slope}");

    // While he rises off the ground only a quarter of the friction and of the push counts.
    let mut player = at(Vec3::Z * -500.);
    let rise = Input {
        jump: true,
        ..Input::default()
    };
    let mut strokes = 0;
    for _ in 0..200 {
        player.step(rise, &world, TICK);
        strokes += usize::from(player.stroke);
    }
    assert!(
        (player.velocity.z - 104.2).abs() < 0.01,
        "{}",
        player.velocity.z
    );
    // Heard once a second.
    assert_eq!(strokes, 3);
}

#[test]
fn slime_lifts_less_and_a_dead_man_does_not_swim() {
    let world = basin(900., 0., CONTENTS_SLIME);
    let mut player = at(Vec3::Z * -500.);
    let rise = Input {
        jump: true,
        forward: 1.,
        ..Input::default()
    };
    run(&mut player, rise, &world, 5);
    assert_eq!(player.liquid, Some(Liquid::Slime));
    let lively = player.velocity.z;
    assert!((80. ..100.).contains(&lively), "{lively}");
    player.dead = true;
    run(&mut player, rise, &world, 200);
    assert!(
        (player.velocity - Vec3::Z * -48.).length() < 0.1,
        "{}",
        player.velocity
    );
}

#[test]
fn an_edge_in_front_of_the_waist_lifts_him_out() {
    let swim = Input {
        forward: 1.,
        jump: true,
        ..Input::default()
    };
    let climbs = |shore: f32| {
        let world = basin(200., shore, 0x20);
        let mut player = at(Vec3::new(200., 0., -60.));
        run(&mut player, swim, &world, 200);
        player.feet.x > 320. && player.grounded && (player.feet.z - shore).abs() < 0.1
    };
    assert!(climbs(8.));
    assert!(climbs(30.));
    // Over his head: nowhere to hop to.
    assert!(!climbs(120.));
}

#[test]
fn he_wades_ashore_and_stands_on_the_ground_under_water() {
    let world = basin(50., -40., 0x20);
    let mut player = at(Vec3::new(200., 0., -49.9));
    run(&mut player, Input::default(), &world, 20);
    assert!(player.grounded && player.water == WAIST);
    let ahead = Input {
        forward: 1.,
        ..Input::default()
    };
    run(&mut player, ahead, &world, 100);
    assert!(player.feet.x > 320., "{}", player.feet);
    assert_eq!((player.water, player.grounded), (WAIST, true));
}

#[test]
fn a_shallow_contact_lets_go_without_passing_through_the_wall() {
    let mut world = basin(900., 0., 0x20);
    let wall = block(Vec3::new(16., -100., -600.), Vec3::new(24., 100., -300.), 1);
    world.brushes.push(wall);
    let mut player = at(Vec3::new(0.5, 0., -500.));
    player.water = EYES;
    let aside = Input {
        side: 1.,
        ..Input::default()
    };
    player.step(aside, &world, TICK);
    assert!(player.feet.x <= 0. && player.feet.y < 0. && !player.stuck);
    let ahead = Input {
        forward: 1.,
        ..Input::default()
    };
    run(&mut player, ahead, &world, 24);
    assert!(player.feet.x <= 0., "{}", player.feet);
}

#[test]
fn the_vertical_keys_and_sprinting_count_in_the_water() {
    let world = basin(900., 0., 0x20);
    let swims = |input: Input| {
        let mut player = at(Vec3::new(-900., 0., -500.));
        run(&mut player, input, &world, 100);
        player.velocity
    };
    let vertical = |up: f32| {
        swims(Input {
            up,
            ..Input::default()
        })
    };
    assert!(vertical(1.).z > 50. && vertical(-1.).z < -100.);
    let sprint = swims(Input {
        forward: 1.,
        sprint: true,
        ..Input::default()
    });
    assert!((sprint.x - 256.).abs() < 0.1, "{sprint}");
}

#[test]
fn a_crouch_in_deep_water_draws_the_feet_up_and_needs_room_to_end() {
    let mut world = basin(900., 0., 0x20);
    let mut player = at(Vec3::Z * -500.);
    let crouch = Input {
        crouch: true,
        ..Input::default()
    };
    let eye = player.eye().z;
    run(&mut player, crouch, &world, 2);
    assert!(player.crouched && !player.grounded && (player.eye().z - eye).abs() < 3.);
    let feet = player.feet.z;
    let box_at = |low: f32| {
        block(
            Vec3::new(-64., -64., low),
            Vec3::new(64., 64., low + 16.),
            1,
        )
    };
    world.brushes.push(box_at(feet + 40.));
    world.brushes.push(box_at(feet - 30.));
    run(&mut player, Input::default(), &world, 20);
    assert!(player.crouched);
    world.brushes.truncate(2);
    run(&mut player, Input::default(), &world, 20);
    assert!(!player.crouched);
}

#[test]
fn what_carries_him_carries_him_under_water_too() {
    let world = basin(900., 0., 0x20);
    let mut player = at(Vec3::Z * -500.);
    player.check_water(&world);
    player.base_velocity = Vec3::new(120., 0., 0.);
    player.step(Input::default(), &world, TICK);
    assert!((player.feet.x - 120. * TICK).abs() < 1e-3 && player.velocity.x.abs() < 1e-3);
    // On the ground, against a step.
    let world = basin(200., -190., 0x20);
    let mut player = at(Vec3::new(283., 0., -200.));
    run(&mut player, Input::default(), &world, 3);
    assert!(player.grounded);
    player.base_velocity = Vec3::new(200., 0., 0.);
    player.step(Input::default(), &world, TICK);
    assert!(
        player.feet.x > 283. && player.velocity.x.abs() < 1.,
        "{player:?}"
    );
}
