use super::{
    Impact, Strike, Thumper, Update, AMBIENT, CLASS, DUST, HIT, LARGE_HIT, SHUTDOWN, SOUNDS,
    STARTUP,
};
use crate::ai::conditions::COND_HEAR_THUMPER;
use crate::ai::senses::{listen, sound, SoundEnt};
use crate::screen_shake::ScreenShakes;
use crate::sounds::{entity_emitter, PatchOp};
use glam::Vec3;
use modkit_core::animation::{Clip, ClipEvent};
use modkit_core::Entity;
use std::time::Duration;

const ID: usize = 7;
const ORIGIN: Vec3 = Vec3::new(1., 2., 3.);

fn prop(scale: &str, radius: &str, rate: f32) -> Thumper {
    let entity = Entity {
        properties: [
            ("classname", CLASS),
            ("origin", "1 2 3"),
            ("dustscale", scale),
            ("EffectRadius", radius),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect(),
    };
    Thumper::spawn(ID, &entity, Duration::ZERO, rate).unwrap()
}

fn step(prop: &mut Thumper, clip: Option<&Clip>) -> Update {
    prop.think(prop.next_think(), clip).unwrap()
}

#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn owned_coast_thumpers_strike_once_per_idle_cycle() {
    let root = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
    let wanted = ["idle".to_owned()].into();
    for (map, frames, hit) in [("d2_coast_03", 86, HIT), ("d2_coast_12", 87, LARGE_HIT)] {
        let entities =
            source_assets::bsp::read_entities(&root.join(format!("hl2/maps/{map}.bsp"))).unwrap();
        let (id, entity) = entities
            .iter()
            .enumerate()
            .find(|(_, e)| e.class() == CLASS)
            .unwrap();
        let rig =
            source_assets::animation::load(&vfs, entity.get("model").unwrap(), &wanted).unwrap();
        assert!(rig.attachment(super::HAMMER).is_some());
        let idle = &rig.clips["idle"];
        assert!(idle.looping);
        assert_eq!(idle.frames.len(), frames);
        let mut prop = Thumper::spawn(id, entity, Duration::ZERO, 1.).unwrap();
        let mut strikes = Vec::new();
        // The first step advances by 0.2 s, then each think advances by 0.1 s.
        // Six seconds crosses the two strike events and both clip wraps.
        for _ in 0..59 {
            let update = step(&mut prop, Some(idle));
            for strike in update.strikes {
                assert_eq!(names(strike), [DUST, hit]);
                strikes.push(update.elapsed);
            }
        }
        assert_eq!(strikes.len(), 2, "{map} at {strikes:?}");
        for (cycle, at) in strikes.into_iter().enumerate() {
            let due = cycle as f32 * idle.duration() + 83. / 30.;
            assert!((due..=due + 0.1).contains(&at), "{map} due {due} at {at}");
        }
    }
}

fn clip(frames: usize, cycle: f32) -> Clip {
    Clip {
        frames: vec![Vec::new(); frames],
        fps: 30.,
        looping: true,
        layer: Default::default(),
        events: vec![ClipEvent {
            cycle,
            id: 0,
            flags: 0,
            name: "AE_THUMPER_THUMP".into(),
            options: String::new(),
        }],
    }
}

fn first_strike(scale: &str, radius: &str, rate: f32) -> Strike {
    let mut prop = prop(scale, radius, rate);
    let update = step(&mut prop, Some(&clip(31, 0.1)));
    assert_eq!(update.strikes.len(), 1);
    update.strikes[0]
}

fn names(strike: Strike) -> Vec<String> {
    strike.sounds().map(|request| request.name).collect()
}

