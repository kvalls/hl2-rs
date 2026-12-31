//! The constrained things of the installed maps.

use super::*;
use crate::physics::constraints::named;
use rapier3d::prelude::ColliderHandle;
use std::collections::HashSet;

/// The devices whose objects this follows.
const DEVICES: [&str; 11] = [
    "phys_hinge",
    "phys_ballsocket",
    "phys_ragdollconstraint",
    "phys_lengthconstraint",
    "phys_slideconstraint",
    "phys_pulleyconstraint",
    "phys_constraint",
    "phys_motor",
    "phys_thruster",
    "phys_keepupright",
    "phys_spring",
];

fn load(name: &str) -> Map {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
    let mut world = bsp.world(name).unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    source_assets::bone_followers::resolve(&mut world, &vfs);
    source_assets::converted_props::resolve(&mut world, &vfs);
    let (scene, physics) = (Scene::new(&world), Physics::new(&world));
    Map {
        world,
        scene,
        physics,
        inventory: Inventory::default(),
    }
}

impl Map {
    fn id(&self, name: &str) -> usize {
        let object = |id: &usize| self.physics.object_body(*id).is_some();
        let found = named(&self.world, name).find(object);
        found.unwrap_or_else(|| panic!("no object {name}"))
    }

    fn device(&self, name: &str) -> usize {
        named(&self.world, name).next().unwrap()
    }

    /// The objects its devices name.
    fn held(&self) -> Vec<usize> {
        let devices = self.world.entities.iter();
        let devices = devices.filter(|e| DEVICES.contains(&e.class()));
        let names = devices.flat_map(|e| [e.get("attach1"), e.get("attach2")]);
        let ids = names
            .flatten()
            .flat_map(|name| named(&self.world, name.trim()));
        let mut ids: Vec<usize> = ids.collect();
        ids.sort_unstable();
        ids.dedup();
        ids.retain(|id| self.physics.object_body(*id).is_some());
        ids
    }

    fn place(&self, id: usize) -> (Vec3, Quat) {
        let body = self.physics.object_body(id).unwrap();
        let at = self.physics.bodies[body].position();
        (at.translation / SCALE, at.rotation)
    }
}

/// How far each constrained object of a map is from where it was built after some seconds with
/// nobody there, which constraints broke meanwhile, and what the devices cost a tick. HL2RS_MAPS
/// names the maps (commas); without it the canals and the first maps.
#[test]
#[ignore = "requires an installed owned HL2 copy; prints a report"]
fn owned_constrained_objects_after_some_seconds() {
    let maps = std::env::var("HL2RS_MAPS").unwrap_or_else(|_| {
        "d1_trainstation_01,d1_trainstation_02,d1_trainstation_03,d1_canals_01a,d1_canals_03,\
         d1_canals_05,d1_canals_06,d1_canals_07,d1_canals_08,d1_canals_11"
            .into()
    });
    for name in maps.split(',') {
        let mut map = load(name);
        let held = map.held();
        let start: Vec<_> = held.iter().map(|id| map.place(*id)).collect();
        let whole: Vec<usize> = map.physics.constraint_ids().collect();
        map.run(400);
        let (made, errors) = (map.physics.constraints, &map.physics.constraint_errors);
        eprintln!("== {name}: {made} constraints, not made: {errors:?}");
        for id in whole {
            if map.scene.states[id].killed && !map.scene.template_pending(id) {
                let named = map.world.entities[id].get("attach1");
                eprintln!("  constraint {id} of {named:?} broke");
            }
        }
        for (id, (at, turned)) in held.iter().zip(start) {
            let (now, rotation) = map.place(*id);
            let turn = rotation.angle_between(turned).to_degrees();
            let object = map.world.entities[*id].get("targetname").unwrap_or("");
            let moved = now.distance(at);
            if moved > 0.5 || turn > 1. {
                eprintln!("  {id} {object}: {moved:.1} units {turn:.0} degrees, at {now:.0}");
            }
        }
        let begun = std::time::Instant::now();
        for _ in 0..200 {
            let gravity = Vec3::Z * -600. * SCALE;
            map.physics.work_devices(gravity, TICK);
            map.physics.rest_devices();
            map.scene.hear_devices(&map.world, &mut map.physics);
        }
        let micros = begun.elapsed().as_secs_f64() * 1e6 / 200.;
        eprintln!("  the devices take {micros:.1} microseconds a tick");
    }
}

