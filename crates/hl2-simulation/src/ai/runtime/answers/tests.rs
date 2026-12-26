use super::super::helicopters::tests::{entity, owned_map, Rig};
use super::*;
use crate::ai::ally_speech::AllySpeech;
use glam::Vec3;
use source_assets::scenes::{Actor, ChoreoScene, EventType};

/// The first maps' citizens with their scenes, gestures and the AI that keeps them busy.
fn owned(name: &str) -> Rig {
    let root = source_assets::install::discover().unwrap();
    let vfs = Vfs::mount(&root).unwrap();
    let mut world = owned_map(name);
    source_assets::models::append_models(&mut world, &vfs);
    let mut scene = Scene::new(&world);
    scene.load_choreography(&world, &vfs).unwrap();
    let controller = crate::actors::prepare_npcs(&mut world, &vfs, name, 0, &scene);
    let started = std::time::Instant::now();
    let ai = AiRuntime::load(&mut world, &vfs);
    println!("== {name}: answers loaded in {:?}", started.elapsed());
    for (key, wanted) in ai.answer_clips(&world) {
        let clips = &world.rigs[&key].clips;
        let missing: Vec<_> = wanted.iter().filter(|c| !clips.contains_key(*c)).collect();
        println!("{key}: {} clips, missing {missing:?}", wanted.len());
    }
    let mut r = Rig::new(world);
    (r.controller, r.scene, r.ai) = (controller, scene, ai);
    r.ai.enabled = true;
    r
}

/// Uses `id` from in front of him.
fn use_him(r: &mut Rig, id: usize) {
    let at = r.scene.states[id].origin;
    r.player.feet = at + Vec3::X * 60.;
    r.player.facing = Vec3::NEG_X;
    let Rig {
        world,
        scene,
        physics,
        ai,
        player,
        ..
    } = r;
    assert!(ai.player_used(id, world, scene, physics, *player));
}

#[test]
fn a_used_citizen_answers_and_tells_the_map() {
    let world = World {
        entities: vec![
            entity(&[("classname", "worldspawn")]),
            entity(&[
                ("classname", "npc_citizen"),
                ("targetname", "man"),
                ("spawnflags", "1048576"),
                ("origin", "0 0 0"),
                ("ResponseContext", "customs_queue:1"),
                ("OnPlayerUse", "used,Add,1,0,-1"),
                ("OnDenyCommanderUse", "denied,Add,1,0,-1"),
            ]),
            entity(&[("classname", "math_counter"), ("targetname", "used")]),
            entity(&[("classname", "math_counter"), ("targetname", "denied")]),
        ],
        ..Default::default()
    };
    let mut r = Rig::new(world);
    r.ai.ally = AllySpeech::with_rules(
        r#"
criterion "Use" "Concept" "TLK_USE" required
criterion "Hit" "Concept" "TLK_PLYR_PHYSATK" required
criterion "Queue" "customs_queue" "1" required
response Queue
{
	scene "queue.vcd"
}
response Hit
{
	speak "hit"
}
rule Queue
{
	criteria Use Queue
	applycontext "customs_queue:0"
	response Queue
}
rule Hit
{
	criteria Hit
	response Hit
}
"#,
        &["queue.vcd"],
    );
    r.run(0.3, |_| {});
    use_him(&mut r, 1);
    assert_eq!(r.scene.spoken_scene(1), Some("queue.vcd"));
    r.run(5., |_| {});
    let count = |r: &Rig, id: usize| r.scene.states[id].value;
    assert_eq!((count(&r, 2), count(&r, 3)), (1., 1.));
    // The answer changed his context: the rule has nothing more for him.
    use_him(&mut r, 1);
    assert_eq!(r.scene.spoken_scene(1), None);
    r.run(0.1, |_| {});
    assert_eq!((count(&r, 2), count(&r, 3)), (2., 2.));
    r.heard.clear();
    (r.ai).hit_by_player_thrown_object(1, usize::MAX, &r.world, &mut r.scene);
    r.run(0.3, |_| {});
    assert!(r.heard.iter().any(|s| s.name == "hit"));
}

/// A scene in which `actor` may say something of his own from one second on, for three.
fn listening(actor: &str) -> ChoreoScene {
    let mut scene = ChoreoScene::of_gesture("permit");
    scene.actors.push(Actor {
        name: actor.to_owned(),
        channels: Vec::new(),
    });
    let event = &mut scene.events[0];
    (event.kind, event.actor) = (EventType::PermitResponses, Some(0));
    (event.start, event.end) = (1., Some(4.));
    scene
}

