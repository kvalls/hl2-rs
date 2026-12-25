use super::*;
use modkit_core::{Brush, BrushModel};

const TICK: f32 = 0.015;
const FAR: Vec3 = Vec3::new(5000., 0., 0.);
const OUTPUTS: &[&str] = &[
    "OnPressed",
    "OnIn",
    "OnOut",
    "OnDamaged",
    "OnUseLocked",
    "OnUnpressed",
    "OnFullyOpen",
    "OnFullyClosed",
    "OnReachedPosition",
];

/// A button made of a 16-unit cube; each output goes to a target of its own name, far ahead.
fn button(class: &str, keys: &[(&str, &str)]) -> World {
    let mut properties = vec![("classname".to_owned(), class.to_owned())];
    properties.push(("model".into(), "*1".into()));
    for (key, value) in keys {
        properties.push(((*key).into(), (*value).into()));
    }
    for output in OUTPUTS {
        properties.push(((*output).into(), format!("{output},Trigger,,1000,-1")));
    }
    if class == "momentary_rot_button" {
        properties.push(("Position".into(), "Position,SetValue,,1000,-1".into()));
    }
    let (mins, maxs) = (Vec3::splat(-8.), Vec3::splat(8.));
    World {
        entities: vec![Entity { properties }],
        brush_models: vec![BrushModel {
            id: 1,
            brushes: vec![Brush::cuboid(mins, maxs, 1)],
            mins,
            maxs,
            surfaces: Vec::new(),
        }],
        ..Default::default()
    }
}

struct Rig {
    world: World,
    scene: Scene,
    feet: Vec3,
}

impl Rig {
    fn new(class: &str, keys: &[(&str, &str)]) -> Self {
        let world = button(class, keys);
        let scene = Scene::new(&world);
        Self {
            world,
            scene,
            feet: FAR,
        }
    }

    /// Ticks for `seconds`; the outputs fired since the last call, in order, but Position.
    fn run(&mut self, seconds: f32) -> Vec<String> {
        for _ in 0..(seconds / TICK).round() as usize {
            self.scene.tick(&self.world, self.feet, TICK);
        }
        self.fired()
    }

    fn fired(&mut self) -> Vec<String> {
        let is_output = |target: &str| OUTPUTS.contains(&target);
        let mut fired = Vec::new();
        self.scene.queue.retain(|p| {
            let output = is_output(&p.target);
            if output {
                fired.push((p.sequence, p.target.clone()));
            }
            !output
        });
        fired.sort();
        fired.into_iter().map(|(_, target)| target).collect()
    }

    /// What the Position output has sent so far.
    fn positions(&mut self) -> Vec<f32> {
        let mut sent: Vec<_> = self
            .scene
            .queue
            .iter()
            .filter(|p| p.target == "Position")
            .collect();
        sent.sort_by_key(|p| p.sequence);
        sent.iter().map(|p| p.parameter.parse().unwrap()).collect()
    }

    fn press(&mut self) {
        self.scene.use_button(&self.world, 0, PLAYER);
    }

    fn input(&mut self, input: &str, value: &str) -> Vec<String> {
        self.scene.send(0, input, value);
        self.run(TICK * 2.)
    }

    fn sounds(&mut self) -> Vec<String> {
        let sounds = std::mem::take(&mut self.scene.sounds);
        sounds.into_iter().map(|s| s.name.to_string()).collect()
    }

    /// Holds Use for `seconds`.
    fn hold(&mut self, seconds: f32) -> Vec<String> {
        for _ in 0..(seconds / TICK).round() as usize {
            self.press();
            self.scene.tick(&self.world, self.feet, TICK);
        }
        self.fired()
    }

    fn fraction(&self) -> f32 {
        self.scene.states[0].fraction
    }
}

#[test]
fn a_button_goes_in_waits_and_comes_back() {
    let mut rig = Rig::new(
        "func_button",
        &[("spawnflags", "1024"), ("wait", "1"), ("sounds", "3")],
    );
    rig.press();
    assert_eq!(rig.fired(), ["OnPressed"]);
    assert_eq!(rig.sounds(), ["Buttons.snd3"]);
    // 16 units less a lip of 4 at 40 units a second is 0.3 s.
    assert!(rig.run(0.27).is_empty());
    rig.press();
    assert!(rig.fired().is_empty(), "not while it moves");
    assert_eq!(rig.run(0.06), ["OnIn"]);
    assert!((rig.scene.states[0].origin - Vec3::X * 12.).length() < 1e-3);
    rig.press();
    assert!(rig.fired().is_empty(), "in, and it does not toggle");
    assert_eq!(rig.run(1.5), ["OnOut"]);
    assert!(rig.scene.states[0].origin.length() < 1e-3);
}

#[test]
fn a_button_without_a_way_is_in_at_once_and_one_that_stays_stays() {
    let mut rig = Rig::new("func_button", &[("spawnflags", "1025"), ("wait", "-1")]);
    rig.press();
    assert_eq!(rig.fired(), ["OnPressed", "OnIn"]);
    assert!(rig.run(5.).is_empty());
    rig.press();
    assert!(rig.fired().is_empty());
    assert_eq!(rig.scene.states[0].origin, Vec3::ZERO);
    assert_eq!(rig.input("Press", ""), ["OnPressed", "OnOut"]);
}