/// d1_canals_06's boathouse: the crate hangs on its ropes, a little lower than it was built (its
/// counterweight goes to the end of its slide); once the drum that jams it is out, the gear winds up, its sensor breaks the ropes and the crate falls into the water.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_boathouse_crate_hangs_until_the_gear_breaks_its_ropes() {
    let mut map = load("d1_canals_06");
    let (hung, gear) = (map.id("crate"), map.id("gear_assembly"));
    let built = map.at(hung);
    map.run(400);
    let hangs = map.at(hung);
    map.run(200);
    let later = map.at(hung);
    eprintln!("built at {built:.1}, hangs at {hangs:.1}, then {later:.1}");
    assert!(
        (10. ..18.).contains(&(built.z - hangs.z)),
        "{built} {hangs}"
    );
    // It swings a little.
    assert!((later.z - hangs.z).abs() < 0.5, "{hangs} {later}");
    assert!(later.distance(hangs) < 4., "{hangs} {later}");
    // The oil drum that jams the gear: a hard blow sets it moving, and it starts the motor.
    let starts = |e: &Entity| {
        e.get("OnMotionEnabled")
            .is_some_and(|o| o.contains("gear_relay"))
    };
    let drum = map.world.entities.iter().position(starts).unwrap();
    assert!(map.physics.enable_motion(drum));
    // Without the blow it stays wedged between the gear and the wall.
    map.run(2);
    map.scene.send(drum, "Kill", "");
    let (mut fastest, mut lowest) = (0f32, hangs.z);
    for _ in 0..300 {
        map.run(1);
        fastest = fastest.max(map.body(gear).angvel().length().to_degrees());
        lowest = lowest.min(map.at(hung).z);
    }
    eprintln!("gear {fastest:.0} degrees/s, the crate fell to {lowest:.1}");
    // It goes for 720 and shoots past it before it settles.
    assert!((720. ..1500.).contains(&fastest), "{fastest}");
    assert!(lowest < hangs.z - 40., "{hangs} {lowest}");
}

/// d1_canals_11's ramp: the hopper is locked in place and the ramp lies there; without the lock
/// the hopper goes down its slide and the ropes lift the ramp.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_hopper_lifts_the_ramp_when_its_lock_breaks() {
    let mut map = load("d1_canals_11");
    let (hopper, ramp) = (map.id("hopper"), map.id("ramp"));
    let (built, lies) = (map.at(hopper), map.place(ramp));
    map.run(300);
    let (before, still) = (map.at(hopper), map.place(ramp));
    assert!(before.distance(built) < 1., "{built} {before}");
    assert!(still.1.angle_between(lies.1).to_degrees() < 3., "{still:?}");
    let lock = map.device("hopper_lock");
    map.scene.send(lock, "Break", "");
    map.run(400);
    // 32 units of slack, then the ramp holds the empty hopper.
    let (empty, held) = (map.at(hopper), map.place(ramp));
    let slack = before.z - empty.z;
    assert!((30. ..42.).contains(&slack), "{before} {empty}");
    assert!(held.1.angle_between(still.1).to_degrees() < 3., "{held:?}");
    // The heavy things that lie around weigh it down.
    let heavy: Vec<usize> = named(&map.world, "heavy_object").collect();
    for (nth, id) in heavy.iter().enumerate() {
        let place = empty + Vec3::new(0., 0., 40. * nth as f32);
        map.physics.teleport_object(*id, place, None);
        eprintln!(
            "{:?} kg of {:?}",
            map.physics.entity_mass(*id),
            map.world.entities[*id].get("model")
        );
    }
    map.run(600);
    let (down, turned) = (map.at(hopper), map.place(ramp));
    let angle = turned.1.angle_between(still.1).to_degrees();
    eprintln!("hopper {before:.1} -> {empty:.1} -> {down:.1}, ramp turned by {angle:.0} degrees");
    assert!(down.z < empty.z - 10., "{empty} {down}");
    assert!(angle > 5., "{angle}");
}

/// d1_canals_08's baskets: the heavier one goes down to the ground, the other hangs as much higher
/// and swings out with the supplies that lie in it.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_baskets_come_to_rest() {
    let mut map = load("d1_canals_08");
    let baskets = [map.id("basket1"), map.id("basket2")];
    let built = baskets.map(|id| map.at(id).z);
    map.run(200);
    let rest = baskets.map(|id| map.at(id).z);
    map.run(800);
    let later = baskets.map(|id| map.at(id).z);
    let mass = baskets.map(|id| map.body(id).mass());
    eprintln!("{mass:.0?} kg, built at {built:.1?}, then at {rest:.1?} and {later:.1?}");
    let (down, up) = (built[0] - rest[0], rest[1] - built[1]);
    assert!(down > 10. && (down - up).abs() < 2., "{down} {up}");
    assert!((later[0] - rest[0]).abs() < 0.3 && (later[1] - rest[1]).abs() < 0.3);
    let sleeps = |id: usize, map: &mut Map| map.body(id).is_sleeping();
    let asleep = baskets.map(|id| sleeps(id, &mut map));
    assert_eq!(asleep, [true; 2]);
}