#[test]
fn an_actor_remarks_on_what_happens_only_where_his_scene_leaves_time() {
    let world = World {
        entities: vec![
            entity(&[("classname", "worldspawn")]),
            entity(&[("classname", "npc_kleiner"), ("targetname", "kleiner")]),
            entity(&[
                ("classname", "logic_choreographed_scene"),
                ("targetname", "lab"),
            ]),
        ],
        ..Default::default()
    };
    let mut r = Rig::new(world);
    r.ai.ally = AllySpeech::with_rules(
        r#"
criterion "Fell" "Concept" "PhysKnockedOver" required
response Fell
{
	scene "careful.vcd"
}
rule Fell
{
	criteria Fell
	classname npc_kleiner required
	response Fell
}
"#,
        &["careful.vcd"],
    );
    r.scene
        .install_choreography(2, std::sync::Arc::new(listening("kleiner")));
    let asked = |r: &mut Rig, wait: f64| {
        r.run(wait, |_| {});
        (r.scene).send_named("lab", "InterjectResponse", "PhysKnockedOver", 0.);
        r.run(0.1, |_| {});
        r.scene.spoken_scene(1).is_some()
    };
    assert!(!asked(&mut r, 0.1), "no scene runs");
    r.scene.send_named("lab", "Start", "", 0.);
    assert!(!asked(&mut r, 0.5), "not yet");
    assert!(asked(&mut r, 1.));
    assert!(!asked(&mut r, 1.6), "too late for a line of a second");
}

/// Kleiner's lab: what falls over is remarked on by whoever may speak.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_lab_remarks_on_what_falls_over() {
    let mut r = owned("d1_trainstation_05");
    println!("{} cues", r.ai.speech_cues().len());
    let mut said = Vec::new();
    for name in ["lab01_lcs", "lab02_lcs", "lab03a_lcs", "lab04_lcs"] {
        let id = r.named(name);
        r.scene.send_named(name, "Start", "", 0.);
        let started = r.scene.time;
        for _ in 0..60 {
            r.run(1., |_| {});
            // Alyx has each of her five remarks once, and those she has no time for are gone too.
            let actors = 0..r.world.entities.len();
            if !actors.clone().any(|id| r.scene.permits_answer(id, 3.)) {
                continue;
            }
            (r.scene).send_named(name, "InterjectResponse", "PhysKnockedOver", 0.);
            r.run(0.1, |_| {});
            for actor in actors {
                if let Some(path) = r.scene.spoken_scene(actor) {
                    let at = r.scene.time - started;
                    println!("{name} {at:.1}: {} {path}", r.world.entities[actor].class());
                    said.push(path.to_owned());
                }
            }
        }
        r.scene.send_named(name, "Cancel", "", 0.);
        println!("{id}: {:?}", r.ai.diagnostics.ally_speech);
    }
    assert!(said.iter().any(|path| path.contains("kl_response")));
    assert!(said.iter().any(|path| path.contains("al_response")));
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_citizens_answer_the_player() {
    for map in [
        "d1_trainstation_01",
        "d1_trainstation_02",
        "d1_trainstation_03",
        "d1_canals_01",
    ] {
        let mut r = owned(map);
        println!("== {map}: {} cues", r.ai.speech_cues().len());
        r.run(1., |_| {});
        let people: Vec<usize> = (r.world.entities.iter().enumerate())
            .filter(|(id, e)| e.class() == "npc_citizen" && !r.scene.states[*id].killed)
            .map(|(id, _)| id)
            .collect();
        for id in people {
            let before = r.ai.diagnostics.ally_speech.clone();
            use_him(&mut r, id);
            let said: Vec<&String> = (r.ai.diagnostics.ally_speech.iter())
                .filter(|(what, n)| before.get(*what) != Some(n))
                .map(|(what, _)| what)
                .collect();
            let name = r.world.entities[id].get("targetname").unwrap_or("");
            println!("{id} {name}: {said:?} {:?}", r.scene.spoken_scene(id));
            r.run(0.3, |_| {});
        }
        r.run(8., |_| {});
        println!("{:?}", r.scene.diagnostics.unsupported);
        let (lines, captions) = (r.heard.len(), r.scene.captions.len());
        println!("{lines} sounds, {captions} captions");
    }
}
