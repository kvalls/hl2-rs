//! The two cars of the owned d1_canals_01a on their ways through the map, without the player.

use super::*;
use crate::vehicles::tests::owned::mount;

pub(crate) struct Map {
    pub world: World,
    pub scene: Scene,
    pub physics: Physics,
}

impl Map {
    pub fn new(name: &str) -> Self {
        let (game, vfs) = mount();
        let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
        let mut world = bsp.world(name).unwrap();
        for entity in &mut world.entities {
            // Their models take a minute to load and none is in the way.
            let class = entity.class();
            let stays = class == "npc_bullseye" || driver::CLASSES.contains(&class);
            if class.starts_with("npc_") && !stays || class.starts_with("item_") {
                entity.properties.clear();
            }
        }
        source_assets::models::append_models(&mut world, &vfs);
        let mut scene = Scene::new(&world);
        scene.load_vehicles(&world, &vfs);
        println!("unsupported: {:?}", scene.diagnostics.unsupported);
        Self {
            physics: Physics::new(&world),
            world,
            scene,
        }
    }

    pub fn named(&self, name: &str) -> usize {
        let found = self.world.entities.iter().position(|e| e.is_named(name));
        found.unwrap()
    }

    pub fn step(&mut self) {
        self.scene.follow_objects(&self.physics);
        self.scene.tick(&self.world, Vec3::splat(9e4), TICK);
        for (id, state) in self.scene.states.iter().enumerate() {
            let at = (state.origin, state.rotation);
            (self.physics).set_entity(id, at.0, at.1, state.collides());
        }
        self.physics.refresh_entity_queries();
        crate::awakening::physics_step(&self.world, &mut self.scene, &mut self.physics, TICK);
    }

    /// Runs until `seconds` have passed; a line every `every` ticks.
    fn run(&mut self, seconds: f32, every: usize) {
        for tick in 0..(seconds / TICK) as usize {
            self.step();
            if tick % every == 0 {
                for report in self.scene.vehicles.cars.reports(&self.physics) {
                    let [x, y, z] = report.origin;
                    println!(
                        "{:.1} s: {} at {x:.0} {y:.0} {z:.0}, {:.0} in/s, {:?}, wheels {:.2?}",
                        self.scene.time, report.entity, report.speed, report.hands, report.wheels
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy; reads the APC's script and model"]
fn owned_apc_has_its_wheels_and_sounds() {
    let map = Map::new("d1_canals_01a");
    let car = &map.scene.vehicles.cars.all[&map.named("apc_1")];
    println!(
        "{:#?}\ndrops {:?}, {:?}",
        car.wheels, car.drops, car.frictions
    );
    assert_eq!(car.wheels.len(), 4);
    let (left, right) = (car.wheels[0].anchor, car.wheels[1].anchor);
    assert!(
        left.x < -20. && right.x > 20. && left.y > 20.,
        "{left} {right}"
    );
    assert!(car.drops.iter().all(|d| (1. ..40.).contains(d)));
    assert_eq!(car.script.params.engine.max_speed, 35.);
    let names: Vec<&str> = map.scene.vehicles.cars.sound_names().collect();
    assert!(names.contains(&"apc_engine_start"), "{names:?}");
}

#[test]
#[ignore = "requires an installed owned HL2 copy; drives both APCs of d1_canals_01a"]
fn owned_apcs_of_the_canals_drive_their_ways() {
    let mut map = Map::new("d1_canals_01a");
    let (first, second) = (map.named("apc_1"), map.named("apc_2"));
    let parked = map.scene.states[second].origin;
    map.scene.send_named("apc_1_template", "ForceSpawn", "", 0.);
    map.run(2., 66);
    map.scene.send_named("apc_driver_1", "StartForward", "", 0.);
    map.run(14., 33);
    let at = map.physics.entity_pose(first).unwrap().0;
    println!("the first stands at {at:.0}");
    // Its last corner is (832, 6560).
    assert!(at.distance(Vec3::new(850., 6560., at.z)) < 250., "{at}");
    let at = map.physics.entity_pose(second).unwrap().0;
    assert!(
        at.distance(parked) < 8.,
        "the second waits, but went from {parked} to {at}"
    );
    map.scene.send_named("apc_2_driver", "StartForward", "", 0.);
    map.run(16., 66);
    // Its last track is (-2048, 4968): that near it counts as reached and kills its driver.
    let at = map.physics.entity_pose(second).unwrap().0;
    assert!(at.y < 5400. && (at.x + 2048.).abs() < 200., "{at}");
    let driver = map.named("apc_2_driver");
    assert!(map.scene.states[driver].killed);
}
