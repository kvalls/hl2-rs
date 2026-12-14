//! Canals 01 in the regular fixed-step loop, including buoyancy and the player's shadow.
use super::{Input, Player, Simulation};
use glam::{Vec2, Vec3};

fn board_canal_prop(
    sim: &mut Simulation,
    game: &mut crate::gameplay::Gameplay,
    (x, y, yaw, stop, model, expect_sink): (f32, f32, f32, i32, &str, bool),
) {
    let target_xy = Vec2::new(x, y);
    let prop_pos = |physics: &hl2_simulation::physics::Physics, id: usize| {
        physics
            .dynamic
            .get(&id)
            .and_then(|h| physics.body_state(*h))
            .map(|s| s.position)
    };
    let start_prop_z = game
        .world
        .entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.get("model").is_some_and(|name| name.ends_with(model)))
        .filter_map(|(id, _)| prop_pos(&sim.physics, id).map(|o| (id, o)))
        .min_by(|a, b| {
            a.1.truncate()
                .distance_squared(target_xy)
                .total_cmp(&b.1.truncate().distance_squared(target_xy))
        })
        .map(|(id, o)| (id, o.z));
    sim.eye = Vec3::new(x, y, -85.);
    sim.player = Player::new(sim.eye);
    sim.yaw = yaw.to_radians();
    assert_eq!(game.scene.trains.water_level(&sim.player), 2);
    let mut supported = 0;
    let mut sunk_under_weight = false;
    for i in 0..150 {
        sim.input = Input {
            yaw: sim.yaw,
            forward: f32::from(i < stop),
            jump: (55..110).contains(&i),
            ..Default::default()
        };
        sim.step(Some(game), None);
        let p = &sim.player;
        if i >= 80
            && p.grounded
            && !p.stuck
            && (expect_sink || p.feet.z > -96.)
            && let Some((hit_id, _, _, _)) = sim
                .physics
                .hull_contacts(p.feet - Vec3::Z * 2., 2.)
                .into_iter()
                .find(|(id, movable, _, _)| {
                    *movable
                        && id
                            .and_then(|id| game.world.entities.get(id))
                            .and_then(|e| e.get("model"))
                            .is_some_and(|name| name.ends_with(model))
                })
        {
            supported += 1;
            if let (Some(id), Some((_, z0))) = (hit_id, start_prop_z)
                && prop_pos(&sim.physics, id).is_some_and(|o| o.z < z0 - 8.)
            {
                sunk_under_weight = true;
            }
        }
    }
    println!(
        "{model} supported ticks {supported}, feet {}, sunk_under_weight={sunk_under_weight}",
        sim.player.feet
    );
    assert!(supported >= 5, "{model} {:?}", sim.player);
    if expect_sink {
        assert!(
            sunk_under_weight,
            "{model} should visibly sink under player weight"
        );
    }
}

fn load_canals_01_sim(eye: Vec3) -> (crate::assets::LoadedMap, Simulation) {
    let root = source_assets::install::discover().unwrap();
    let mut map = crate::assets::load(&root, "hl2", "d1_canals_01").unwrap();
    let mut sim = Simulation::new(&Default::default(), eye, 0., 0., true, vec![]);
    sim.physics = map.physics.take().unwrap();
    sim.focused = true;
    sim.transition = false;
    (map, sim)
}

fn init_suit_flashlight(game: &mut crate::gameplay::Gameplay) {
    game.inventory.suit = true;
    game.scene.flashlight = Default::default();
    game.scene.flashlight.step(
        true,
        0,
        true,
        None,
        hl2_simulation::flashlight::Context {
            suit: true,
            now: game.scene.time,
            ..Default::default()
        },
    );
}

