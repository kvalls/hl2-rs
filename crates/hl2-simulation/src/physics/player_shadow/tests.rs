// Synthetic scenes, except where a test names the owned installation.
use super::*;
use modkit_core::movement::{Input, TICK};
use rapier3d::prelude::MassProperties;

/// One tick in the game's order: the physics step, what it did to the player, their move and
/// where the shadow goes next.
fn tick(physics: &mut Physics, player: &mut Player, input: Input) {
    physics.tick(TICK);
    physics.player_shadow_feedback(player);
    let feet = player.feet;
    player.step(input, physics, TICK);
    physics.update_player_shadow(&ShadowMove::new(player, feet, None), TICK);
}

/// An empty world with a floor plate (synthetic values, not game data).
fn floor() -> Physics {
    let mut physics = Physics::new(&modkit_core::World::default());
    physics.colliders.insert(
        ColliderBuilder::cuboid(2000. * SCALE, 2000. * SCALE, 8. * SCALE)
            .translation(vector(Vec3::Z * -8.))
            .friction(0.8),
    );
    physics
}

/// A box of `half` extents and `mass` centered at `at`, with the gap the game's props keep.
fn free_box(physics: &mut Physics, half: Vec3, mass: f32, at: Vec3) -> RigidBodyHandle {
    let volume = 8. * half.x * half.y * half.z * SCALE.powi(3);
    let body = physics.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(vector(at))
            .additional_mass_properties(MassProperties::from_cuboid(mass / volume, vector(half))),
    );
    physics.colliders.insert_with_parent(
        ColliderBuilder::cuboid(half.x * SCALE, half.y * SCALE, half.z * SCALE)
            .density(0.)
            .friction(0.8)
            .friction_combine_rule(CoefficientCombineRule::Multiply)
            .contact_skin(VPHYSICS_CONTACT_MARGIN * SCALE),
        body,
        &mut physics.bodies,
    );
    physics.refresh_queries();
    body
}

/// A box too high to step onto, 32 units ahead of the origin.
fn tall_box(mass: f32) -> (Physics, RigidBodyHandle) {
    let mut physics = floor();
    let half = Vec3::new(8., 8., 20.);
    let body = free_box(&mut physics, half, mass, Vec3::new(40., 0., 20.));
    (physics, body)
}

fn place(physics: &Physics, body: RigidBodyHandle) -> Vec3 {
    physics.bodies[body].translation() / SCALE
}

fn standing_at(feet: Vec3) -> Player {
    Player::new(feet + Vec3::Z * 64.)
}

fn walk(yaw: f32) -> Input {
    Input {
        forward: 1.,
        yaw,
        slow: true,
        ..Input::default()
    }
}

#[test]
fn a_first_hit_lands_at_full_speed_and_the_player_keeps_up_with_what_it_moved() {
    let (mut physics, body) = tall_box(20.);
    let mut player = standing_at(Vec3::new(-20., 0., 0.03125));
    let mut fastest: f32 = 0.;
    let mut slowest = f32::MAX;
    for n in 0..120 {
        let before = player.feet.x;
        tick(&mut physics, &mut player, walk(0.));
        let speed = physics.bodies[body].linvel().x / SCALE;
        fastest = fastest.max(speed);
        if n > 60 {
            slowest = slowest.min((player.feet.x - before) / TICK);
        }
    }
    let x = physics.bodies[body].translation().x / SCALE;
    assert!(fastest > 80., "the hit gave the box {fastest} units/s");
    assert!(player.feet.x > 40., "the player got to {}", player.feet.x);
    assert!(x - player.feet.x > 23.5, "the box is inside the player");
    assert!(slowest >= 0., "the player went back at {slowest} units/s");
}

#[test]
fn a_shove_from_the_side_moves_a_player_who_touches_it() {
    // A 60 kg box slides into a player who stands still.
    let (mut physics, body) = tall_box(60.);
    let mut player = standing_at(Vec3::new(0., 0., 0.03125));
    for _ in 0..4 {
        tick(&mut physics, &mut player, Input::default());
    }
    assert_eq!(player.feet.truncate(), glam::Vec2::ZERO);
    physics.bodies[body].set_linvel(vector(Vec3::new(-250., 0., 0.)), true);
    for _ in 0..40 {
        tick(&mut physics, &mut player, Input::default());
    }
    assert!(player.feet.x < -4., "the player stayed at {}", player.feet);
    assert!(player.feet.z.abs() < 0.1, "{}", player.feet);
    let settled = player.feet;
    for _ in 0..40 {
        tick(&mut physics, &mut player, Input::default());
    }
    assert!(player.feet.distance(settled) < 1., "still sliding");
}