#[test]
fn the_first_think_starts_at_full_pitch_without_changing_the_rate() {
    let mut prop = prop("", "", 0.5);
    assert_eq!(prop.next_think(), Duration::from_secs(1));
    assert!(prop.think(Duration::from_millis(999), None).is_none());
    let motor = step(&mut prop, None).motor.unwrap();
    assert_eq!(prop.rate(), 0.5);
    assert_eq!(
        motor.patch,
        Some(PatchOp::Play {
            volume: 1.,
            pitch: 100.
        })
    );
    assert_eq!(motor.emitter, Some(entity_emitter(ID)));
    assert_eq!(motor.origin, Some(ORIGIN));
    assert_eq!(motor.name, AMBIENT);
    assert_eq!(motor.channel, None);
    assert_eq!(prop.next_think(), Duration::from_millis(1100));
    let pitch = step(&mut prop, None).motor.unwrap();
    assert_eq!(
        pitch.patch,
        Some(PatchOp::Pitch {
            pitch: 52.,
            seconds: 0.
        })
    );
    assert_eq!(pitch.emitter, motor.emitter);
    assert_eq!(pitch.name, motor.name);
    assert_eq!(pitch.channel, None);
}

#[test]
fn disabling_at_spawn_switches_the_repellant_before_the_motor_slows() {
    let mut prop = prop("256", "760", 0.5);
    assert_eq!(prop.repellant(), Some((ORIGIN, 760.)));
    assert_eq!(prop.set_enabled(false).name, SHUTDOWN);
    assert!(prop.repellant().is_none());
    step(&mut prop, None);
    assert_eq!(prop.rate(), 0.5);
    step(&mut prop, None);
    assert_eq!(prop.rate(), 0.48);
    assert_eq!(prop.set_enabled(true).name, STARTUP);
    assert_eq!(prop.repellant(), Some((ORIGIN, 760.)));
    step(&mut prop, None);
    assert_eq!(prop.rate(), 0.5);
}

#[test]
fn repeated_inputs_still_signal_and_the_patch_is_destroyed_only_after_startup() {
    assert!(prop("", "", 0.).remove().is_none());
    let mut prop = prop("", "", 0.);
    for _ in 0..2 {
        let start = prop.set_enabled(true);
        assert_eq!(start.name, STARTUP);
        assert_eq!(start.origin, Some(ORIGIN));
    }
    step(&mut prop, None);
    let end = prop.remove().unwrap();
    assert_eq!(end.name, AMBIENT);
    assert_eq!(end.patch, Some(PatchOp::Destroy));
}

#[test]
fn both_stops_bound_the_rate_and_idle_pitch_needs_no_updates() {
    let mut prop = prop("", "", 1.);
    step(&mut prop, None);
    assert!(step(&mut prop, None).motor.is_none());
    prop.set_enabled(false);
    for _ in 0..55 {
        step(&mut prop, None);
    }
    assert_eq!(prop.rate(), 0.);
    let stopped = step(&mut prop, Some(&clip(31, 0.1)));
    assert!(stopped.strikes.is_empty() && stopped.motor.is_none());
    prop.set_enabled(true);
    for _ in 0..55 {
        step(&mut prop, None);
    }
    assert_eq!(prop.rate(), 1.);
    assert!(step(&mut prop, None).motor.is_none());
}

#[test]
fn a_late_think_caps_the_animation_step_and_schedules_from_now() {
    let mut prop = prop("", "", 1.);
    let idle = clip(31, 0.2);
    let now = Duration::from_secs(4);
    let update = prop.think(now, Some(&idle)).unwrap();
    assert_eq!(update.elapsed, 0.2);
    assert_eq!(update.strikes.len(), 1);
    assert_eq!(prop.next_think(), Duration::from_millis(4100));
    assert!(prop.think(now, Some(&idle)).is_none());
    assert!(step(&mut prop, Some(&idle)).strikes.is_empty());
}

