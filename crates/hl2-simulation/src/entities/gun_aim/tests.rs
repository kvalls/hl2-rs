use super::*;
use modkit_core::animation::{PoseParameter, Rig};
use modkit_core::{Entity, ModelInstance};
use std::collections::BTreeMap;

const RANGES: [(f32, f32); 2] = [(-81.2, 50.), (-60., 60.)];

fn near(a: Vec2, b: Vec2) -> bool {
    (a - b).abs().max_element() < 1e-3
}

fn aim() -> GunAim {
    GunAim {
        value: Vec2::ZERO,
        from: Vec2::ZERO,
        since: 0.,
        ranges: RANGES,
    }
}

/// VectorAngles: pitch is positive downward, yaw counterclockwise from +X.
#[test]
fn aim_angles_follow_source_conventions() {
    assert!(near(aim_angles(Vec3::new(1., 0., -1.)), Vec2::new(45., 0.)));
    assert!(near(
        aim_angles(Vec3::new(0., 2., 2.)),
        Vec2::new(-45., 90.)
    ));
}

/// SetAim with an enemy: the pitch closes 80% of a step of at most 20 degrees; the yaw jumps to
/// the target relative to the body. Without one: 60% of each.
#[test]
fn set_aim_dampens_pitch_and_jumps_yaw_while_fighting() {
    let fight = set_aim(Vec2::ZERO, Vec2::new(45., 40.), 10., true);
    assert!(near(fight, Vec2::new(16., 30.)), "{fight}");
    // A small pitch gap is closed by 80% of itself.
    let close = set_aim(Vec2::new(10., 0.), Vec2::new(15., 10.), 10., true);
    assert!(near(close, Vec2::new(14., 0.)), "{close}");
    // The relative yaw wraps across 180 degrees.
    let wrap = set_aim(Vec2::ZERO, Vec2::new(0., -170.), 170., true);
    assert!(near(wrap, Vec2::new(0., 20.)), "{wrap}");
    let calm = set_aim(Vec2::ZERO, Vec2::new(-45., 40.), 10., false);
    assert!(near(calm, Vec2::new(-12., 18.)), "{calm}");
}

/// RelaxAim: 3 degrees of pitch and 2 of yaw toward zero per think, landing on zero.
#[test]
fn relax_aim_returns_to_rest_by_fixed_steps() {
    assert!(near(relax_aim(Vec2::new(10., -5.)), Vec2::new(7., -3.)));
    assert!(near(relax_aim(Vec2::new(-1., 1.5)), Vec2::ZERO));
}

/// A think's new value is drawn over the interpolation window, one tick at a time: no tick moves
/// more than the window's share, and the value is reached at its end. A new think mid-swing
/// starts from what is drawn, never from the old server value.
#[test]
fn a_think_jump_is_drawn_over_the_interpolation_window() {
    let mut aim = aim();
    aim.set(Vec2::new(0., 40.), 0.);
    let tick = 0.015;
    let max_step = 40. * tick / AIM_INTERP as f32 + 1e-3;
    let mut previous = aim.drawn(0.);
    assert_eq!(previous, Vec2::ZERO);
    for n in 1..=7 {
        let now = aim.drawn(f64::from(n) * f64::from(tick));
        assert!((now.y - previous.y).abs() <= max_step, "tick {n}: {now}");
        previous = now;
    }
    assert_eq!(aim.drawn(AIM_INTERP), Vec2::new(0., 40.));
    let mut swing = self::aim();
    swing.set(Vec2::new(0., 40.), 0.);
    swing.set(Vec2::new(0., -40.), 0.05);
    assert!(near(swing.drawn(0.05), Vec2::new(0., 20.)));
    assert!(near(swing.drawn(0.15), Vec2::new(0., -40.)));
}

/// SetPoseParameter clamps to the model's range, and the next think reads the clamped value.
#[test]
fn values_are_clamped_to_the_model_ranges() {
    let mut aim = aim();
    aim.set(Vec2::new(70., 90.), 0.);
    assert_eq!(aim.value, Vec2::new(50., 60.));
    aim.set(relax_aim(aim.value), 0.1);
    assert_eq!(aim.value, Vec2::new(47., 58.));
}

/// A soldier at the origin who faces +X, and the rig with the aim pose parameters.
fn soldier() -> (World, Rig) {
    let param = |name: &str, (start, end): (f32, f32)| PoseParameter {
        name: name.into(),
        start,
        end,
        looping: 0.,
    };
    let rig = Rig {
        pose_parameters: vec![param("aim_pitch", RANGES[0]), param("aim_yaw", RANGES[1])],
        ..Default::default()
    };
    let soldier = Entity {
        properties: [("classname".into(), "npc_combine_s".into())]
            .into_iter()
            .collect(),
    };
    let world = World {
        entities: vec![soldier],
        model_instances: vec![ModelInstance {
            background: false,
            model: "soldier.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "npc_combine_s".into(),
            solid: false,
            solid_mode: None,
            entity: Some(0),
            look: String::new(),
        }],
        rigs: BTreeMap::from([("soldier.mdl#0".into(), rig.clone())]),
        ..Default::default()
    };
    (world, rig)
}

