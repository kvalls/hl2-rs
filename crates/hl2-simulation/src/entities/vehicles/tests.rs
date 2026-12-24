use super::*;
use modkit_core::{
    animation::{Attachment, Bone, Clip, Pose, Rig},
    Entity, ModelInstance, Trace,
};

/// Flat ground at a height, or nothing at all.
struct Ground(Option<f32>);

impl CollisionWorld for Ground {
    fn trace_hull(&self, start: Vec3, end: Vec3, mins: Vec3, _: Vec3) -> Trace {
        let mut trace = Trace {
            fraction: 1.,
            normal: Vec3::Z,
            start_solid: false,
            all_solid: false,
        };
        if let Some(z) = self.0 {
            let (from, to) = (start.z + mins.z - z, end.z + mins.z - z);
            trace.start_solid = from < -0.01;
            if from > 0. && to < 0. {
                trace.fraction = from / (from - to);
            }
        }
        trace
    }
}

fn clip(seconds: f32) -> Clip {
    let frames = (seconds * 10.) as usize + 1;
    Clip {
        fps: 10.,
        frames: vec![
            vec![Pose {
                position: Vec3::ZERO,
                rotation: glam::Quat::IDENTITY,
            }];
            frames
        ],
        events: Vec::new(),
        looping: false,
        layer: Default::default(),
    }
}

/// A seat 100 units up that faces +Y, and an exit 80 units in front of it at eye height.
fn world(keys: &[(&str, &str)]) -> World {
    let mut properties = vec![
        ("classname".to_string(), CLASS.to_string()),
        ("targetname".into(), "seat".into()),
        ("origin".into(), "0 0 100".into()),
        ("angles".into(), "0 90 0".into()),
        ("PlayerOn".into(), "mark_on,Kill,,0,-1".into()),
        ("PlayerOff".into(), "mark_off,Kill,,0,-1".into()),
    ];
    properties.extend(keys.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let mark = |name: &str| Entity {
        properties: vec![
            ("classname".into(), "info_target".into()),
            ("targetname".into(), name.into()),
        ],
    };
    let instance = ModelInstance {
        model: "models/seat.mdl".into(),
        kind: CLASS.into(),
        entity: Some(0),
        scale: 1.,
        ..Default::default()
    };
    let at = |name: &str, x: f32| Attachment {
        name: name.into(),
        bone: 0,
        local: Mat4::from_translation(Vec3::X * x),
    };
    let rig = Rig {
        bones: vec![Bone {
            name: "base".into(),
            parent: None,
            bind: Pose {
                position: Vec3::ZERO,
                rotation: glam::Quat::IDENTITY,
            },
            inverse_bind: Mat4::IDENTITY,
        }],
        attachments: vec![at(EYES, 0.), at("exit1", 80.)],
        clips: [("idle", 0.1), ("enter1", 1.), ("exit1", 1.)]
            .map(|(name, seconds)| (name.to_string(), clip(seconds)))
            .into(),
        ..Default::default()
    };
    World {
        entities: vec![Entity { properties }, mark("mark_on"), mark("mark_off")],
        rigs: [(instance.asset_key(), rig)].into(),
        model_instances: vec![instance],
        ..Default::default()
    }
}

fn scene(world: &World) -> Scene {
    let mut scene = Scene::new(world);
    let spec = Spec {
        idle: "idle".into(),
        entries: vec!["enter1".into()],
        exits: vec!["exit1".into()],
        yaw: (-8., 8.),
        pitch: (-5., 5.),
        fov: 70.,
    };
    scene.vehicles.specs.insert(0, spec);
    scene
}

fn player(eye: Vec3, turned: Vec2) -> Passenger {
    Passenger {
        eye,
        angles: Vec3::ZERO,
        turned,
        default_fov: 75.,
        dead: false,
    }
}

const AWAY: Vec3 = Vec3::new(500., 0., 0.);

fn step(scene: &mut Scene, world: &World, seconds: f32, turned: Vec2) -> Option<Ride> {
    let mut ride = None;
    for _ in 0..(seconds / 0.015).ceil() as usize {
        scene.tick(world, Vec3::ZERO, 0.015);
        ride = scene.ride(world, &Ground(Some(36.)), player(AWAY, turned));
    }
    ride
}

#[test]
fn a_locked_vehicle_takes_the_player_only_when_the_map_says_so() {
    let world = world(&[("VehicleLocked", "1")]);
    let mut scene = scene(&world);
    scene.send(0, "Use", "");
    assert_eq!(step(&mut scene, &world, 0.1, Vec2::ZERO), None);
    scene.send(0, "EnterVehicle", "");
    let Some(Ride::Seated { eye, .. }) = step(&mut scene, &world, 0.03, Vec2::ZERO) else {
        panic!("not in the vehicle");
    };
    // The view sets out from where it was.
    assert!(eye.distance(AWAY) < 10., "{eye}");
    assert!(scene.vehicles.occupied());
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.states[1].killed && !scene.states[2].killed);
    let Some(Ride::Seated { eye, angles, fov }) = step(&mut scene, &world, 1.1, Vec2::ZERO) else {
        panic!("not seated");
    };
    assert!(eye.distance(Vec3::Z * 100.) < 0.01, "{eye}");
    assert!(angles.distance(Vec3::Y * 90.) < 0.01, "{angles}");
    // A narrower field of view than the player's own is not used.
    assert_eq!(fov, None);
}