#[test]
fn a_box_against_a_wall_stops_the_player_without_filling_the_hull() {
    let (mut physics, body) = tall_box(20.);
    physics.colliders.insert(
        ColliderBuilder::cuboid(8. * SCALE, 200. * SCALE, 100. * SCALE)
            .translation(vector(Vec3::new(56.5, 0., 100.))),
    );
    physics.refresh_queries();
    let mut player = standing_at(Vec3::new(0., 0., 0.03125));
    let mut last = player.feet;
    for n in 0..200 {
        tick(&mut physics, &mut player, walk(0.));
        if n > 100 {
            assert!((player.feet.x - last.x).abs() < 0.2, "jitter at tick {n}");
        }
        last = player.feet;
    }
    let x = physics.bodies[body].translation().x / SCALE;
    assert!(x < 41., "the box went into the wall: {x}");
    assert!(
        physics
            .hull_contacts(player.feet, 72.)
            .iter()
            .all(|c| c.2 < 0.05),
        "{:?}",
        physics.hull_contacts(player.feet, 72.)
    );
}

#[test]
fn a_player_tips_a_seesaw_with_twice_their_weight() {
    // A plank over a ridge, 110 kg on its far end: 85 kg would not lift that, 170 kg do.
    let run = |standing: bool| {
        let mut physics = floor();
        physics.colliders.insert(
            ColliderBuilder::cuboid(4. * SCALE, 40. * SCALE, 10. * SCALE)
                .translation(vector(Vec3::Z * 10.)),
        );
        let half = Vec3::new(80., 24., 2.);
        let plank = free_box(&mut physics, half, 20., Vec3::new(0., 0., 22.5));
        let load = Vec3::new(64., 0., 41.);
        let load = free_box(&mut physics, Vec3::splat(16.), 110., load);
        let mut player = standing_at(Vec3::new(-60., 0., if standing { 44. } else { 400. }));
        for _ in 0..150 {
            if standing {
                tick(&mut physics, &mut player, Input::default());
            } else {
                physics.tick(TICK);
            }
        }
        (place(&physics, load).z, physics, plank, player)
    };
    let (alone, ..) = run(false);
    let (lifted, physics, plank, player) = run(true);
    assert!(
        lifted > alone + 10.,
        "the load went from {alone} to {lifted}"
    );
    let end = place(&physics, plank) - physics.bodies[plank].rotation() * Vec3::X * 60.;
    assert!(player.grounded);
    assert!(
        (player.feet.z - end.z).abs() < 8.,
        "{} over {end}",
        player.feet
    );
}

#[test]
fn a_light_box_does_not_sink_under_the_player() {
    let mut physics = floor();
    let half = Vec3::new(16., 16., 12.);
    let body = free_box(&mut physics, half, 3., Vec3::new(0., 0., 12.5));
    for _ in 0..60 {
        physics.tick(TICK);
    }
    let rest = place(&physics, body);
    let mut player = standing_at(rest + Vec3::Z * 12.5);
    let mut heights = Vec::new();
    for n in 0..200 {
        tick(&mut physics, &mut player, Input::default());
        if n > 60 {
            heights.push(player.feet.z);
        }
    }
    let now = place(&physics, body);
    assert!(now.distance(rest) < 0.35, "from {rest} to {now}");
    let (low, high) = heights
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), z| (l.min(*z), h.max(*z)));
    assert!(player.grounded && high - low < 0.05, "{low} to {high}");
}

