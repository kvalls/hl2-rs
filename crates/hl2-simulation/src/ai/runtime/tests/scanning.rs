//! Scanners: what they hunt and inspect, whom they give up on, and how they die.
use super::owned::owned_rig;
use super::*;
use crate::ai::host::{air_route, PhysicsSight};
use crate::ai::scanner;
use crate::ai::senses::SightWorld;

/// CONTENTS_GRATE: a fence that a look goes through and a body does not.
const GRATE: u32 = 0x8;

/// A scanner beside the player, with `gordon_precriminal` on or off.
fn scanner_rig(precriminal: &str) -> Rig {
    let world = World {
        entities: vec![
            entity(&[
                ("classname", "npc_cscanner"),
                ("targetname", "eye"),
                ("origin", "100 0 64"),
                ("angles", "0 180 0"),
            ]),
            entity(&[
                ("classname", "env_global"),
                ("globalstate", "gordon_precriminal"),
                ("initialstate", precriminal),
                ("spawnflags", "1"),
            ]),
        ],
        ..Default::default()
    };
    let scene = Scene::new(&world);
    let physics = Physics::new(&world);
    let ai = AiRuntime::new(&world, None);
    Rig {
        world,
        scene,
        physics,
        controller: Controller::new(None, Default::default()),
        ai,
    }
}

#[test]
fn a_scanner_killed_low_goes_at_once_in_a_blast_and_its_death_cry() {
    let mut r = scanner_rig("0");
    r.ai.enabled = true;
    r.scene.states[0].corpse = true;
    run(&mut r, 2, player_at(0.));
    assert!(r.scene.states[0].killed && !r.scene.states[0].visible);
    assert_eq!(r.scene.prop_explosions.len(), 1);
    let cry = crate::ai::scanner::DIE;
    assert!(r.scene.sounds.iter().any(|sound| sound.name == cry));
}

#[test]
fn its_light_aims_lower_on_a_citizen_than_its_camera() {
    let mut r = scanner_rig("1");
    r.world.entities[1] = entity(&[("classname", "npc_citizen"), ("origin", "0 0 8")]);
    r.scene = Scene::new(&r.world);
    for (mode, height) in [(scanner::Mode::Spot, 52.5), (scanner::Mode::Photo, 70.)] {
        let actor = r.ai.actors.get_mut(&0).unwrap();
        let AiClass::Scanner(s) = &mut actor.class else {
            panic!("no scanner")
        };
        (s.mode, s.inspect) = (mode, Some(1));
        scanners::gather_air(actor, &r.world, &r.scene, &player_at(500.), 0);
        let AiClass::Scanner(s) = &actor.class else {
            panic!("no scanner")
        };
        assert_eq!(s.inspect_at, Some(Vec3::Z * (8. + height)), "{mode:?}");
    }
}

/// Past its first think, which looks for nobody: with no node to fly to a scanner's patrol fails for
/// good, and a failed schedule takes no new enemy.
fn begun(r: &mut Rig) {
    let scanner = r.ai.actors.get_mut(&0).unwrap();
    scanner.npc.set_state(NpcState::Idle);
}

#[test]
fn a_diving_scanner_keeps_falling_then_strikes_the_player() {
    let mut r = scanner_rig("0");
    r.ai.enabled = true;
    r.scene.states[0].origin = Vec3::new(300., 0., 400.);
    let feet = player_at(0.);
    begun(&mut r);
    run(&mut r, 8, feet);
    // A dive holds its line and its noise can carry it past: this one flies the line itself.
    if let Some(AiClass::Scanner(s)) = r.ai.actors.get_mut(&0).map(|a| &mut a.class) {
        s.bob = Vec3::ZERO;
        s.hover.velocity = Vec3::ZERO;
    }
    r.scene.states[0].corpse = true;
    run(&mut r, 2, feet);
    assert!(!r.scene.states[0].killed, "it is on its way down");
    assert!(r.scene.states[0].origin.z < 400.);
    run(&mut r, 400, feet);
    assert!(r.scene.states[0].killed, "it arrived");
    assert_eq!(r.ai.player_hits.len(), 1);
    assert_eq!(r.ai.player_hits[0].damage, 25.);
}