#[test]
fn the_player_looks_around_within_the_vehicles_limits() {
    let world = world(&[]);
    let mut scene = scene(&world);
    scene.send(0, "Use", "");
    step(&mut scene, &world, 1.1, Vec2::ZERO);
    let ride = step(&mut scene, &world, 1., Vec2::new(-1., 1.));
    let Some(Ride::Seated { angles, .. }) = ride else {
        panic!("{ride:?}");
    };
    assert!(angles.distance(Vec3::new(-5., 98., 0.)) < 0.05, "{angles}");
}

#[test]
fn an_exit_waits_for_the_lock_and_ends_on_the_ground() {
    let world = world(&[("VehicleLocked", "1")]);
    let mut scene = scene(&world);
    scene.send(0, "EnterVehicle", "");
    step(&mut scene, &world, 1.1, Vec2::ZERO);
    // Refused, and forgotten: the later Unlock alone does not let him out.
    scene.send(0, "ExitVehicle", "");
    step(&mut scene, &world, 0.1, Vec2::ZERO);
    scene.send(0, "Unlock", "");
    step(&mut scene, &world, 1.1, Vec2::ZERO);
    assert!(scene.vehicles.occupied());
    assert!(scene.use_from_seat());
    let mut left = None;
    for _ in 0..80 {
        if let Some(Ride::Left { feet, angles }) = step(&mut scene, &world, 0.015, Vec2::ZERO) {
            left = Some((feet, angles));
            break;
        }
        assert!(
            !scene.states[2].killed,
            "PlayerOff comes with the exit's end"
        );
    }
    let (feet, angles) = left.expect("the exit ends");
    assert!(feet.distance(Vec3::new(0., 80., 36.)) < 0.1, "{feet}");
    assert!((angles.y - 90.).abs() < 0.01 && angles.z == 0., "{angles}");
    assert_eq!(step(&mut scene, &world, 0.03, Vec2::ZERO), None);
    assert!(scene.states[2].killed && !scene.vehicles.occupied());
    assert!(!scene.use_from_seat());
}

