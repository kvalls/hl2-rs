//! The constrained things of the installed maps.

use super::*;
use crate::physics::constraints::named;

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
/// nobody there. HL2RS_MAPS names the maps (commas); without it the canals and the first maps.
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
        map.run(400);
        let (made, errors) = (map.physics.constraints, &map.physics.constraint_errors);
        eprintln!("== {name}: {made} constraints, not made: {errors:?}");
        for (id, (at, turned)) in held.iter().zip(start) {
            let (now, rotation) = map.place(*id);
            let turn = rotation.angle_between(turned).to_degrees();
            let e = &map.world.entities[*id];
            let object = e.get("targetname").unwrap_or("");
            let killed = map.scene.states[*id].killed;
            let moved = now.distance(at);
            if moved > 0.5 || turn > 1. {
                eprintln!("  {id} {object}: {moved:.1} units {turn:.0} degrees, killed {killed}, at {now:.0}");
            }
        }
    }
}

/// d1_canals_06's boathouse: the crate hangs on its ropes, a little lower than it was built (its
/// counterweight goes to the end of its slide); the gear winds up, its sensor breaks the ropes and
/// the crate falls into the water.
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
    assert!(later.distance(hangs) < 0.5, "{hangs} {later}");
    let start = map.device("gear_relay");
    map.scene.send(start, "Trigger", "");
    let (mut fastest, mut lowest) = (0f32, hangs.z);
    for _ in 0..300 {
        map.run(1);
        fastest = fastest.max(map.body(gear).angvel().length().to_degrees());
        lowest = lowest.min(map.at(hung).z);
    }
    eprintln!("gear {fastest:.0} degrees/s, the crate fell to {lowest:.1}");
    assert!(fastest > 400., "{fastest}");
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
    map.run(600);
    let (down, turned) = (map.at(hopper), map.place(ramp));
    let angle = turned.1.angle_between(still.1).to_degrees();
    eprintln!("hopper {before:.1} -> {down:.1}, ramp turned by {angle:.0} degrees");
    assert!(down.z < before.z - 20., "{before} {down}");
    assert!(angle > 5., "{angle}");
}

/// d1_canals_08's baskets and d1_canals_03's machines, watched for some seconds.
#[test]
#[ignore = "requires an installed owned HL2 copy; prints a report"]
fn owned_canal_machines_on_their_own() {
    let mut map = load("d1_canals_08");
    let baskets = [map.id("basket1"), map.id("basket2")];
    for second in 0..12 {
        let at = baskets.map(|id| map.at(id).z);
        let speed = baskets.map(|id| map.body(id).linvel().z / SCALE);
        let mass = baskets.map(|id| map.body(id).mass());
        eprintln!("baskets after {second} s: {at:.1?}, speeds {speed:.1?}, {mass:.0?} kg");
        map.run(67);
    }
    let mut map = load("d1_canals_03");
    let stirrer = map.id("stinky_stirrer");
    map.run(400);
    let spin = map.body(stirrer).angvel().z.to_degrees();
    eprintln!("stirrer {spin:.1} degrees/s");
    assert!((spin.abs() - 30.).abs() < 2., "{spin}");
}

/// The props a phys_convert turns into objects have solids and fall.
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
        assert_eq!(map.world.warnings, Vec::<String>::new(), "{name}");
        let converter = map.device(converter);
        map.scene.send(converter, "ConvertTarget", "");
        map.run(1);
        for id in named(&map.world, target).collect::<Vec<_>>() {
            assert!(
                map.physics.object_body(id).is_some(),
                "{name} {target} {id}"
            );
            eprintln!("{name} {target}: {:?} kg", map.physics.entity_mass(id));
        }
    }
}
