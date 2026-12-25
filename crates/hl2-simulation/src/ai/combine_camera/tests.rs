use super::*;
use glam::Quat;

const TICK: f64 = 0.015;

fn camera(keys: &[(&str, &str)]) -> Camera {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    let mut properties = vec![("classname".to_string(), "npc_combine_camera".to_string())];
    properties.extend(keys.iter().map(own));
    Camera::for_entity(&modkit_core::Entity { properties }).unwrap()
}

/// Runs a camera without a body: its lens stands where it aims, its transitions end at once.
struct Stand {
    camera: Camera,
    tick: u32,
    target: Option<Target>,
}
impl Stand {
    fn new(keys: &[(&str, &str)]) -> Self {
        let mut camera = camera(keys);
        camera.switch(true, 0., Some(0.1));
        Self {
            camera,
            tick: 0,
            target: None,
        }
    }
    fn now(&self) -> f64 {
        f64::from(self.tick) * TICK
    }
    /// The commands of the next ticks, each with its tick.
    fn run(&mut self, ticks: u32) -> Vec<(u32, Command)> {
        let mut all = Vec::new();
        for _ in 0..ticks {
            self.tick += 1;
            let now = self.now();
            if !self.camera.due(now) {
                continue;
            }
            let Aim { yaw, pitch } = self.camera.aim;
            let turned =
                Quat::from_rotation_z(yaw.to_radians()) * Quat::from_rotation_y(pitch.to_radians());
            let facts = Facts {
                now,
                enabled: self.camera.enabled,
                yaw: 0.,
                eye: Vec3::ZERO,
                lens: Mat4::from_quat(turned),
                target: self.target,
                finished: true,
            };
            let mut out = Vec::new();
            self.camera.think(&facts, &mut out);
            all.extend(out.into_iter().map(|c| (self.tick, c)));
        }
        all
    }
}
fn ticks_of(log: &[(u32, Command)], command: Command) -> Vec<u32> {
    let at = log.iter().filter(|(_, c)| *c == command);
    at.map(|(tick, _)| *tick).collect()
}
fn player(distance: f32) -> Target {
    Target {
        entity: usize::MAX,
        player: true,
        distance,
        center: Vec3::new(distance, 0., -20.),
    }
}

/// The retail recordings of d1_trainstation_01 and _02: a ping every 69 ticks (a think every 3),
/// and the lens turning 4 degrees a think at most.
#[test]
fn a_searching_camera_sweeps_and_pings() {
    let mut stand = Stand::new(&[]);
    let mut widest: f32 = 0.;
    let mut log = Vec::new();
    for _ in 0..800 {
        let before = stand.camera.aim;
        log.extend(stand.run(1));
        let turned = (stand.camera.aim.yaw - before.yaw).abs();
        assert!(turned < 4.001, "{turned}");
        widest = widest.max(stand.camera.aim.yaw.abs());
    }
    let pings = ticks_of(&log, Command::Sound(PING));
    assert!(pings.windows(2).all(|w| w[1] - w[0] == 69), "{pings:?}");
    assert!((40. ..46.).contains(&widest), "{widest}");
    assert!((stand.camera.aim.pitch - 15.).abs() < 1.);
}

#[test]
fn it_deploys_and_retracts_through_its_transitions() {
    let mut stand = Stand::new(&[]);
    let plays = |log: Vec<(u32, Command)>| -> Vec<&'static str> {
        log.into_iter()
            .filter_map(|(_, c)| match c {
                Command::Play(name) => Some(name),
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        plays(stand.run(30)),
        ["deploy", "ACT_COMBINE_CAMERA_OPEN_IDLE"]
    );
    let now = stand.now();
    assert!(stand.camera.switch(false, now, None).is_empty());
    assert_eq!(
        plays(stand.run(30)),
        ["retract", "ACT_COMBINE_CAMERA_CLOSED_IDLE"]
    );
    assert_eq!(
        stand.camera.switch(true, now, None),
        [Command::Sound(MOVE)],
        "Deploy is heard"
    );
}

/// pen_camera_1 in the retail recording: four photos, 35 ticks apart.
#[test]
fn an_angry_camera_takes_four_photos() {
    let mut stand = Stand::new(&[("outerradius", "512"), ("innerradius", "220")]);
    stand.target = Some(player(400.));
    stand.run(40);
    let now = stand.now();
    assert_eq!(stand.camera.set_angry(true, now), [Command::Sound(ANGRY)]);
    let photos = ticks_of(&stand.run(400), Command::Sound(CLICK));
    assert_eq!(photos.len(), 4);
    assert!(photos.windows(2).all(|w| w[1] - w[0] == 35), "{photos:?}");
    assert_eq!(stand.camera.eye, Glow::ANGRY);
}

#[test]
fn the_player_is_found_within_the_inner_radius_and_lost_again() {
    let mut stand = Stand::new(&[("outerradius", "512"), ("innerradius", "220")]);
    stand.target = Some(player(400.));
    let log = stand.run(60);
    assert!(ticks_of(&log, Command::Fire("OnFoundPlayer", usize::MAX)).is_empty());
    stand.target = Some(player(200.));
    let log = stand.run(60);
    for command in [
        Command::Fire("OnFoundEnemy", usize::MAX),
        Command::Fire("OnFoundPlayer", usize::MAX),
        Command::Sound(ACTIVE),
    ] {
        assert_eq!(ticks_of(&log, command).len(), 1, "{command:?}");
    }
    assert_eq!(stand.camera.eye, Glow::FOUND);
    stand.target = None;
    let log = stand.run(30);
    assert_eq!(ticks_of(&log, Command::Sound(BECOME_IDLE)).len(), 1);
    assert_eq!(stand.camera.eye, Glow::IDLE);
}

#[test]
fn somebody_else_makes_it_happy_once() {
    let mut stand = Stand::new(&[]);
    stand.target = Some(Target {
        entity: 7,
        player: false,
        ..player(100.)
    });
    let log = stand.run(20);
    assert!(!ticks_of(&log, Command::Fire("OnFoundEnemy", 7)).is_empty());
    assert!(stand.camera.accepted.contains(&7));
    stand.target = None;
    stand.run(20);
    assert_eq!(stand.camera.eye, Glow::HAPPY);
    stand.run(150);
    assert_eq!(stand.camera.eye, Glow::IDLE);
}

#[test]
fn the_radii_have_defaults_and_the_outer_one_is_the_larger() {
    let plain = camera(&[]);
    assert_eq!((plain.inner_radius, plain.outer_radius), (300., 450.));
    let set = camera(&[("outerradius", "512"), ("innerradius", "220")]);
    assert_eq!((set.inner_radius, set.outer_radius), (220., 512.));
}

#[test]
fn a_dead_camera_only_retracts() {
    let mut stand = Stand::new(&[]);
    stand.run(20);
    let now = stand.now();
    assert_eq!(
        stand.camera.die(now),
        [
            Command::Explode,
            Command::Sound(DIE),
            Command::Play("ACT_COMBINE_CAMERA_CLOSE")
        ]
    );
    assert!(stand.camera.die(now).is_empty());
    assert!(stand.run(200).is_empty());
}