#[test]
fn a_scanner_leaves_a_precriminal_player_alone_and_hunts_him_afterwards() {
    let mut spared = scanner_rig("1");
    spared.ai.enabled = true;
    run(&mut spared, 40, player_at(0.));
    assert!(spared.ai.diagnostics.thinks >= 2);
    assert_eq!(spared.ai.actors[&0].npc.enemy, None);
    let mut hunted = scanner_rig("0");
    hunted.ai.enabled = true;
    begun(&mut hunted);
    run(&mut hunted, 40, player_at(0.));
    assert_eq!(hunted.ai.actors[&0].npc.enemy, Some(PLAYER));
}

/// The scanner of `scanner_rig` and a passive citizen, the wall of `contents` between them.
fn fenced(contents: u32) -> Rig {
    let mut r = scanner_rig("1");
    r.world.entities.push(entity(&[
        ("classname", "npc_citizen"),
        ("targetname", "girl"),
        ("origin", "-200 0 0"),
    ]));
    let corner = Vec3::new(4., 4000., 4000.);
    let wall = modkit_core::Brush::cuboid(-corner, corner, contents);
    r.world.brushes.push(wall);
    r.scene = Scene::new(&r.world);
    r.physics = Physics::new(&r.world);
    r.ai = AiRuntime::new(&r.world, None);
    r.ai.enabled = true;
    r
}

/// When the scanner took the citizen for its next subject, over `seconds`, the player out of play.
fn choices(r: &mut Rig, seconds: f64) -> Vec<f64> {
    let mut player = player_at(0.);
    player.noclip = true;
    let (mut before, mut found) = (None, Vec::new());
    while r.scene.time < seconds {
        run(r, 1, player);
        let Some(AiClass::Scanner(s)) = r.ai.actors.get(&0).map(|a| &a.class) else {
            panic!("a scanner");
        };
        if s.inspect.is_some() && before.is_none() {
            found.push(r.scene.time);
        }
        before = s.inspect;
    }
    found
}

#[test]
fn a_citizen_seen_through_a_fence_that_no_way_leads_round_is_left_alone_for_a_while() {
    let found = choices(&mut fenced(GRATE), 22.);
    assert!(found.len() >= 2, "seen through the fence: {found:?}");
    let least = found.windows(2).map(|pair| pair[1] - pair[0]);
    let least = least.fold(f64::MAX, f64::min);
    assert!(least >= 5., "{found:?}");
}

#[test]
fn a_citizen_behind_a_wall_is_nobody_to_inspect() {
    assert!(choices(&mut fenced(1), 15.).is_empty());
}

/// Where a girl stands at the platform's chain-link fence once she has walked there: retail's
/// scanner sees her, finds no way from either of these places of its patrol and flies on.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_girl_at_the_fence_is_seen_and_out_of_reach() {
    let mut r = owned_rig("d1_trainstation_01", &[]);
    let is_scanner = |e: &Entity| e.is_named("train_platform_scanner");
    let scanner = r.world.entities.iter().position(is_scanner).unwrap();
    let eyes = Vec3::new(
        -3960.,
        -1438.,
        -32. + crate::ai_hull::eye_height("npc_citizen"),
    );
    let place = (&r.world, &r.physics);
    let sight = PhysicsSight {
        physics: place.1,
        world: place.0,
    };
    let places = [
        Vec3::new(-4586., -1929., 215.),
        Vec3::new(-4546., -2001., 202.),
    ];
    for at in places {
        assert!(sight.visible(at, eyes, &[scanner]), "from {at}");
        let leg = (at, eyes, 128.);
        let way = air_route(place, &mut r.controller, scanner, leg);
        assert_eq!(way, None, "from {at}");
    }
    // Straight at her, a func_brush of NPC clip before the fence stops it: retail's scanner gave
    // up from both of these places, too.
    let hull = crate::ai_hull::HullType::TinyCentered.bounds();
    for at in [
        Vec3::new(-4417., -1777., 237.),
        Vec3::new(-4449., -1790., 231.),
    ] {
        let hit = crate::ai::host::flight_trace(&r.physics, (at, eyes), hull, scanner);
        let met = hit.entity.map(|id| r.world.entities[id].class());
        assert_eq!(met, Some("func_brush"), "from {at}");
        let left = (1. - hit.trace.fraction) * at.distance(eyes);
        assert!(left > 100., "{left} from {at}");
    }
    // This side of the fence is in reach.
    let leg = (places[0], Vec3::new(-4040., -1560., 60.), 128.);
    assert!(air_route(place, &mut r.controller, scanner, leg).is_some());
}