/// The hanging basket swings after a push, and less and less.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_pushed_basket_swings_out() {
    let mut map = load("d1_canals_08");
    let basket = map.id("basket2");
    map.run(200);
    let push = Vec3::new(12., 8., 0.) * SCALE;
    map.body(basket).set_linvel(push, true);
    let mut widest = [0f32; 2];
    for turn in &mut widest {
        for _ in 0..400 {
            map.run(1);
            *turn = turn.max(map.body(basket).angvel().length().to_degrees());
        }
    }
    eprintln!("turns at most {widest:.0?} degrees/s");
    assert!(widest[0] > 5. && widest[1] < widest[0], "{widest:?}");
}

/// d1_canals_03's stirrer passes 0.2 units above the ground of its basin, within the margin that
/// contacts keep, and turns on.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_stirrer_keeps_turning() {
    let mut map = load("d1_canals_03");
    let stirrer = map.id("stinky_stirrer");
    map.run(130);
    for _ in 0..10 {
        map.run(60);
        let turns = map.body(stirrer).angvel().z.to_degrees();
        // The axis points down, the speed is -30.
        assert!((turns - 30.).abs() < 5., "{turns}");
    }
}

struct ConversionState {
    body: Option<RigidBodyHandle>,
    pieces: HashSet<ColliderHandle>,
    followers: usize,
    materials: usize,
}

fn conversion_state(p: &Physics, id: usize) -> ConversionState {
    let body = p.object_body(id);
    let fixed = p
        .entity_colliders
        .get(&id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let followers = p.follower_colliders(id).count();
    let pieces: HashSet<_> = fixed
        .iter()
        .copied()
        .chain(p.follower_colliders(id))
        .collect();
    assert_eq!(
        pieces.len(),
        fixed.len() + followers,
        "duplicate piece on {id}"
    );
    // Include orphaned shapes that no longer appear in the entity's lists.
    let live: HashSet<_> = p
        .colliders
        .iter()
        .filter(|(_, c)| c.user_data == id as u128 + 1)
        .map(|(h, _)| h)
        .collect();
    assert_eq!(live, pieces, "untracked or stale collider on {id}");
    for &h in &pieces {
        assert_eq!(p.colliders[h].parent(), body, "wrong parent on {id}");
        assert!(
            p.npc_collider_contents.contains_key(&h),
            "no contents on {id}"
        );
    }
    let materials = pieces
        .iter()
        .filter(|h| p.collider_materials.contains_key(*h))
        .count();
    ConversionState {
        body,
        pieces,
        followers,
        materials,
    }
}

fn check_replacement(map: &Map, id: usize, old: &ConversionState, new: &ConversionState) {
    let p = &map.physics;
    for &h in &old.pieces {
        assert!(p.colliders.get(h).is_none(), "old collider on {id}");
        assert!(
            !p.npc_collider_contents.contains_key(&h),
            "old contents on {id}"
        );
        assert!(
            !p.collider_materials.contains_key(&h),
            "old material on {id}"
        );
    }
    let body = new.body.expect("replacement body");
    assert_eq!(p.entity_of_body(body), Some(id));
    assert_eq!(new.followers, 0);
    assert!(!new.pieces.is_empty());
    let bound = p.bodies[body].colliders();
    assert_eq!(bound.len(), new.pieces.len());
    assert!(bound.iter().all(|h| new.pieces.contains(h)));
    let instance = map
        .world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))
        .expect("converted model");
    let key = instance.asset_key();
    let prop = p.prop_materials.get(&id);
    if map.world.model_physics.contains_key(&key) {
        assert!(prop.is_some(), "no body material on {id}");
    }
    let expected = prop.or_else(|| map.world.model_surfaceprops.get(&key));
    for h in &new.pieces {
        assert_eq!(
            p.collider_materials.get(h),
            expected,
            "wrong material on {id}"
        );
    }
}

/// A device tick replaces the named props' original shapes with owned rigid shapes.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_converted_props_fall() {
    for (name, converter, target) in [
        ("d1_town_01", "tram_button_convert", "tram_button_model"),
        ("d2_coast_05", "fall_powerpoll", "lightpoll"),
        ("d2_coast_05", "rocks_convert", "rock1"),
        ("d2_coast_08", "cable_hooks_01_converter", "cable_hooks_01"),
    ] {
        let mut map = load(name);
        let unread = |w: &&String| w.starts_with("phys_convert");
        assert_eq!(map.world.warnings.iter().find(unread), None, "{name}");
        let converter = map.device(converter);
        assert_eq!(map.world.entities[converter].class(), "phys_convert");
        let before: Vec<_> = named(&map.world, target)
            .map(|id| (id, conversion_state(&map.physics, id)))
            .collect();
        assert!(!before.is_empty(), "{name} missing target {target}");
        map.scene.send(converter, "ConvertTarget", "");
        map.run(1);
        let mut converted = 0;
        for (id, old) in before {
            let new = conversion_state(&map.physics, id);
            eprintln!(
                "{name} {target} id={id} class={} existing={} old_pieces={} old_followers={} \
                 old_materials={} new_body={} new_pieces={} new_materials={} mass_kg={:?}",
                map.world.entities[id].class(),
                old.body.is_some(),
                old.pieces.len(),
                old.followers,
                old.materials,
                new.body.is_some(),
                new.pieces.len(),
                new.materials,
                map.physics.entity_mass(id)
            );
            if old.body.is_some() {
                assert_eq!(new.body, old.body);
                assert_eq!(new.pieces, old.pieces);
                continue;
            }
            assert!(new.body.is_some(), "{name} {target} {id}");
            check_replacement(&map, id, &old, &new);
            converted += 1;
        }
        assert!(converted > 0, "{name} no new body for {target}");
    }
}