/// Through the scene: AimGun stores the aim, the pose values carry it as drawn this tick, and the
/// pose signature changes with it; relaxing to rest forgets the actor.
#[test]
fn scene_aim_reaches_the_pose_values() {
    let (world, rig) = soldier();
    let mut scene = Scene::new(&world);
    let rest = scene.actor_pose_values(&rig, 0);
    let rest_signature = scene.pose_signature(0);
    // Nothing to relax: no entry.
    scene.aim_gun(&world, 0, None);
    assert!(scene.states[0].gun_aim.is_none());
    // An enemy 30 degrees to the left, level with the gun.
    let dir = Vec3::new(30f32.to_radians().cos(), 30f32.to_radians().sin(), 0.);
    scene.aim_gun(&world, 0, Some(dir));
    assert_eq!(scene.actor_pose_values(&rig, 0), rest);
    scene.time += AIM_INTERP;
    let p = scene.actor_pose_values(&rig, 0);
    assert!((p[1] - 0.75).abs() < 1e-4, "{p:?}");
    assert_ne!(scene.pose_signature(0), rest_signature);
    // A body turn under way: the yaw is taken against where this think's step leaves the body.
    scene.ai_turn(0, 30., 150.);
    scene.aim_gun(&world, 0, Some(dir));
    assert!((scene.states[0].gun_aim.expect("aims").value.y - 15.).abs() < 1e-3);
    // Relaxing 2 degrees a think: back at rest after enough thinks, then forgotten.
    scene.states[0].ai_turn = None;
    for _ in 0..20 {
        scene.time += AIM_INTERP;
        scene.aim_gun(&world, 0, None);
    }
    assert!(scene.states[0].gun_aim.is_none());
    assert_eq!(scene.actor_pose_values(&rig, 0), rest);
}

/// A scene's AI_AIM pulls the gun of an NPC without an enemy: relaxed first, then 0.6 of the way.
#[test]
fn a_scene_points_the_gun_of_an_npc_without_an_enemy() {
    let (world, _) = soldier();
    let mut scene = Scene::new(&world);
    let level = scene.look_position(&world, Target::Entity(0)).unwrap();
    // 30 degrees to the left of where it faces.
    let mark = level + 100. * Vec3::new(0.75f32.sqrt(), 0.5, 0.);
    for think in 0..30 {
        scene.time = f64::from(think) * AIM_INTERP;
        (scene.scene_actors.aims).insert(0, (scene.time, Target::Position(mark)));
        scene.aim_gun(&world, 0, None);
    }
    let aim = scene.states[0].gun_aim.expect("aims").value;
    // What relaxing takes back every time: 2 degrees, of which 0.6 are made good.
    assert!((aim.y - (30. - 2. * 0.4 / 0.6)).abs() < 0.05, "{aim}");
    assert!(aim.x.abs() < 0.05, "{aim}");
}

/// On the owned soldier and cop, the aim pose parameters move the gun hand: aim_yaw +40 swings
/// it to the left (counterclockwise about +Z, model space), aim_pitch +30 lowers it.
#[test]
#[ignore = "requires an installed owned HL2 copy; poses the soldier and cop models"]
fn owned_aim_pose_moves_the_gun_hand() {
    const ACTS: [&str; 3] = [
        "ACT_IDLE_ANGRY_SMG1",
        "ACT_IDLE_ANGRY",
        "ACT_RANGE_ATTACK_SMG1",
    ];
    let vfs = source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
    let layers = crate::gestures::GestureLayers::default();
    for model in ["models/combine_soldier.mdl", "models/police.mdl"] {
        let names = ACTS.iter().map(|a| a.to_lowercase()).collect();
        let rig = source_assets::animation::load(&vfs, model, &names).unwrap();
        let sequence = ACTS
            .iter()
            .find_map(|act| rig.sequences.iter().find(|s| s.activity == *act))
            .map(|s| s.name.clone())
            .expect("an aiming sequence");
        let hand = rig.attachment("anim_attachment_RH").expect("hand");
        let pose = |pitch: f32, yaw: f32| {
            let mut params = rig.default_pose_values();
            for (name, value) in [("aim_pitch", pitch), ("aim_yaw", yaw)] {
                let i = rig.pose_parameter(name).expect(name);
                params[i] = rig.pose_parameters[i].normalize(value);
            }
            let (matrices, _) = layers.compose(&rig, 0, &sequence, 0., &params);
            glam::Mat3::from_mat4(rig.attachment_matrix(&matrices, hand).unwrap())
        };
        // The gun lies along the hand axis that points most forward (model +X) at rest.
        let rest = pose(0., 0.);
        let axis = (0..3)
            .max_by(|&a, &b| rest.col(a).x.abs().total_cmp(&rest.col(b).x.abs()))
            .unwrap();
        let gun = |m: glam::Mat3| m.col(axis) * rest.col(axis).x.signum();
        let (front, left, down) = (gun(rest), gun(pose(0., 40.)), gun(pose(30., 0.)));
        let heading = |d: Vec3| d.y.atan2(d.x).to_degrees();
        let elevation = |d: Vec3| d.z.atan2(d.truncate().length()).to_degrees();
        println!("{model} {sequence}: gun {front} yaw+40 {left} pitch+30 {down}");
        let turned = heading(left) - heading(front);
        assert!(turned > 20., "{model}: turned {turned}");
        let lowered = elevation(front) - elevation(down);
        assert!(lowered > 15., "{model}: lowered {lowered}");
    }
}
