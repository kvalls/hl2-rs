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

#[test]
#[ignore = "requires installed Canals 01"]
fn canals_swim() {
    let root = source_assets::install::discover().unwrap();
    let mut map = crate::assets::load(&root, "hl2", "d1_canals_01").unwrap();
    let game = &mut map.gameplay;
    let mut sim = Simulation::new(
        &Default::default(),
        Vec3::new(650., 0., -50.),
        0.,
        0.,
        true,
        vec![],
    );
    sim.physics = map.physics.take().unwrap();
    sim.focused = true;
    sim.transition = false;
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
            assert!(sim.player.grounded && sim.player.feet.z < -255.);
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
        game.scene.flashlight = Default::default();
        game.scene.time += 1.;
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
    let root = source_assets::install::discover().unwrap();
    let mut map = crate::assets::load(&root, "hl2", "d1_canals_01").unwrap();
    let game = &mut map.gameplay;
    let mut sim = Simulation::new(
        &Default::default(),
        Vec3::new(650., 0., 120.),
        0.,
        0.,
        true,
        vec![],
    );
    sim.physics = map.physics.take().unwrap();
    sim.focused = true;
    sim.transition = false;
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