#[test]
#[ignore = "requires installed Canals 01"]
fn canals_swim() {
    let (mut map, mut sim) = load_canals_01_sim(Vec3::new(650., 0., -50.));
    let game = &mut map.gameplay;
    for _ in 0..109 {
        sim.step(Some(game), None);
    }
    sim.set_fly(false);
    for case in [
        (870., -272., 180_f32, 100, "wood_pallet001a.mdl", true),
        (608., -436., 0., 125, "wood_crate001a.mdl", true),
        (655., 200., 0., 100, "boat001b.mdl", false),
    ] {
        board_canal_prop(&mut sim, game, case);
    }

    // Sink, push off the bottom and then release Jump under the concrete overhang.
    sim.eye = Vec3::new(610., 90., -178.);
    sim.player = Player::new(sim.eye);
    sim.yaw = 0.;
    for i in 0..150 {
        sim.input = Input {
            forward: f32::from((55..100).contains(&i)),
            jump: (55..110).contains(&i),
            ..Default::default()
        };
        sim.step(Some(game), None);
        assert!(!sim.player.stuck);
        if i == 45 {
            assert!(
                sim.player.grounded && sim.player.feet.z < -255.,
                "i=45 player={:?}",
                sim.player
            );
        }
        if i == 95 {
            assert!(sim.player.feet.x > 640. && sim.player.feet.z > -230.);
        }
    }
    assert!(sim.player.feet.z < -245.);
}

#[test]
fn suit_sprint_allowed_in_shallow_and_waist_water_but_not_underwater() {
    let mut game = crate::gameplay::Gameplay::synthetic(Default::default());
    game.inventory.suit = true;
    let player = Player::new(Vec3::Z * 64.);
    for (level, expected_sprint) in [(0, true), (1, true), (2, true), (3, false)] {
        game.scene.time += 1.;
        init_suit_flashlight(&mut game);
        let mut input = Input {
            sprint: true,
            ..Default::default()
        };
        game.suit_movement(&player, &mut input, level, false);
        assert_eq!(input.sprint, expected_sprint, "water_level={level}");
    }
}

#[test]
#[ignore = "requires installed Canals 01"]
fn player_falling_into_canals_water_creates_splash_and_sound() {
    let (mut map, mut sim) = load_canals_01_sim(Vec3::new(650., 0., 120.));
    let game = &mut map.gameplay;
    sim.step(Some(game), None);
    sim.set_fly(false);
    // Clear initial spawn splashes so we only observe the player fall splash.
    game.scene.env_splashes.splashes.clear();
    let mut saw_player_splash = false;
    for _ in 0..80 {
        game.scene.sounds.clear();
        sim.step(Some(game), None);
        if game
            .scene
            .env_splashes
            .splashes
            .iter()
            .any(|s| !s.ripple_only && s.position.truncate().distance(Vec2::new(650., 0.)) < 16.)
            && game
                .scene
                .sounds
                .iter()
                .any(|s| s.name == hl2_simulation::water_splash::SOUND)
        {
            saw_player_splash = true;
            break;
        }
    }
    assert!(
        saw_player_splash,
        "expected non-ripple player splash at waterline, splashes: {:?}, player: {:?}",
        game.scene.env_splashes.splashes, sim.player
    );
}

fn assert_shallow_walk(
    sim: &mut Simulation,
    game: &mut crate::gameplay::Gameplay,
    (start_eye, yaw_deg, ticks, sprint, expect_min_speed, expect_min_dist, desc): (
        Vec3,
        f32,
        usize,
        bool,
        f32,
        f32,
        &str,
    ),
) {
    sim.eye = start_eye;
    sim.player = Player::new(sim.eye);
    sim.yaw = yaw_deg.to_radians();
    sim.pitch = 0.;
    for _ in 0..40 {
        sim.input = Input::default();
        sim.step(Some(game), None);
    }
    let start = sim.player.feet;
    let mut saw_shallow = false;
    let mut min_speed = f32::INFINITY;
    for tick in 0..ticks {
        sim.input = Input {
            yaw: sim.yaw,
            forward: 1.,
            sprint,
            ..Default::default()
        };
        sim.step(Some(game), None);
        let level = game.scene.trains.water_level(&sim.player);
        if level == 1 {
            saw_shallow = true;
        }
        assert!(
            !sim.player.stuck,
            "{desc} stuck tick={tick} feet={:?} level={level}",
            sim.player.feet
        );
        if tick >= 20 {
            min_speed = min_speed.min(sim.player.velocity.truncate().length());
        }
    }
    let dist = sim.player.feet.truncate().distance(start.truncate());
    assert!(saw_shallow, "{desc} never hit water_level == 1");
    assert!(
        min_speed >= expect_min_speed && dist >= expect_min_dist,
        "{desc} stalled: min_speed={min_speed} dist={dist}"
    );
}