#[test]
fn both_coast_idle_lengths_strike_once_per_loop_and_leave_top_audio_to_the_rig() {
    let top = "coast.thumper_top";
    assert!(!SOUNDS.contains(&top));
    // Both models strike on frame 83. The extra frame shifts the second strike.
    for (frames, second) in [(86, 54), (87, 55)] {
        let end = (frames - 1) as f32;
        let mut idle = clip(frames, 83. / end);
        idle.events.push(ClipEvent {
            cycle: 69. / end,
            id: 0,
            flags: 0,
            name: "AE_CL_PLAYSOUND".into(),
            options: top.into(),
        });
        let mut prop = prop("Small Thumper", "1000", 1.);
        let mut hits = Vec::new();
        for tick in 0..=56 {
            for strike in step(&mut prop, Some(&idle)).strikes {
                assert_eq!(names(strike), [DUST, HIT]);
                hits.push(tick);
            }
        }
        assert_eq!(hits, [26, second]);
    }
}

#[test]
fn the_hit_threshold_uses_the_rate_before_spinning_down() {
    let mut prop = prop("256", "1000", 0.7);
    prop.set_enabled(false);
    let idle = clip(31, 0.2);
    assert!(step(&mut prop, Some(&idle)).strikes.is_empty());
    let hit = step(&mut prop, Some(&idle)).strikes[0];
    assert!(prop.rate() < 0.7);
    assert_eq!(hit.output(), Some("OnThumped"));
    assert_eq!(names(hit), [DUST, LARGE_HIT]);
    let slow = first_strike("256", "1000", 0.7_f32.next_down());
    assert!(slow.output().is_none());
    assert_eq!(names(slow), [DUST]);
}

#[test]
fn small_coast_text_and_zero_use_the_default_scale_and_radius() {
    for scale in ["Small Thumper", "0", ""] {
        let strike = first_strike(scale, "0", 1.);
        assert_eq!(names(strike), [DUST, HIT]);
        let impact = strike.impact(Some(Vec3::ZERO)).unwrap();
        assert_eq!(impact.dust_scale, 128.);
        assert_eq!(impact.shake.3, 1000.);
    }
}

#[test]
fn only_dust_and_shake_need_the_hammer_and_they_scale_with_speed() {
    let strike = first_strike("256", "801", 0.5);
    assert_eq!(strike.impact(None), None);
    let mut sounds = SoundEnt::default();
    strike.alert(&mut sounds);
    assert_eq!(sounds.sounds[0].volume, 400.);
    let hammer = Vec3::new(100., 200., 300.);
    let impact = strike.impact(Some(hammer)).unwrap();
    assert_eq!(
        impact,
        Impact {
            origin: hammer,
            dust_scale: 128.,
            shake: (5., 0.5, 0.25, 400.5),
        }
    );
    let mut shakes = ScreenShakes::default();
    shakes.start(impact.origin, impact.shake, hammer - Vec3::Z * 36., 1.);
    assert_ne!(shakes.applied(1.1), (Vec3::ZERO, 0.));
    assert_eq!(shakes.applied(1.3), (Vec3::ZERO, 0.));
}

#[test]
fn absent_hammer_keeps_spatial_cues_and_an_ai_sound_at_the_prop() {
    let strike = first_strike("256", "600", 1.);
    assert!(strike.impact(None).is_none());
    assert_eq!(names(strike), [DUST, LARGE_HIT]);
    for cue in strike.sounds() {
        assert_eq!(cue.emitter, Some(entity_emitter(ID)));
        assert_eq!(cue.origin, Some(ORIGIN));
        assert_eq!(cue.channel, None);
    }
    let mut sounds = SoundEnt::default();
    strike.alert(&mut sounds);
    let hears = |sounds: &SoundEnt, distance: f32| {
        let ear = ORIGIN + Vec3::X * distance;
        listen(ear, 4, sound::THUMPER, sounds, |_| true)
            .0
            .has(COND_HEAR_THUMPER)
    };
    assert!(hears(&sounds, 600.));
    assert!(!hears(&sounds, 601.));
    assert_eq!(sounds.sounds[0].owner, Some(ID));
    sounds.purge(2.49);
    assert!(hears(&sounds, 100.));
    sounds.purge(2.5);
    assert!(!hears(&sounds, 100.));
}