#[test]
fn an_exit_without_ground_ends_in_the_air() {
    let world = world(&[]);
    let mut scene = scene(&world);
    scene.send(0, "EnterVehicleImmediate", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let nowhere = |scene: &mut Scene| scene.ride(&world, &Ground(None), player(AWAY, Vec2::ZERO));
    assert!(matches!(nowhere(&mut scene), Some(Ride::Seated { eye, .. }) if eye.z == 100.));
    scene.send(0, "ExitVehicle", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    nowhere(&mut scene);
    let phase = scene.vehicles.current.map(|c| c.phase);
    let Some(Phase::Exiting(_, feet)) = phase else {
        panic!("{phase:?}");
    };
    assert!(feet.distance(Vec3::new(0., 80., -28.)) < 0.1, "{feet}");
}

#[test]
fn a_removed_vehicle_lets_the_player_go() {
    let world = world(&[]);
    let mut scene = scene(&world);
    scene.send(0, "EnterVehicle", "");
    step(&mut scene, &world, 0.5, Vec2::ZERO);
    scene.send(0, "Kill", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let ride = scene.ride(&world, &Ground(None), player(AWAY, Vec2::ZERO));
    assert!(matches!(ride, Some(Ride::Left { .. })), "{ride:?}");
}

#[test]
fn a_leaning_seat_is_levelled_and_scripts_keep_defaults() {
    assert_eq!(level(Vec3::new(9., 20., -4.)), Vec3::new(0., 20., 0.));
    assert_eq!(level(Vec3::new(50., 0., 60.)), Vec3::new(50., 0., 60.));
    let between = level(Vec3::new(-27.5, 0., 0.)).x;
    assert!((between + 22.5).abs() < 0.01, "{between}");
    let mut spec = Spec::default();
    spec.read_view("\"vehicle\" { \"axle\" { } }\n\"vehicle_view\" { \"clamp\" \"1\" \"yawmin\" \"-8\" \"fov\" \"70\" }");
    assert_eq!((spec.yaw, spec.fov), ((-8., 60.), 70.));
    spec.read_animations("mdlkeyvalue\n{\nvehicle_entry { \"enter1\" \"0\" }\nvehicle_exit { \"exit1\" \"upright\" } }");
    assert_eq!((&*spec.entries[0], &*spec.exits[0]), ("enter1", "exit1"));
}

#[test]
fn a_blocked_exit_and_death_still_let_the_player_out() {
    let world = world(&[]);
    let mut scene = scene(&world);
    scene.vehicles.specs.get_mut(&0).unwrap().exits.clear();
    scene.send(0, "EnterVehicleImmediate", "");
    step(&mut scene, &world, 0.03, Vec2::ZERO);
    scene.send(0, "ExitVehicle", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    // The seat faces +Y: 90 units behind it is the first side with a free way.
    let out = |scene: &mut Scene| scene.ride(&world, &Ground(None), player(AWAY, Vec2::ZERO));
    assert!(matches!(out(&mut scene), Some(Ride::Seated { .. })));
    scene.tick(&world, Vec3::ZERO, 0.015);
    let Some(Ride::Left { feet, .. }) = out(&mut scene) else {
        panic!("still seated");
    };
    assert!(feet.distance(Vec3::new(0., -90., 112.)) < 0.1, "{feet}");

    scene.send(0, "EnterVehicleImmediate", "");
    step(&mut scene, &world, 0.03, Vec2::ZERO);
    assert!(scene.vehicles.occupied());
    let dead = Passenger {
        dead: true,
        ..player(AWAY, Vec2::ZERO)
    };
    let ride = scene.ride(&world, &Ground(None), dead);
    assert!(matches!(ride, Some(Ride::Left { .. })), "{ride:?}");
    scene.send(0, "EnterVehicle", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.ride(&world, &Ground(None), dead), None);
}

#[test]
fn a_vehicle_on_an_attachment_stays_solid_only_when_it_lets_the_player_through() {
    for (keys, solid) in [
        (&[("ignoreplayer", "1")][..], true),
        (&[("ignoreplayer", "1"), ("solid", "0")][..], false),
        (&[][..], false),
    ] {
        let mut scene = Scene::new(&world(keys));
        scene.states[0].parent = Some(crate::entities::Parent {
            entity: 1,
            attachment: Some("van".into()),
            origin: Vec3::ZERO,
            rotation: glam::Quat::IDENTITY,
        });
        assert_eq!(scene.states[0].collides(), solid, "{keys:?}");
    }
}