#[test]
fn a_toggle_goes_out_on_the_second_press() {
    let mut rig = Rig::new("func_button", &[("spawnflags", "1056")]);
    rig.press();
    assert_eq!(rig.run(3.), ["OnPressed", "OnIn"]);
    rig.press();
    assert_eq!(rig.run(1.), ["OnPressed", "OnOut"]);
}

#[test]
fn a_locked_button_only_says_so_twice_a_second() {
    let keys = [
        ("spawnflags", "3072"),
        ("locked_sound", "2"),
        ("unlocked_sound", "4"),
    ];
    let mut rig = Rig::new("func_button", &keys);
    assert_eq!(rig.hold(0.3), ["OnUseLocked"]);
    assert_eq!(rig.sounds(), ["Buttons.snd2"]);
    assert_eq!(rig.hold(0.3), ["OnUseLocked"]);
    assert_eq!(rig.sounds(), ["Buttons.snd2"]);
    rig.run(1.);
    assert!(rig.input("Press", "").is_empty());
    rig.run(1.);
    rig.sounds();
    rig.input("Unlock", "");
    rig.press();
    assert_eq!(rig.run(0.6), ["OnPressed", "OnIn"]);
    assert_eq!(rig.sounds(), ["Buttons.snd4"]);
}

#[test]
fn inputs_press_it_in_and_out() {
    let mut rig = Rig::new("func_button", &[("wait", "-1")]);
    assert!(rig.input("PressOut", "").is_empty(), "it is out");
    assert_eq!(rig.input("PressIn", ""), ["OnPressed"]);
    assert!(rig.input("Press", "").is_empty(), "it moves");
    assert_eq!(rig.run(0.5), ["OnIn"]);
    assert!(rig.input("PressIn", "").is_empty(), "it is in");
    assert_eq!(rig.input("PressOut", ""), ["OnPressed"]);
    assert_eq!(rig.run(0.5), ["OnOut"]);
}

#[test]
fn a_hit_pushes_a_button_that_takes_it() {
    let hit = |keys: &[(&str, &str)]| {
        let mut rig = Rig::new("func_button", keys);
        assert!(rig.scene.hit_button(&rig.world, 0, PLAYER));
        rig.fired()
    };
    assert_eq!(hit(&[("spawnflags", "512")]), ["OnDamaged", "OnPressed"]);
    assert_eq!(hit(&[("health", "1")]), ["OnDamaged", "OnPressed"]);
    assert_eq!(hit(&[("spawnflags", "1024")]), ["OnDamaged"]);
    assert_eq!(hit(&[("spawnflags", "2560")]), ["OnDamaged"], "locked");
    let lever = &button("func_rot_button", &[]).entities[0];
    assert!(!takes_damage(lever));
    assert!(takes_damage(
        &button("func_rot_button", &[("health", "1")]).entities[0]
    ));
    assert!(!takes_damage(
        &button("momentary_rot_button", &[("health", "1")]).entities[0]
    ));
}

#[test]
fn the_player_pushes_it_by_walking_against_it() {
    for (flags, pushed) in [("256", true), ("1024", false)] {
        let mut rig = Rig::new("func_button", &[("spawnflags", flags)]);
        rig.feet = Vec3::new(-24.03, 0., -36.);
        assert_eq!(rig.run(TICK) == ["OnPressed"], pushed, "{flags}");
        let mut away = Rig::new("func_button", &[("spawnflags", flags)]);
        away.feet = Vec3::new(-26., 0., -36.);
        assert!(away.run(0.3).is_empty());
    }
}

#[test]
fn an_undrawn_button_is_still_solid() {
    let rig = Rig::new("func_button", &[("rendermode", "10")]);
    assert!(rig.scene.states[0].collides());
}

#[test]
fn a_lever_turns_about_its_axis() {
    let turned = |flags: &str| {
        let keys = [
            ("spawnflags", flags),
            ("distance", "90"),
            ("speed", "90"),
            ("wait", "-1"),
        ];
        let mut rig = Rig::new("func_rot_button", &keys);
        rig.press();
        assert_eq!(rig.run(1.1), ["OnPressed", "OnIn"]);
        rig.scene.states[0].rotation
    };
    let near = |a: glam::Quat, b: glam::Quat| assert!(a.angle_between(b) < 1e-2, "{a} {b}");
    let quarter = std::f32::consts::FRAC_PI_2;
    near(turned("1024"), glam::Quat::from_rotation_z(quarter));
    near(turned("1026"), glam::Quat::from_rotation_z(-quarter));
    near(turned("1088"), glam::Quat::from_rotation_x(quarter));
    near(turned("1152"), glam::Quat::from_rotation_y(quarter));
}

const WHEEL: &[(&str, &str)] = &[("spawnflags", "1056"), ("distance", "100"), ("speed", "50")];

