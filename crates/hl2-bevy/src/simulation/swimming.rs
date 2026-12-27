//! Canals 01 in the regular fixed-step loop, including buoyancy and the player's shadow.
use super::{Input, Player, Simulation};
use glam::{Vec2, Vec3};

/// How deep the player is where he was just put.
fn depth(sim: &mut Simulation) -> u8 {
    let mut there = sim.player.clone();
    there.step(Input::default(), &sim.physics, super::TICK);
    sim.player.water = there.water;
    there.water
}

fn board_canal_prop(
    sim: &mut Simulation,
    game: &mut crate::gameplay::Gameplay,
    (x, y, run_up, stop, model, expect_sink): (f32, f32, f32, i32, &str, bool),
) {
    let target_xy = Vec2::new(x, y);
    let prop_pos = |physics: &hl2_simulation::physics::Physics, id: usize| {
        physics
            .dynamic
            .get(&id)
            .and_then(|h| physics.body_state(*h))
            .map(|s| s.position)
    };
    // The prop nearest (x, y), from `run_up` away along x: it drifts while it bobs.
    let start_prop = game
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
        .map(|(_, o)| o)
        .expect("the prop");
    let yaw = if run_up > 0. { 180_f32 } else { 0. };
    // Without a run-up the player drops onto it.
    let eye_z = if run_up == 0. {
        start_prop.z + 94.
    } else {
        -85.
    };
    sim.eye = Vec3::new(start_prop.x + run_up, start_prop.y, eye_z);
    sim.player = Player::new(sim.eye);
    sim.yaw = yaw.to_radians();
    let level = if run_up == 0. { 0 } else { 2 };
    assert_eq!(depth(sim), level);
    let mut supported = 0;
    let mut sunk_under_weight = false;
    let mut lowest = f32::INFINITY;
    for i in 0..150 {
        sim.input = Input {
            yaw: sim.yaw,
            forward: f32::from(i < stop),
            jump: (55..110).contains(&i),
            ..Default::default()
        };
        sim.step(Some(game), None);
        let p = &sim.player;
        if (run_up == 0. || i >= 70)
            && p.grounded
            && !p.stuck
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
            let under = hit_id.and_then(|id| prop_pos(&sim.physics, id));
            lowest = lowest.min(under.map_or(lowest, |at| at.z));
            if let Some(id) = hit_id
                && prop_pos(&sim.physics, id).is_some_and(|o| o.z < start_prop.z - 8.)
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
    } else {
        assert!(
            supported > 60 && lowest > -135.,
            "{model} should stay afloat under the player: {lowest}, {:?}",
            sim.player
        );
    }
}

/// The canal's props spawn 50 units above the water and bob for a while.
fn settle(sim: &mut Simulation, game: &mut crate::gameplay::Gameplay) {
    for _ in 0..1500 {
        sim.step(Some(game), None);
    }
}

fn load_canals_01_sim(eye: Vec3) -> (crate::assets::LoadedMap, Simulation) {
    let root = source_assets::install::discover().unwrap();
    let mut map = crate::assets::load(&root, "hl2", "d1_canals_01").unwrap();
    map.gameplay.scene.commentary.enabled = false;
    let mut sim = Simulation::new(&Default::default(), eye, 0., 0., true, vec![]);
    sim.physics = map.physics.take().unwrap();
    sim.transition = false;
    (map, sim)
}

fn init_suit_flashlight(game: &mut crate::gameplay::Gameplay) {
    game.inventory.suit = true;
    game.scene.flashlight = Default::default();
    game.scene.flashlight.step(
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
    // Before the boat drifts under the overhang.
    let boat = (788., 200., 0., 0, "boat001b.mdl", false);
    board_canal_prop(&mut sim, game, boat);
    settle(&mut sim, game);
    for case in [
        (768., -272., 102_f32, 100, "wood_pallet001a.mdl", true),
        (708., -436., 0., 0, "wood_crate001a.mdl", true),
    ] {
        board_canal_prop(&mut sim, game, case);
    }

    // Sink, push off the bottom and then release Jump under the concrete overhang: he drifts on
    // under it, and sinks once slower than that pulls.
    sim.eye = Vec3::new(610., 90., -178.);
    sim.player = Player::new(sim.eye);
    sim.yaw = 0.;
    for i in 0..260 {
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
            assert!(sim.player.feet.x > 635. && sim.player.feet.z > -230.);
        }
    }
    assert!(sim.player.feet.z < -245.);
}