fn assert_bottom_walk(sim: &mut Simulation, game: &mut crate::gameplay::Gameplay, pitch_deg: f32) {
    sim.eye = Vec3::new(610., 90., -178.);
    sim.player = Player::new(sim.eye);
    sim.yaw = 0.;
    sim.pitch = pitch_deg.to_radians();
    for _ in 0..45 {
        sim.input = Input::default();
        sim.step(Some(game), None);
    }
    assert_eq!(game.scene.trains.water_level(&sim.player), 3);
    let start_x = sim.player.feet.x;
    let mut min_speed = f32::INFINITY;
    for tick in 0..80 {
        sim.input = Input {
            yaw: sim.yaw,
            forward: 1.,
            ..Default::default()
        };
        sim.step(Some(game), None);
        assert!(
            !sim.player.stuck,
            "bottom stuck pitch={pitch_deg} tick={tick}"
        );
        if tick >= 25 {
            min_speed = min_speed.min(sim.player.velocity.truncate().length());
        }
    }
    let traveled = sim.player.feet.x - start_x;
    assert!(
        min_speed > 110. && traveled > 100.,
        "bottom walk stalled: pitch={pitch_deg} min_speed={min_speed} traveled={traveled}"
    );
    // Jumping off the bottom lifts off cleanly without sticking to the bed.
    let z_before_jump = sim.player.feet.z;
    for _ in 0..8 {
        sim.input = Input {
            yaw: sim.yaw,
            forward: 1.,
            jump: true,
            ..Default::default()
        };
        sim.step(Some(game), None);
    }
    assert!(
        !sim.player.grounded && sim.player.feet.z > z_before_jump + 4.,
        "failed to swim up off canal bottom: {z_before_jump} -> {}",
        sim.player.feet.z
    );
}

#[test]
#[ignore = "requires installed Canals 01"]
fn canals_shallow_and_bottom_walking_has_no_stalls_or_hitches() {
    let (mut map, mut sim) = load_canals_01_sim(Vec3::new(650., 0., -50.));
    let game = &mut map.gameplay;
    sim.set_fly(false);

    // 1. Deep underwater canal bed walking (level 3) at level, -15 deg, and +5 deg pitch.
    for pitch_deg in [0_f32, -15_f32, 5_f32] {
        assert_bottom_walk(&mut sim, game, pitch_deg);
    }

    // 2. Shallow water walking in d1_canals_01 along the east bank (850, 100, -114.35)
    //    (level == 1 wading back and forth, Suit sprinting, plus descending across level 1 -> 2).
    init_suit_flashlight(game);
    for case in [
        (
            Vec3::new(850., 100., -50.),
            90_f32,
            80,
            false,
            145.,
            140.,
            "shallow_along_bank_north",
        ),
        (
            Vec3::new(850., 100., -50.),
            90_f32,
            60,
            true,
            245.,
            180.,
            "shallow_along_bank_sprint",
        ),
        (
            Vec3::new(850., 260., -50.),
            -90_f32,
            70,
            false,
            110.,
            120.,
            "shallow_along_bank_south",
        ),
        (
            Vec3::new(855., 100., -50.),
            180_f32,
            35,
            false,
            115.,
            65.,
            "descend_bank_shallow_to_waist",
        ),
    ] {
        assert_shallow_walk(&mut sim, game, case);
    }
}