#[test]
fn a_wheel_turns_while_it_is_held_and_tells_its_place() {
    let mut rig = Rig::new("momentary_rot_button", WHEEL);
    assert_eq!(rig.hold(1.), ["OnPressed"]);
    assert!((rig.fraction() - 0.5).abs() < 0.03, "{}", rig.fraction());
    let sent = rig.positions();
    assert!(sent.len() > 50 && sent.is_sorted());
    assert_eq!(rig.run(0.3), ["OnUnpressed"]);
    let stopped = rig.fraction();
    assert!((stopped - 0.55).abs() < 0.04, "{stopped}");
    assert!((rig.positions().last().unwrap() - stopped).abs() < 1e-5);
    // Each hold turns it the other way.
    assert_eq!(rig.hold(0.3), ["OnPressed"]);
    assert!(rig.fraction() < stopped);
    rig.run(0.3);
    let ends = rig.hold(3.);
    assert_eq!(rig.fraction(), 1.);
    assert_eq!(ends[..2], ["OnPressed", "OnFullyClosed"]);
    assert_eq!(rig.positions().last(), Some(&1.));
}

#[test]
fn a_wheel_with_a_return_speed_turns_back() {
    let keys = [
        ("spawnflags", "1024"),
        ("distance", "100"),
        ("speed", "50"),
        ("returnspeed", "100"),
    ];
    let mut rig = Rig::new("momentary_rot_button", &keys);
    rig.hold(1.);
    assert!(rig.fraction() > 0.4);
    rig.run(1.5);
    assert_eq!(rig.fraction(), 0.);
    assert_eq!(rig.positions().last(), Some(&0.));
}

#[test]
fn set_position_turns_a_wheel_exactly_there() {
    let mut rig = Rig::new("momentary_rot_button", WHEEL);
    rig.scene.send(0, "SetPosition", "0.35");
    assert_eq!(rig.run(1.), ["OnReachedPosition"]);
    assert_eq!(rig.fraction(), 0.35);
    assert_eq!(rig.positions().last(), Some(&0.35));
    rig.scene.send(0, "SetPosition", "1");
    assert_eq!(rig.run(2.), ["OnFullyClosed", "OnReachedPosition"]);
    rig.scene.send(0, "SetPosition", "0");
    assert_eq!(rig.run(3.), ["OnFullyOpen", "OnReachedPosition"]);
    rig.scene.send(0, "SetPositionImmediately", "0.5");
    assert!(rig.run(0.1).is_empty());
    assert_eq!(rig.fraction(), 0.5);
}

#[test]
fn a_locked_wheel_jiggles_and_stays() {
    let keys = [
        ("spawnflags", "11264"),
        ("distance", "100"),
        ("speed", "100"),
    ];
    let mut rig = Rig::new("momentary_rot_button", &keys);
    rig.press();
    assert_eq!(rig.fired(), ["OnUseLocked"]);
    let mut widest = 0_f32;
    for _ in 0..40 {
        rig.scene.tick(&rig.world, FAR, TICK);
        widest = widest.max(rig.fraction());
    }
    assert!((widest - 0.02).abs() < 1e-4, "{widest}");
    assert_eq!(rig.fraction(), 0.);
    assert!(rig.positions().is_empty(), "it does not tell of a jiggle");
    rig.input("Unlock", "");
    rig.run(0.5);
    assert_eq!(rig.hold(0.3)[0], "OnPressed");
    rig.input("Disable", "");
    rig.run(1.);
    assert!(rig.hold(0.3).is_empty());
}

#[test]
fn a_button_that_is_off_sparks() {
    let mut rig = Rig::new("func_button", &[("spawnflags", "5120")]);
    rig.run(5.);
    let sparks = rig.sounds().iter().filter(|s| *s == "DoSpark").count();
    assert!((3..=40).contains(&sparks), "{sparks}");
}

#[test]
fn the_pellets_of_one_shot_are_one_push() {
    let mut rig = Rig::new("func_button", &[("spawnflags", "545")]);
    for shot in [
        ["OnDamaged", "OnPressed", "OnIn"],
        ["OnDamaged", "OnPressed", "OnOut"],
    ] {
        for _ in 0..12 {
            rig.scene.hit_button(&rig.world, 0, PLAYER);
        }
        assert_eq!(rig.fired(), shot);
        rig.run(0.5);
    }
}

#[test]
fn a_player_who_stays_against_it_pushes_it_once() {
    let mut rig = Rig::new("func_button", &[("spawnflags", "289")]);
    for _ in 0..2 {
        rig.feet = Vec3::new(-24.03, 0., -36.);
        assert_eq!(rig.run(1.)[0], "OnPressed");
        assert!(rig.run(1.).is_empty());
        rig.feet = FAR;
        rig.run(0.1);
    }
}

#[test]
fn the_use_input_needs_the_flag_of_a_sliding_button() {
    for (class, flags, works) in [
        ("func_button", "512", false),
        ("func_button", "1024", true),
        ("func_rot_button", "0", true),
    ] {
        let mut rig = Rig::new(class, &[("spawnflags", flags), ("distance", "90")]);
        assert_eq!(rig.input("Use", "").is_empty(), !works, "{class} {flags}");
    }
}
