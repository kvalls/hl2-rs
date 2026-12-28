//! A scripted_sequence's next script (SDK scripted.cpp SequenceDone, PostIdleDone).
use super::*;
use modkit_core::{
    animation::{Clip, Rig},
    ModelInstance,
};

fn clip(frames: usize) -> Clip {
    Clip {
        layer: Default::default(),
        events: Vec::new(),
        fps: 30.,
        looping: false,
        frames: vec![vec![]; frames],
    }
}

/// `entities`, of which the third is an actor with the sequences play, other and post.
fn with_actor(entities: Vec<Entity>) -> World {
    World {
        entities,
        model_instances: vec![ModelInstance {
            background: false,
            model: "actor.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "npc_citizen".into(),
            solid: true,
            solid_mode: None,
            entity: Some(2),
            look: String::new(),
        }],
        rigs: BTreeMap::from([(
            "actor.mdl#0".into(),
            Rig {
                clips: BTreeMap::from([
                    ("play".into(), clip(31)),
                    ("other".into(), clip(31)),
                    ("post".into(), clip(61)),
                ]),
                ..Default::default()
            },
        )]),
        ..Default::default()
    }
}

/// d1_trainstation_01's pacer: ss_pace_1 and ss_pace_2 name each other as the next script.
/// When the first ends, its post idle is skipped and the second takes the actor at once; the
/// first's OnPostIdleEndSequence still fires.
#[test]
fn a_finished_script_hands_its_actor_to_the_next_script() {
    let script = |name: &str, next: &str, play: &str| {
        entity(
            "scripted_sequence",
            name,
            &[
                ("m_iszEntity", "actor"),
                ("m_iszPlay", play),
                ("m_iszPostIdle", "post"),
                ("m_iszNextScript", next),
                ("spawnflags", "116"),
            ],
        )
    };
    let mut first = script("first", "second", "play");
    first.properties.extend([
        ("OnEndSequence".into(), "result,SetValue,1,0,-1".into()),
        ("OnPostIdleEndSequence".into(), "result,Add,10,0,-1".into()),
    ]);
    let w = with_actor(vec![
        first,
        script("second", "first", "other"),
        entity("npc_citizen", "actor", &[]),
        entity("math_counter", "result", &[]),
    ]);
    let mut s = Scene::new(&w);
    s.send(0, "BeginSequence", "");
    s.tick(&w, Vec3::ZERO, 0.015);
    assert_eq!(s.states[2].scripted_by, Some(0));
    s.tick(&w, Vec3::ZERO, 1.1);
    s.tick(&w, Vec3::ZERO, 0.015);
    // The second script plays at once: no post idle in between.
    assert_eq!(s.states[2].scripted_by, Some(1));
    assert_eq!(s.states[2].animation, "other");
    assert_eq!(s.states[3].value, 11.);
    // And hands the actor back to the first when it ends.
    s.tick(&w, Vec3::ZERO, 1.1);
    s.tick(&w, Vec3::ZERO, 0.015);
    assert_eq!(s.states[2].scripted_by, Some(0));
    assert_eq!(s.states[2].animation, "play");
}

/// d1_trainstation_01's cafeteria: a template makes the pacer with his two scripts and begins the
/// first a tenth of a second later. That one also starts on spawn, which thinks after a second:
/// the think is replaced by the input, and he does not wait on the mark for another one.
#[test]
fn a_script_that_begins_before_its_think_from_the_spawn_does_not_wait() {
    let script = |name: &str, next: &str, play: &str, flags: &str| {
        entity(
            "scripted_sequence",
            name,
            &[
                ("m_iszEntity", "actor"),
                ("m_iszIdle", "post"),
                ("m_iszPlay", play),
                ("m_iszNextScript", next),
                ("spawnflags", flags),
            ],
        )
    };
    for begins in [false, true] {
        let w = with_actor(vec![
            script("first", "second", "play", "116"),
            script("second", "first", "other", "100"),
            entity("npc_citizen", "actor", &[]),
        ]);
        let mut s = Scene::new(&w);
        s.start_scripts_on_spawn(&w);
        if begins {
            s.send_named("first", "BeginSequence", "", 0.1);
        }
        let mut seen = Vec::new();
        for _ in 0..250 {
            s.tick(&w, Vec3::ZERO, 0.015);
            let now = s.states[2].animation.clone();
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        if begins {
            // Play, then in turn; 3.75 s hold three of them.
            assert_eq!(seen[1..4], ["play", "other", "play"], "{seen:?}");
        } else {
            assert_eq!(seen[1..], ["post"], "he waits for BeginSequence: {seen:?}");
        }
    }
}

/// d1_trainstation_02's spread cop: a script that is not repeatable is gone once it is done, and
/// a second BeginSequence finds nothing. One with a looping post idle holds its actor for good.
#[test]
fn a_one_time_script_removes_itself() {
    for (flags, post, runs, gone) in [
        ("0", "", 1., true),
        ("0", "post", 1., true),
        ("4", "", 2., false),
        ("256", "post", 1., false),
    ] {
        let mut script = entity(
            "scripted_sequence",
            "script",
            &[
                ("m_iszEntity", "actor"),
                ("m_iszPlay", "play"),
                ("m_iszPostIdle", post),
                ("spawnflags", flags),
            ],
        );
        let ended = ("OnEndSequence".into(), "result,Add,1,0,-1".into());
        script.properties.push(ended);
        let w = with_actor(vec![
            script,
            entity("math_counter", "result", &[]),
            entity("npc_citizen", "actor", &[]),
        ]);
        let mut s = Scene::new(&w);
        let run = |s: &mut Scene, seconds: f32| {
            for _ in 0..(seconds / 0.015) as usize {
                s.tick(&w, Vec3::ZERO, 0.015);
            }
        };
        s.send(0, "BeginSequence", "");
        run(&mut s, 4.);
        if flags != "256" {
            s.send(0, "BeginSequence", "");
            run(&mut s, 4.);
        }
        assert_eq!(
            (s.states[1].value, s.states[0].killed),
            (runs, gone),
            "{flags} {post}"
        );
    }
}
