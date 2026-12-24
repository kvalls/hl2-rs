use super::*;

fn hl2(now: f64) -> Context {
    Context {
        suit: true,
        infinite_aux_power: false,
        now,
    }
}

/// Runs `seconds` of 15 ms frames.
fn run(light: &mut Flashlight, from: f64, seconds: f64, context: impl Fn(f64) -> Context) -> f64 {
    let mut now = from;
    while now < from + seconds - 1e-9 {
        now += 0.015;
        light.update(0.015, context(now));
    }
    now
}

#[test]
fn impulse_100_toggles_with_sounds_and_needs_the_suit() {
    let mut light = Flashlight::default();
    light.toggle(Context {
        suit: false,
        ..hl2(0.)
    });
    assert!(!light.on, "no suit, no flashlight");
    light.toggle(hl2(0.));
    assert!(light.on && !light.suit_power.active());
    light.toggle(hl2(1.));
    assert!(!light.on);
    assert_eq!(light.sounds, [SOUND_ON, SOUND_OFF]);
    light.set_enabled(false);
    light.toggle(hl2(2.));
    assert!(!light.on, "disabled");
}

#[test]
fn the_light_sits_below_the_eye_and_pulls_back_from_near_walls() {
    let basis = (Vec3::new(0., 0., 64.), Vec3::X, Vec3::NEG_Y, Vec3::Z);
    let clear: Trace = &|_, _| 1.;
    let mut placer = Placer::default();
    placer.turn_on();
    let light = placer.place(basis, clear, (100., 0.));
    assert!(
        (light.origin.z - 44.).abs() < 1.,
        "20 below the eye: {}",
        light.origin
    );
    assert_eq!(
        (light.fov, light.far, light.attenuation),
        (45., 750., [0., 100., 0.])
    );
    // A wall 50 units ahead: the origin eases back toward 78 units behind it.
    let wall: Trace = &|from, to| {
        if to.x > from.x {
            ((50. - from.x) / (to.x - from.x)).clamp(0., 1.)
        } else {
            1.
        }
    };
    let mut placer = Placer::default();
    let mut light = placer.place(basis, wall, (100., 0.));
    for _ in 0..60 {
        light = placer.place(basis, wall, (100., 0.));
    }
    assert!(light.origin.x < -70., "{}", light.origin);
    assert!(light.near > 70.);
}

#[test]
fn low_power_narrows_and_flickers() {
    assert_eq!(flicker(50., 0.), (LINEAR, FOV));
    let (linear, fov) = flicker(8., 1.);
    assert!((linear - LINEAR).abs() <= 1.5 && fov == FOV);
    let (_, fov) = flicker(1., 1.);
    assert!(fov < FOV - 10.);
}

#[test]
fn sprint_drains_only_while_moving_and_needs_a_new_press_after_exhaustion() {
    let mut light = Flashlight::default();
    let mut context = Context {
        suit: true,
        ..Default::default()
    };
    assert!(light.sprint(true, true, false, 0.));
    light.update(1., context);
    assert_eq!(light.suit_power.power, 100.);
    assert_eq!(light.sounds, [SPRINT_START]);

    assert!(light.sprint(true, true, true, 0.));
    context.now = 8.;
    light.update(8., context);
    assert_eq!(light.suit_power.power, 0.);
    assert!(!light.sprint(true, true, true, 8.));
    assert!(!light.sprint(false, true, false, 8.));
    assert!(!light.sprint(true, true, true, 8.));
    assert_eq!(light.sounds, [SPRINT_START, SPRINT_NO_POWER]);

    context.now = 8.25;
    light.update(0.25, context);
    assert_eq!(light.suit_power.power, 0.);
    context.now = 9.5;
    light.update(1., context);
    assert_eq!(light.suit_power.power, 12.5);
    assert!(!light.sprint(true, true, true, 9.5));
    assert!(!light.sprint(false, true, false, 9.5));
    assert!(light.sprint(true, true, true, 9.5));
}

#[test]
fn the_flashlight_drains_its_own_battery_in_90_seconds_and_recharges_in_two() {
    let mut light = Flashlight::default();
    light.turn_on(hl2(0.));
    let mut now = run(&mut light, 0., 9., hl2);
    assert!((light.battery - 90.).abs() < 0.1);
    assert_eq!(light.suit_power.power, 100., "suit power is untouched");
    while light.on && now < 120. {
        now = run(&mut light, now, 0.015, hl2);
    }
    assert!((now - 90.).abs() < 0.2, "off when empty: {now}");
    assert_eq!(light.sounds, [SOUND_ON, SOUND_OFF]);
    run(&mut light, now, 2.1, hl2);
    assert_eq!(light.battery, 100.);
}

#[test]
fn sprint_and_the_flashlight_do_not_share_power() {
    let mut light = Flashlight::default();
    light.turn_on(hl2(0.));
    assert!(light.sprint(true, true, true, 0.));
    light.update(1., hl2(1.));
    assert!((light.suit_power.power - 87.5).abs() < 1e-3);
    assert!((light.battery - 98.8889).abs() < 1e-3);
    let now = run(&mut light, 1., 7.2, hl2);
    assert_eq!(light.suit_power.power, 0.);
    assert!(light.on, "an exhausted sprint leaves the light on");
    // Sprint ends: suit power recharges after half a second while the light still burns.
    let now = run(&mut light, now, 2., hl2);
    assert!(light.on && light.suit_power.power > 10., "{now}");
}

#[test]
fn suit_power_recharges_half_a_second_after_the_last_device_and_off_costs_a_tenth_of_the_rate() {
    let mut light = Flashlight::default();
    assert!(light.sprint(true, true, true, 0.));
    let now = run(&mut light, 0., 3., hl2);
    let before = light.suit_power.power;
    assert!(!light.sprint(false, true, true, now));
    let after_off = light.suit_power.power;
    assert!((after_off - (before - 1.25)).abs() < 1e-3);
    let now = run(&mut light, now, 0.45, hl2);
    assert_eq!(
        light.suit_power.power, after_off,
        "no recharge within 0.5 s"
    );
    run(&mut light, now, 1., hl2);
    assert!(light.suit_power.power > after_off + 10.);
}

#[test]
fn infinite_aux_power_halts_suit_and_battery_drain() {
    let infinite = |now| Context {
        infinite_aux_power: true,
        ..hl2(now)
    };
    let mut light = Flashlight::default();
    light.turn_on(infinite(0.));
    assert!(light.sprint(true, true, true, 0.));
    run(&mut light, 0., 60., infinite);
    assert!(light.on);
    assert_eq!((light.suit_power.power, light.battery), (100., 100.));
}