#[test]
fn a_moving_box_carries_the_player_on_it() {
    // Shoved to 60 units/s each tick: by friction below the rideable mass, with the ground
    // above it.
    for mass in [60., 400.] {
        let mut physics = floor();
        let half = Vec3::new(40., 40., 16.);
        let body = free_box(&mut physics, half, mass, Vec3::new(0., 0., 16.5));
        let mut player = standing_at(Vec3::new(0., 0., 33.));
        for _ in 0..60 {
            tick(&mut physics, &mut player, Input::default());
        }
        let ahead = |physics: &Physics, player: &Player| player.feet.x - place(physics, body).x;
        let on = ahead(&physics, &player);
        for _ in 0..100 {
            let up = physics.bodies[body].linvel().z;
            physics.bodies[body].set_linvel(Vec3::new(60. * SCALE, 0., up), true);
            tick(&mut physics, &mut player, Input::default());
        }
        let slid = ahead(&physics, &player) - on;
        assert!(place(&physics, body).x > 30.);
        assert!(player.grounded, "{mass} kg: {}", player.feet);
        assert!(slid.abs() < 12., "{mass} kg: the player slid {slid}");
    }
}

#[test]
fn who_lands_on_a_crate_as_a_wall_stops_him_stays_there() {
    // The shadow used to fly on into the wall, which then threw the player back at 120 units/s.
    let mut physics = floor();
    let crate_at = Vec3::new(110., 0., 20.1);
    let body = free_box(&mut physics, Vec3::splat(20.), 30., crate_at);
    physics.colliders.insert(
        ColliderBuilder::cuboid(8. * SCALE, 200. * SCALE, 200. * SCALE)
            .translation(vector(Vec3::new(148., 0., 200.))),
    );
    physics.refresh_queries();
    let mut player = standing_at(Vec3::new(104.8, 0., 49.));
    player.crouched = true;
    player.velocity = Vec3::new(225., 0., -70.);
    for n in 0..60 {
        let input = Input {
            crouch: true,
            ..Input::default()
        };
        tick(&mut physics, &mut player, input);
        if n > 6 {
            assert!((player.feet.x - 124.).abs() < 0.3, "{n}: {}", player.feet);
            assert!((player.feet.z - 40.).abs() < 1., "{n}: {}", player.feet);
        }
    }
    let moved = place(&physics, body).distance(crate_at);
    assert!(moved < 1., "the crate went {moved}");
}

#[test]
fn a_landing_gives_a_crate_on_the_floor_the_whole_blow() {
    // The floor under the crate stops both within a few steps; the damage goes by the first.
    for lift in 0..8 {
        let mut physics = floor();
        free_box(&mut physics, Vec3::splat(20.), 25., Vec3::Z * 20.2);
        let mut player = standing_at(Vec3::Z * (200. + lift as f32));
        let mut hit = None;
        for _ in 0..80 {
            tick(&mut physics, &mut player, Input::default());
            let landing = |event: &&crate::physics::PhysicsCollision| event.masses[1] == 85.;
            hit = hit.or_else(|| physics.resolved_collisions.iter().find(landing).cloned());
        }
        let hit = hit.expect("no impact");
        let met = -hit.pre_velocities[1].z;
        let (crate_got, player_lost) = (-hit.post_velocities[0].z, met + hit.post_velocities[1].z);
        // Falling 160 units (from 200, the crate is 40 high) gives 438 units/s.
        assert!((430. ..470.).contains(&met), "{lift}: met at {met}");
        let share = |given: f32| given / (met + 9.);
        assert!(
            (share(crate_got) - 85. / 110.).abs() < 0.05,
            "{lift}: {hit:?}"
        );
        assert!(
            (share(player_lost) - 25. / 110.).abs() < 0.05,
            "{lift}: {hit:?}"
        );
    }
}

/// d1_trainstation_06's yard: three plastic crates lie on the ballast. Stepping down from them flung
/// the player over the roofs while his shadow was driven down after his feet, into the crate.
#[test]
fn who_steps_down_from_a_light_crate_stays_on_the_ground() {
    for mass in [3., 12., 40.] {
        let mut physics = floor();
        let half = Vec3::new(16., 12., 7.5);
        let crate_ = free_box(&mut physics, half, mass, Vec3::Z * 7.5);
        let mut player = standing_at(Vec3::new(-60., 0., 0.));
        let (mut highest, mut on_top) = (0f32, false);
        for _ in 0..90 {
            tick(&mut physics, &mut player, walk(0.));
            highest = highest.max(player.feet.z);
            on_top |= player.feet.z > 14.;
        }
        assert!(on_top, "{mass} kg");
        assert!(highest < 17., "{mass} kg: {highest}");
        assert!(
            player.grounded && player.feet.z < 0.1,
            "{mass} kg: {}",
            player.feet
        );
        assert!(player.feet.x > 100., "{mass} kg: {}", player.feet);
        assert!(place(&physics, crate_).z < 9., "{mass} kg");
    }
}

