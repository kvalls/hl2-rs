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

/// d1_canals_06's boathouse: the crate hangs on its ropes; the motor winds the gear until the ropes
/// break and it falls.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_boathouse_crate_hangs_until_the_gear_runs() {
    let mut map = load("d1_canals_06");
    let (crate_id, gear) = (map.id("crate"), map.id("gear_assembly"));
    let start = map.at(crate_id);
    map.run(400);
    let hangs = map.at(crate_id);
    eprintln!("built at {start:.1}, hangs at {hangs:.1}");
    assert!(hangs.distance(start) < 6., "{start} {hangs}");
    let motor = map.device("gear_motor");
    map.scene.send(motor, "TurnOn", "");
    let mut fastest = 0f32;
    for _ in 0..300 {
        map.run(1);
        fastest = fastest.max(map.body(gear).angvel().length().to_degrees());
    }
    let fell = map.at(crate_id);
    eprintln!("gear {fastest:.0} degrees/s, crate at {fell:.1}");
    assert!(fastest > 400., "{fastest}");
    assert!(fell.z < hangs.z - 10., "{hangs} {fell}");
}