/// The things that hang on constraints in the first maps stay where they were built, but for those
/// that the map balances out: (map, object, units, degrees) it may move.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_constrained_things_stay_where_they_were_built() {
    let settles = [
        // Their weight hangs under the ropes' ends when they have turned by 8.4 and 2.5 degrees.
        ("d1_trainstation_02", "swing_seat_1", 1., 9.),
        ("d1_trainstation_02", "swing_seat_2", 1., 3.),
        // A plank that lies loose on its hinge and a block.
        ("d1_canals_01a", "teeter_totter_plank", 4., 20.),
        ("d1_canals_06", "ballast01", 8., 2.),
        ("d1_canals_06", "lid", 18., 5.),
        ("d1_canals_06", "crate", 18., 5.),
        ("d1_canals_08", "basket1", 30., 6.),
        ("d1_canals_08", "basket2", 30., 6.),
        ("d1_canals_11", "ramp_crossbar", 6., 6.),
    ];
    for name in [
        "d1_trainstation_01",
        "d1_trainstation_02",
        "d1_trainstation_03",
        "d1_canals_01a",
        "d1_canals_05",
        "d1_canals_06",
        "d1_canals_07",
        "d1_canals_08",
        "d1_canals_11",
    ] {
        let mut map = load(name);
        let held = map.held();
        let start: Vec<_> = held.iter().map(|id| map.place(*id)).collect();
        map.run(400);
        for (id, (at, turned)) in held.iter().zip(start) {
            let (now, rotation) = map.place(*id);
            let turn = rotation.angle_between(turned).to_degrees();
            let object = map.world.entities[*id].get("targetname").unwrap_or("");
            let settles = settles.iter().find(|s| s.0 == name && s.1 == object);
            let (far, wide) = settles.map_or((0.6, 1.5), |s| (s.2, s.3));
            let moved = now.distance(at);
            assert!(
                moved <= far && turn <= wide,
                "{name} {object}: {moved} units, {turn} degrees"
            );
        }
    }
}

/// Road signs, doors and boards that break under a blow hold until one comes.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_breakable_constraints_hold_by_themselves() {
    for name in [
        "d1_town_01a",
        "d2_coast_01",
        "d2_coast_03",
        "d2_coast_04",
        "d2_coast_07",
        "d2_coast_09",
        "d2_coast_11",
    ] {
        let mut map = load(name);
        let whole: Vec<usize> = map.physics.constraint_ids().collect();
        map.run(300);
        let gone = whole.iter().filter(|id| map.scene.states[**id].killed);
        let gone: Vec<_> = gone
            .map(|id| map.world.entities[*id].get("attach1"))
            .collect();
        // The one post that starts awake: it hangs an inch above the ground, and its constraint
        // bears 100 pounds, less than it weighs with its sign.
        let gone: Vec<_> = (gone.into_iter())
            .filter(|post| *post != Some("sign_post_4"))
            .collect();
        assert!(gone.is_empty(), "{name}: {gone:?}");
        if name == "d2_coast_04" {
            // The buggy hits a post.
            let post = map.id("sign_post_2");
            map.body(post).set_linvel(Vec3::X * 5., true);
            map.run(3);
            let broken = whole.iter().any(|id| map.scene.states[*id].killed);
            assert!(broken, "a blow breaks it");
        }
    }
}

/// d1_trainstation_01's passengers put down cases that a point_template holds until then.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_suitcases_appear_asleep() {
    let mut map = load("d1_trainstation_01");
    let cases = ["luggage_phys2", "luggage_phys"].map(|name| map.id(name));
    map.run(5);
    for template in ["template_luggage_phys2", "template_luggage_phys"] {
        map.scene.send_named(template, "ForceSpawn", "", 0.);
    }
    for _ in 0..60 {
        map.run(1);
        for id in cases {
            let body = map.body(id);
            assert!(!body.is_enabled() || body.is_sleeping());
        }
    }
    assert!(cases.iter().all(|&id| map.body(id).is_enabled()));
}