#[test]
fn a_player_at_rest_on_a_crate_stays_there() {
    for mass in [5., 30., 120., 400.] {
        let mut physics = floor();
        let body = free_box(&mut physics, Vec3::splat(20.), mass, Vec3::Z * 20.5);
        let mut player = standing_at(Vec3::Z * 41.);
        for _ in 0..300 {
            tick(&mut physics, &mut player, Input::default());
        }
        let shadow = physics.player_shadow_center().unwrap();
        for (what, at) in [
            ("player", player.feet),
            ("shadow", shadow),
            ("crate", place(&physics, body)),
        ] {
            assert!(
                at.truncate().length() < 0.3,
                "{mass} kg: the {what} is at {at}"
            );
        }
    }
}

#[test]
#[ignore = "tmp"]
fn tmp_scene() {
    let map = std::env::var("S77_MAP").unwrap();
    let scripts = std::env::var("S77_SCENES").unwrap();
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let data = std::fs::read(game.join(format!("hl2/maps/{map}.bsp"))).unwrap();
    let mut world = source_assets::bsp::Bsp::parse(&data)
        .unwrap()
        .world(&map)
        .unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    for scene in scripts.split(' ') {
        let text = std::fs::read_to_string(format!("../../test-inputs/{scene}.json")).unwrap();
        let steps: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
        let num =
            |s: &serde_json::Value, k: &str| s.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
        let mut physics = Physics::new(&world);
        let eye = steps[0]["eye"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect::<Vec<_>>();
        let mut player = Player::new(Vec3::new(eye[0], eye[1], eye[2]));
        let (mut yaw, mut input, mut next) = (0., Input::default(), 0);
        let (mut stuck, mut total) = (0, 0);
        let last = steps.last().unwrap()["tick"].as_u64().unwrap();
        for n in 1..=last {
            let mut label = None;
            while next < steps.len() && steps[next]["tick"].as_u64().unwrap() == n {
                let s = &steps[next];
                yaw = num(s, "yaw").map_or(yaw, f32::to_radians);
                input = Input {
                    forward: num(s, "forward").unwrap_or(0.),
                    side: num(s, "side").unwrap_or(0.),
                    yaw,
                    slow: true,
                    ..Input::default()
                };
                label = s["label"].as_str();
                next += 1;
            }
            tick(&mut physics, &mut player, input);
            stuck += player.stuck as u32;
            total += player.stuck as u32;
            println!(
                "TCK {n} {:.2} {} {} {:.2}",
                player.feet,
                player.grounded,
                player.stuck,
                physics
                    .entity_pose(std::env::var("S77_BOX").map_or(710, |v| v.parse().unwrap()))
                    .map_or(Vec3::ZERO, |p| p.0)
            );
            for e in &physics.resolved_collisions {
                for side in 0..2 {
                    let Some(id) = e.entities[side] else { continue };
                    let class = world.entities[id].class().to_string();
                    if e.masses[side] <= 0. {
                        continue;
                    }
                    let imp = |s: usize| crate::impact_damage::Impactor {
                        mass: e.masses[s],
                        pre: e.pre_velocities[s],
                        post: e.post_velocities[s],
                        angular: None,
                    };
                    let d = crate::impact_damage::prop_damage(
                        crate::impact_damage::table_named(None),
                        e.masses[side],
                        0.1,
                        imp(side),
                        imp(1 - side),
                    );
                    if e.speed > 30. {
                        println!("HIT {scene} {n} {id} {class} m {:.1}/{:.1} speed {:.0} own {:.0}>{:.0} other {:.0}>{:.0} damage {d:.1}", e.masses[side], e.masses[1 - side], e.speed, e.pre_velocities[side].length(), e.post_velocities[side].length(), e.pre_velocities[1 - side].length(), e.post_velocities[1 - side].length());
                    }
                }
            }
            if let Some(l) = label {
                println!(
                    "SCN {scene} {l:10} feet {:.2} v {:.0} g {} stuck {stuck} box {:.2}",
                    player.feet,
                    player.velocity,
                    player.grounded,
                    physics
                        .entity_pose(std::env::var("S77_BOX").map_or(710, |v| v.parse().unwrap()))
                        .map_or(Vec3::ZERO, |p| p.0)
                );
                stuck = 0;
            }
        }
        println!("SCN {scene} total stuck {total}");
    }
}

/// A platform moved like a lift or train, its top at height 0.
fn platform(physics: &mut Physics, speed: Vec3) -> RigidBodyHandle {
    let body = physics.bodies.insert(
        RigidBodyBuilder::kinematic_velocity_based()
            .translation(vector(Vec3::Z * -8.))
            .linvel(vector(speed)),
    );
    let top = ColliderBuilder::cuboid(400. * SCALE, 400. * SCALE, 8. * SCALE).friction(0.8);
    physics
        .colliders
        .insert_with_parent(top, body, &mut physics.bodies);
    physics.refresh_queries();
    body
}

#[test]
fn a_lift_raises_a_player_who_stands_on_a_crate() {
    let mut physics = Physics::new(&modkit_core::World::default());
    let lift = platform(&mut physics, Vec3::ZERO);
    let crate_ = free_box(&mut physics, Vec3::splat(20.), 30., Vec3::Z * 20.5);
    let mut player = standing_at(Vec3::Z * 41.);
    for _ in 0..60 {
        tick(&mut physics, &mut player, Input::default());
    }
    let above = |physics: &Physics, player: &Player| player.feet.z - place(physics, crate_).z;
    let rest = above(&physics, &player);
    physics.bodies[lift].set_linvel(vector(Vec3::Z * 80.), true);
    for n in 0..150 {
        tick(&mut physics, &mut player, Input::default());
        let off = above(&physics, &player) - rest;
        assert!(off.abs() < 0.2 && !player.stuck, "tick {n}: {off}");
    }
    assert!(player.feet.z > 200., "{}", player.feet);
    for at in [player.feet, place(&physics, crate_)] {
        assert!(at.truncate().length() < 1., "slid to {at}");
    }
}

#[test]
fn a_shadow_rides_along_and_a_flying_player_has_none() {
    let (mut physics, _) = tall_box(20.);
    let mut player = standing_at(Vec3::new(-200., 0., 0.03125));
    tick(&mut physics, &mut player, Input::default());
    let before = physics.player_shadow_center().unwrap();
    physics.carry_player_shadow(Vec3::new(0., 3., 6.));
    let carried = physics.player_shadow_center().unwrap() - before;
    assert!(
        carried.abs_diff_eq(Vec3::new(0., 3., 6.), 1e-3),
        "{carried}"
    );
    physics.remove_player_shadow();
    assert_eq!(physics.player_shadow_center(), None);
}

#[test]
fn planes_clip_like_the_retail_controller() {
    let planes = |normals: &[Vec3], limit| Planes {
        normals: normals.to_vec(),
        limit,
    };
    let v = Vec3::new(100., 60., 0.);
    assert_eq!(planes(&[], 50.).clip(v), v);
    assert_eq!(planes(&[Vec3::X], 50.).clip(v), Vec3::new(50., 60., 0.));
    assert_eq!(planes(&[-Vec3::X], 50.).clip(v), v);
    // Two planes: only along their crease (up and down here).
    assert_eq!(planes(&[Vec3::X, Vec3::Y], 50.).clip(v), Vec3::ZERO);
    let three = [Vec3::X, Vec3::Y, -Vec3::X];
    assert_eq!(planes(&three, 50.).clip(v), Vec3::ZERO);
    assert_eq!(planes(&three[..1], 0.).clip(v), Vec3::new(0., 60., 0.));
}

#[test]
fn the_controller_corrects_only_along_the_wish() {
    let north = Vec3::new(0., 150., 0.);
    // From rest: up to the wish forward, nothing sideways; the height follows the player.
    let v = controlled(Vec3::ZERO, Vec3::new(-80., 400., 5.), north, 0.);
    assert_eq!(v, Vec3::new(0., 150., 5.));
    // A shadow pushed sideways keeps that speed.
    let v = controlled(Vec3::new(40., 0., 0.), Vec3::new(0., 100., 0.), north, 0.);
    assert_eq!(v, Vec3::new(40., 100., 0.));
    let v = controlled(Vec3::new(40., 0., 0.), Vec3::ZERO, Vec3::ZERO, 3.);
    assert_eq!(v, Vec3::new(37., 0., 0.));
    // At one meter per second along the wish nothing is corrected (retail's quirk).
    let v = controlled(Vec3::new(0., 39.37, 0.), Vec3::new(0., 150., 0.), north, 0.);
    assert!((v.y - 39.37).abs() < 0.01, "{v}");
}

/// A player who stands still and a prop of the installed game that far ahead of them, on a
/// flat floor.
fn owned_prop(model: &str, ahead: f32) -> (Physics, RigidBodyHandle, Player) {
    let vfs = source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
    let mut world = modkit_core::World::default();
    source_assets::models::append_model_physics(&mut world, &vfs, model).unwrap();
    let mut physics = floor();
    let body = physics.add_prop_body(
        &world,
        &format!("{model}#0"),
        Vec3::splat(20.),
        Vec3::new(ahead, 0., if model.contains("crate") { 20.5 } else { 0.5 }),
        Quat::IDENTITY,
        Vec3::ZERO,
        Vec3::ZERO,
    );
    physics.refresh_queries();
    let mut player = standing_at(Vec3::new(0., 0., 0.03125));
    for _ in 0..60 {
        tick(&mut physics, &mut player, Input::default());
    }
    (physics, body, player)
}

/// Walks into that prop at 150 units/s and compares its way with the native one (seconds
/// after the first step -> units ahead of the start, point_proximity_sensors on a
/// prop_physics_create in d1_trainstation_02's plaza): the most they are apart.
fn owned_push(model: &str, ahead: f32, native: &[(f32, f32)]) -> f32 {
    let (mut physics, body, mut player) = owned_prop(model, ahead);
    let (mut n, mut off) = (0, 0_f32);
    for (at, x) in native {
        while (n as f32 + 0.5) * TICK < *at {
            tick(&mut physics, &mut player, walk(0.));
            n += 1;
        }
        let own = place(&physics, body).x;
        println!(
            "{model} {at:4.2} s: native {x:6.1}, own {own:6.1}, the player at {:6.1}",
            player.feet.x
        );
        off = off.max((own - x).abs());
    }
    off
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_props_move_ahead_of_the_player_as_natively() {
    // A barrel is shoved on at 60 units/s for a second and a half, then goes along at 38.
    let native = [
        (0.73, 116.5),
        (0.96, 132.5),
        (1.2, 149.5),
        (1.56, 170.7),
        (1.92, 191.8),
        (2.4, 210.5),
        (3., 234.),
        (3.6, 257.4),
        (4.08, 276.4),
    ];
    // Ours falls behind from the second second on, by 20 units (open, docs/retail-differences.md).
    assert!(owned_push("models/props_c17/oildrum001.mdl", 110.3, &native) < 25.);
    // The native crate turned on its way and lost time there.
    let native = [
        (0.36, 77.6),
        (0.48, 85.1),
        (0.6, 92.9),
        (0.96, 106.),
        (1.44, 118.9),
        (2.16, 134.8),
        (3., 166.7),
        (4.08, 207.8),
    ];
    assert!(owned_push("models/props_junk/wood_crate001a.mdl", 75.77, &native) < 15.);
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_crate_at_a_wall_stops_the_player_where_it_does_natively() {
    let (mut physics, body, mut player) = owned_prop("models/props_junk/wood_crate001a.mdl", 75.8);
    physics.colliders.insert(
        ColliderBuilder::cuboid(8. * SCALE, 200. * SCALE, 100. * SCALE)
            .translation(vector(Vec3::new(172., 0., 100.))),
    );
    for _ in 0..340 {
        tick(&mut physics, &mut player, walk(0.));
    }
    let (own, behind) = (place(&physics, body).x, player.feet.x);
    println!("native 143.6 and 107.7, own {own:.1} and {behind:.1}");
    assert!((own - 143.6).abs() < 1. && (behind - 107.7).abs() < 1.);
}

/// A map of the installed game with its props.
fn owned_map(name: &str) -> modkit_core::World {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
    let mut world = bsp.world(name).unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    world
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_box_at_a_wall_stays_whole_and_stops_the_player_as_natively() {
    // Native per-tick positions (point_proximity_sensors): the box is walked to the wall and
    // stays there, unbroken, however long the player walks on.
    let (native_player, native_box) = (Vec3::new(-3357.3, -2575.2, 64.), -2607.4);
    let world = owned_map("d1_trainstation_02");
    let start = Vec3::new(-3356.25, -2596.04, 76.4253);
    let is_box = |e: &modkit_core::Entity| {
        e.origin().distance(start) < 1. && e.get("model").is_some_and(|m| m.contains("cardboard"))
    };
    let id = world.entities.iter().position(is_box).unwrap();
    let mut physics = Physics::new(&world);
    let mut player = standing_at(Vec3::new(-3356., -2520., 64.03125));
    let south = Input {
        yaw: -std::f32::consts::FRAC_PI_2,
        ..walk(0.)
    };
    for n in 0..200 {
        tick(&mut physics, &mut player, south);
        assert!(!player.stuck, "stuck at tick {n}");
        let events = physics.resolved_collisions.iter();
        for e in events.filter(|e| e.entities.contains(&Some(id))) {
            let side = usize::from(e.entities[0] != Some(id));
            let speed = e.post_velocities[side].length();
            assert!(speed < 200., "an impact gives the box {speed} units/s");
        }
    }
    let at = physics.entity_pose(id).unwrap().0;
    assert!(player.feet.distance(native_player) < 1., "{}", player.feet);
    assert!((at.y - native_box).abs() < 1., "the box is at {at}");
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_turnstile_lets_the_player_through_as_natively() {
    // Native per-tick positions of the walk north from (-4118, -1580) at 150 units/s
    // (point_proximity_sensors on the player): seconds after the first step -> y.
    let native = [
        (0.72, -1478.5),
        (0.90, -1460.9),
        (1.08, -1441.7),
        (1.26, -1416.3),
        (1.44, -1387.1),
        (1.62, -1360.1),
        (1.98, -1307.2),
    ];
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join("hl2/maps/d1_trainstation_01.bsp")).unwrap();
    let world = source_assets::bsp::Bsp::parse(&data)
        .unwrap()
        .world("d1_trainstation_01")
        .unwrap();
    let mut physics = Physics::new(&world);
    let mut player = standing_at(Vec3::new(-4118., -1580., -31.96875));
    for _ in 0..50 {
        tick(&mut physics, &mut player, Input::default());
    }
    let mut off: f32 = 0.;
    for n in 1..=140 {
        tick(&mut physics, &mut player, walk(std::f32::consts::FRAC_PI_2));
        let t = n as f32 * TICK;
        for (_, y) in native.iter().filter(|(at, _)| (at - t).abs() < TICK * 0.5) {
            off = off.max((y - player.feet.y).abs() / 150.);
        }
    }
    // The native start is known to a tick or so.
    assert!(off < 0.05, "{off} s away from native");
}

#[test]
fn external_teleport_off_a_prop_is_not_pulled_back_by_stale_shadow() {
    let mut physics = floor();
    let _box = free_box(
        &mut physics,
        Vec3::new(24., 24., 16.),
        40.,
        Vec3::new(0., 0., 16.),
    );
    let mut player = standing_at(Vec3::new(0., 0., 34.));
    for _ in 0..20 {
        tick(&mut physics, &mut player, Input::default());
    }
    assert!(player.grounded, "player should settle on top of the box");
    let destination = Vec3::new(400., -300., 2.);
    player = standing_at(destination);
    tick(&mut physics, &mut player, Input::default());
    assert!(
        player.feet.truncate().distance(destination.truncate()) < 2.,
        "stale shadow pulled teleported player back to {}",
        player.feet
    );
}

/// Two planks that may not move bridge the gap between d1_trainstation_04's roofs. By their
/// pictures' triangles they held the player where he stepped onto them.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_planks_carry_the_player_over_the_street() {
    let mut physics = Physics::new(&owned_map("d1_trainstation_04"));
    let mut player = standing_at(Vec3::new(-5224., -4200., 545.));
    let south = Input {
        yaw: -std::f32::consts::FRAC_PI_2,
        ..walk(0.)
    };
    for n in 0..110 {
        tick(&mut physics, &mut player, south);
        assert!(!player.stuck, "stuck at tick {n}");
    }
    let feet = player.feet;
    assert!(feet.y < -4400. && feet.z > 505., "{feet}");
}