#[test]
fn suit_sprint_allowed_in_shallow_and_waist_water_but_not_underwater() {
    let mut game = crate::gameplay::Gameplay::synthetic(Default::default());
    game.inventory.suit = true;
    let mut player = Player::new(Vec3::Z * 64.);
    let physics = hl2_simulation::physics::Physics::default();
    for (level, expected_sprint) in [(0, true), (1, true), (2, true), (3, false)] {
        game.scene.time += 1.;
        init_suit_flashlight(&mut game);
        // He lets go of the key first: the depth only keeps a sprint from starting.
        game.before_move(Input::default(), &player, &physics, true);
        let input = Input {
            sprint: true,
            ..Default::default()
        };
        player.water = level;
        let input = game.before_move(input, &player, &physics, true);
        assert_eq!(input.sprint, expected_sprint, "water={level}");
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
        let level = sim.player.water;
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
    assert_eq!(sim.player.water, 3);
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

    // The boat drifts to where the walks along the bank begin.
    let boat = find_entity_by_model_and_name(&game.world, "boat001b.mdl", None, None);
    let boat = sim.physics.dynamic[&boat];
    sim.physics.remove_body(boat);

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
            // The bed is at -124 here (level 1) and falls to waist depth westward; at y 100
            // it is waist deep from the start.
            Vec3::new(850., 260., -50.),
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

fn find_entity_by_model_and_name(
    world: &modkit_core::World,
    model_suffix: &str,
    targetname: Option<&str>,
    class: Option<&str>,
) -> usize {
    world
        .entities
        .iter()
        .position(|e| {
            class.is_none_or(|c| e.class() == c)
                && targetname.is_none_or(|t| e.get("targetname") == Some(t))
                && (model_suffix.is_empty()
                    || e.get("model")
                        .is_some_and(|m| m.to_ascii_lowercase().ends_with(model_suffix)))
        })
        .unwrap_or_else(|| {
            panic!("missing entity class={class:?} name={targetname:?} model={model_suffix}")
        })
}

fn aim_and_assert_cannon_prop(
    sim: &mut Simulation,
    game: &mut crate::gameplay::Gameplay,
    id: usize,
    label: &str,
) {
    // One whose motion is off stands where its entity is.
    let target = (sim.physics.entity_pose(id)).map_or(game.scene.states[id].origin, |(p, _)| p);
    let center = sim
        .physics
        .dynamic
        .get(&id)
        .and_then(|h| sim.physics.bodies.get(*h))
        .map(|b| {
            let c = b.center_of_mass();
            Vec3::new(c.x, c.y, c.z) * 39.37
        })
        .unwrap_or(target);
    let dirs = [
        Vec3::new(-1., 0., 0.15),
        Vec3::new(1., 0., 0.15),
        Vec3::new(0., -1., 0.15),
        Vec3::new(0., 1., 0.15),
        Vec3::new(-0.7, 0.7, 0.25),
        Vec3::new(0.7, -0.7, 0.25),
        Vec3::new(0., 0., 1.),
    ];
    let (eye, forward) = dirs
        .into_iter()
        .map(|d| d.normalize())
        .find_map(|d| {
            let candidate = center + d * 115.;
            let aim = (center - candidate).normalize();
            sim.physics
                .pick_ray(candidate, aim, 160.)
                .filter(|h| h.entity == id)
                .map(|_| (candidate, aim))
        })
        .unwrap_or_else(|| panic!("{label}: no clear line of sight to entity {id} at {center:?}"));

    sim.eye = eye;
    sim.player = Player::new(eye);
    sim.yaw = forward.y.atan2(forward.x);
    sim.pitch = forward.z.clamp(-1., 1.).asin();
    sim.input = Input::default();
    for _ in 0..38 {
        sim.step(Some(game), None);
    }
    game.buttons(false, true);
    sim.step(Some(game), None);
    game.buttons(false, false);
    assert_eq!(
        game.inventory.physcannon.held,
        Some(id),
        "{label} (entity {id}) was not picked up by Gravity Gun"
    );
    for tick in 0..30 {
        sim.step(Some(game), None);
        assert_eq!(
            game.inventory.physcannon.held,
            Some(id),
            "{label} dropped prematurely at held tick {tick}"
        );
    }
    game.buttons(true, false);
    sim.step(Some(game), None);
    game.buttons(false, false);
    assert_eq!(
        game.inventory.physcannon.held, None,
        "{label} failed to launch"
    );
    let handle = sim.physics.dynamic[&id];
    let speed = sim.physics.bodies[handle].linvel().length() * 39.37;
    assert!(speed > 400., "{label} launch speed too low: {speed}");
}

#[test]
#[ignore = "requires installed Canals 01"]
fn canals_physcannon_interacts_with_all_floating_props() {
    let (mut map, mut sim) = load_canals_01_sim(Vec3::new(650., 0., -50.));
    let game = &mut map.gameplay;
    init_suit_flashlight(game);
    game.inventory
        .give("weapon_physcannon", &game.weapons, game.scene.time);
    settle(&mut sim, game);

    let pallet = find_entity_by_model_and_name(&game.world, "wood_pallet001a.mdl", None, None);
    let cardboard = find_entity_by_model_and_name(&game.world, "cardboard_box001b.mdl", None, None);
    let boat =
        find_entity_by_model_and_name(&game.world, "boat001b.mdl", Some("canal_boat_boat"), None);
    let tire = find_entity_by_model_and_name(&game.world, "carparts_tire01a.mdl", None, None);
    let basket = find_entity_by_model_and_name(&game.world, "laundry_basket001.mdl", None, None);
    let debris_crate = find_entity_by_model_and_name(
        &game.world,
        "wood_crate001a.mdl",
        Some("debris_boxes"),
        None,
    );
    // Another one than the debris crate, which is punted first.
    let crate_prop = game
        .world
        .entities
        .iter()
        .position(|e| {
            e.get("model")
                .is_some_and(|m| m.ends_with("wood_crate001a.mdl"))
                && e.get("targetname").is_none()
        })
        .expect("a loose crate");
    let debris_cardboard = find_entity_by_model_and_name(
        &game.world,
        "cardboard_box001b.mdl",
        Some("debris_boxes"),
        None,
    );
    let debris_physbox =
        find_entity_by_model_and_name(&game.world, "", Some("debris_boxes"), Some("func_physbox"));
    let dmg_pallet = game
        .world
        .entities
        .iter()
        .position(|e| {
            e.get("model")
                .is_some_and(|m| m.ends_with("wood_pallet001a.mdl"))
                && e.get("damagetoenablemotion") == Some("1")
        })
        .expect("missing damagetoenablemotion pallet in d1_canals_01");

    // debris_crate has spawnflags=72 (MOTIONDISABLED + ENABLE_ON_PHYSCANNON) -> works immediately.
    aim_and_assert_cannon_prop(&mut sim, game, debris_crate, "debris_crate_before_trigger");
    // Trigger debris_boxes -> EnableMotion (just like trigger_once in d1_canals_01).
    game.scene
        .send_named("debris_boxes", "EnableMotion", "", 0.);
    settle(&mut sim, game);

    for (id, label) in [
        (pallet, "wood_pallet001a"),
        (crate_prop, "wood_crate001a"),
        (cardboard, "cardboard_box001b"),
        (boat, "canal_boat_boat"),
        (tire, "carparts_tire01a"),
        (basket, "laundry_basket001"),
        (debris_cardboard, "debris_cardboard_after_enable"),
        (debris_physbox, "debris_physbox_after_enable"),
    ] {
        aim_and_assert_cannon_prop(&mut sim, game, id, label);
    }

    // A punt is a blow of no damage: a pallet that moves once its health is below 1 stays.
    let target = game.scene.states[dmg_pallet].origin;
    let eye = target + Vec3::new(-90., 0., 18.);
    let fwd = (target - eye).normalize();
    sim.eye = eye;
    sim.player = Player::new(eye);
    sim.yaw = fwd.y.atan2(fwd.x);
    sim.pitch = fwd.z.asin();
    for _ in 0..35 {
        sim.step(Some(game), None);
    }
    game.buttons(true, false);
    sim.step(Some(game), None);
    game.buttons(false, false);
    assert!(sim.physics.is_motion_disabled(dmg_pallet));
}

fn prepare_weapon_at_water_level(
    sim: &mut Simulation,
    game: &mut crate::gameplay::Gameplay,
    eye: Vec3,
    expected_level: u8,
    class: &str,
) {
    game.inventory.give(class, &game.weapons, game.scene.time);
    game.inventory.refill_ammo(&game.weapons);
    sim.eye = eye;
    sim.player = Player::new(eye);
    sim.yaw = 0.;
    sim.pitch = 0.;
    sim.input = Input::default();
    for _ in 0..80 {
        sim.step(Some(game), None);
    }
    sim.eye = eye;
    sim.player = Player::new(eye);
    assert_eq!(
        depth(sim),
        expected_level,
        "{class} expected water_level {expected_level}"
    );
}

#[test]
#[ignore = "requires installed Canals 01"]
fn canals_underwater_weapon_restrictions() {
    let sub_eye = Vec3::new(650., 0., -155.);
    let waist_eye = Vec3::new(650., 0., -85.);
    let (mut map, mut sim) = load_canals_01_sim(sub_eye);
    let game = &mut map.gameplay;
    init_suit_flashlight(game);
    sim.set_fly(false);

    for (class, secondary) in [
        ("weapon_smg1", false),
        ("weapon_smg1", true),
        ("weapon_shotgun", false),
        ("weapon_357", false),
        ("weapon_ar2", false),
        ("weapon_rpg", false),
    ] {
        prepare_weapon_at_water_level(&mut sim, game, sub_eye, 3, class);
        let shots0 = game.inventory.shots;
        let proj0 = game.projectiles.active.len();
        game.sound_requests.clear();
        game.buttons(!secondary, secondary);
        sim.step(Some(game), None);
        game.buttons(false, false);
        assert_eq!(
            game.inventory.shots, shots0,
            "{class} sec={secondary} fired"
        );
        assert_eq!(game.projectiles.active.len(), proj0, "{class} launched");
        assert!(
            !game.sound_requests.is_empty(),
            "{class} empty click missing"
        );
    }

    for class in ["weapon_pistol", "weapon_crowbar"] {
        prepare_weapon_at_water_level(&mut sim, game, sub_eye, 3, class);
        let shots0 = game.inventory.shots;
        game.buttons(true, false);
        sim.step(Some(game), None);
        game.buttons(false, false);
        assert!(
            game.inventory.shots > shots0,
            "{class} must fire underwater"
        );
    }

    for (eye, level, expected_speed) in [(sub_eye, 3, 1500.), (waist_eye, 2, 2500.)] {
        prepare_weapon_at_water_level(&mut sim, game, eye, level, "weapon_crossbow");
        game.projectiles.active.clear();
        game.buttons(true, false);
        sim.step(Some(game), None);
        game.buttons(false, false);
        let speed = game.projectiles.active[0].velocity.length();
        assert!(
            (speed - expected_speed).abs() < 25.,
            "crossbow speed at water_level={level}: {speed} vs {expected_speed}"
        );
    }

    prepare_weapon_at_water_level(&mut sim, game, waist_eye, 2, "weapon_smg1");
    let shots0 = game.inventory.shots;
    game.buttons(true, false);
    sim.step(Some(game), None);
    game.buttons(false, false);
    assert!(game.inventory.shots > shots0, "smg1 must fire waist-deep");
}
