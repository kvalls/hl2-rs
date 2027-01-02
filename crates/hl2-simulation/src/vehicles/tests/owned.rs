//! The boat on the owned d1_canals_06, from the map's start to the far bank.

use modkit_core::movement::{CollisionWorld, Input, Player, TICK};

use super::super::ride::{Passenger, Ride};
use super::super::*;
use crate::player_damage::DMG_VEHICLE;
use crate::player_use::UseView;

struct Canals {
    world: World,
    scene: Scene,
    physics: Physics,
    boat: usize,
    player: Passenger,
    feet: Vec3,
}

pub(in crate::vehicles) fn mount() -> (std::path::PathBuf, Vfs) {
    let game = source_assets::install::discover().unwrap();
    let vfs = Vfs::mount(&game).unwrap();
    (game, vfs)
}

fn first_boat(world: &World) -> usize {
    (world.entities.iter().position(|e| e.class() == AIRBOAT)).unwrap()
}

impl Canals {
    fn new() -> Self {
        let (game, vfs) = mount();
        let data = std::fs::read(game.join("hl2/maps/d1_canals_06.bsp")).unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
        let mut world = bsp.world("d1_canals_06").unwrap();
        for entity in &mut world.entities {
            // Their models take a minute to load and none is in the way.
            if entity.class().starts_with("npc_") || entity.class().starts_with("item_") {
                entity.properties.clear();
            }
        }
        source_assets::models::append_models(&mut world, &vfs);
        let mut scene = Scene::new(&world);
        scene.load_vehicles(&world, &vfs);
        println!("unsupported: {:?}", scene.diagnostics.unsupported);
        let player = Passenger {
            eye: Vec3::ZERO,
            angles: Vec3::ZERO,
            turned: (0., 0.),
            dead: false,
        };
        Self {
            physics: Physics::new(&world),
            boat: first_boat(&world),
            world,
            scene,
            player,
            feet: Vec3::ZERO,
        }
    }

    /// A new game's logic_auto asks the map's env_entity_maker for a boat and what holds it at
    /// the landing: copies of what its template holds, which the host creates as here.
    fn new_game(&mut self) {
        let source = self.boat;
        for _ in 0..100 {
            self.tick();
            self.make_copies();
            if self.boat != source {
                return;
            }
        }
        panic!("the map made no boat");
    }

    fn make_copies(&mut self) {
        let source = self.boat;
        for copy in std::mem::take(&mut self.scene.entity_makers.requests) {
            let next = self.world.entities.len();
            let (entity, instance) = copy.instantiate(&self.world, next);
            if entity.class().starts_with("weapon_") {
                continue;
            }
            let id = self.scene.spawn_entity(&mut self.world, entity);
            if let Some(instance) = instance {
                self.world.model_instances.push(instance.clone());
                self.physics.add_spawned_instance(&self.world, &instance);
            }
            self.scene.copy_vehicle(&self.world, copy.source, id);
            self.physics.add_vehicle_clip(&self.world, id);
            if copy.source == source {
                self.boat = id;
            }
        }
    }

    /// The same map as the next one the player drives into, 100 units further up.
    fn next(&self) -> Self {
        let mut world = self.world.clone();
        let made = self.first_copy();
        world.entities.truncate(made);
        (world.model_instances).retain(|i| i.entity.is_none_or(|id| id < made));
        let mut scene = Scene::with_campaign(&world, crate::entities::MapLoad::Transition);
        scene.load_vehicles(&world, &mount().1);
        let crossing = (self.scene).vehicle_crossing(&self.physics, Vec3::Z * 100.);
        scene.bring_vehicle(crossing);
        Self {
            physics: Physics::new(&world),
            boat: first_boat(&world),
            world,
            scene,
            player: self.player,
            feet: self.feet,
        }
    }

    /// The first entity that is not the map's own.
    fn first_copy(&self) -> usize {
        let template = first_boat(&self.world);
        let place = |id: usize| self.world.entities[id].get("hammerid");
        let same = |id: &usize| {
            (0..*id).any(|before| place(before).is_some() && place(before) == place(*id))
        };
        (template + 1..self.world.entities.len())
            .find(same)
            .unwrap()
    }

    /// The player walks from where the map starts to the boat, until +USE finds it.
    fn walk_to_boat(&mut self) -> bool {
        let mut player = Player::new(self.world.spawn().0);
        println!("starts at {:.1}", player.eye());
        for tick in 0..600 {
            let to = self.boat().center - player.eye();
            let forward = to.normalize();
            let view = UseView::new(player.eye(), forward, player.feet, false);
            (self.player.eye, self.feet) = (player.eye(), player.feet);
            if tick % 10 == 0 && to.length() < 200. {
                let found = self.scene.find_use(&self.world, &self.physics, &view);
                if found.is_some_and(|found| found.entity == self.boat) {
                    let (yaw, pitch) = (to.y.atan2(to.x), forward.z.asin());
                    let (yaw, pitch) = (yaw.to_degrees(), pitch.to_degrees());
                    println!(
                        "+USE from {:.1} after {tick} ticks, looks {yaw:.0} {pitch:.0}",
                        player.feet
                    );
                    return true;
                }
            }
            let input = Input {
                forward: 1.,
                yaw: to.y.atan2(to.x),
                ..Default::default()
            };
            player.step(input, &self.physics, TICK);
            self.tick();
        }
        println!("stands at {:.1}", player.feet);
        false
    }

    fn tick(&mut self) -> Option<Ride> {
        self.scene.follow_objects(&self.physics);
        self.scene.tick(&self.world, self.feet, TICK);
        crate::entities::entity_maker::tick(
            &self.world,
            &mut self.scene,
            &self.physics,
            None,
            TICK,
        );
        for (id, state) in self.scene.states.iter().enumerate() {
            let at = (state.origin, state.rotation);
            self.physics.set_entity(id, at.0, at.1, state.collides());
        }
        self.physics.refresh_entity_queries();
        let world = &self.world;
        crate::awakening::physics_step(world, &mut self.scene, &mut self.physics, TICK);
        let ride = self.scene.ride(world, &mut self.physics, self.player);
        if let Some(Ride::Seated { feet, eye, angles }) = ride {
            (self.feet, self.player.eye, self.player.angles) = (feet, eye, angles);
        }
        ride
    }

    fn run(&mut self, seconds: f32) -> Option<Ride> {
        (0..(seconds / TICK) as usize).fold(None, |_, _| self.tick())
    }

    fn boat(&self) -> airboat::Motion {
        self.physics.vehicle_motion(self.boat).unwrap().0
    }

    fn vehicle(&self) -> &Vehicle {
        self.scene.vehicles.get(self.boat).unwrap()
    }

    fn report(&self, what: &str) {
        let motion = self.boat();
        println!(
            "{:6.2} {what}: at {:.1}, up {:.3}, bow {:.3}, speed {:.1}, eye {:.1}, look {:.1}",
            self.scene.time,
            motion.origin,
            motion.up().z,
            motion.forward().z,
            motion.speed(),
            self.player.eye,
            self.player.angles,
        );
    }
}

/// `EnableGun`, half a second of fire to the side, and the charge that comes back.
fn the_gun_fires_where_he_looks(canals: &mut Canals) {
    let (boat, world) = (canals.boat, canals.world.clone());
    assert!((canals.scene).vehicle_input(&world, boat, "enablegun", true));
    canals.player.turned = (0., 40.);
    canals.tick();
    canals.player.turned = (0., 0.);
    canals.run(0.1);
    canals.scene.vehicles.keys.fire = true;
    canals.run(0.5);
    canals.scene.vehicles.keys.fire = false;
    let shots = canals.scene.vehicles.take_shots();
    let gun = canals.vehicle().gun.clone();
    let looks = canals.scene.parts.vehicles[&boat].gun;
    println!("gun {gun:?}, {} tracers", shots.bullets.tracers.len());
    // It stands to the right of the driver, so its angle to a near wall is another than his.
    assert!((10. ..70.).contains(&gun.yaw) && !gun.stopped, "{gun:?}");
    assert_eq!(looks, (gun.yaw, gun.pitch));
    assert!((85..=92).contains(&gun.charge()), "{}", gun.charge());
    let (id, start, end, _) = *shots.bullets.tracers.last().unwrap();
    let view = crate::physics::angles(canals.player.angles) * Vec3::X;
    let seen = canals
        .physics
        .bullet_ray(canals.player.eye, view, 1e4, &[boat]);
    let off = seen.unwrap().position.distance(end) / end.distance(start);
    println!("from {start:.1} to {end:.1}, {off:.3} of the way off what he sees");
    assert!(id == boat && off < 0.1, "{off}");
    canals.player.turned = (0., -40.);
    canals.tick();
    canals.player.turned = (0., 0.);
}

/// A level change keeps the boat's place, speed, driver and view; the boat of the next map's
/// template is this one.
fn drives_on_in_the_next_map(canals: &Canals) {
    let mut next = canals.next();
    assert!(!next.scene.states[next.boat].collides(), "in its template");
    next.scene.vehicles.keys.forward = true;
    let before = canals.boat();
    assert!(matches!(next.tick(), Some(Ride::Seated { .. })));
    next.report("crossed");
    let after = next.boat();
    assert!(after.origin.distance(before.origin + Vec3::Z * 100.) < 15.);
    next.run(0.5);
    next.report("drives on");
    assert!(next.boat().speed() > before.speed() * 0.9);
    assert!(next.vehicle().seat.drives());
    assert!(next.player.eye.distance(next.boat().origin) < 100.);
}

/// He looks for room and stands beside the boat. Where he ends is settled when he begins to climb
/// out (`m_vecCurrentExitEndPoint`), so the boat must not drift there meanwhile. Left alone it
/// glides on at ten units a second for as long as one waits: he reverses until it stands.
fn gets_out(canals: &mut Canals) {
    canals.scene.vehicles.keys = Keys::default();
    for _ in 0..200 {
        canals.run(0.1);
        if canals.boat().velocity.length() < 5. {
            break;
        }
        canals.scene.vehicles.keys.back = canals.boat().speed() > 5.;
    }
    canals.scene.vehicles.keys = Keys::default();
    assert!(canals.vehicle().miles_per_hour() <= airboat::LOCK_SPEED);
    canals.report("stands");
    let from = canals.boat().origin;
    assert!(canals.scene.vehicles.use_from_seat());
    let left = (0..400).find_map(|_| match canals.tick() {
        Some(Ride::Left { feet, angles }) => Some((feet, angles)),
        _ => None,
    });
    let (feet, angles) = left.expect("he got out");
    let drift = canals.boat().origin.distance(from);
    println!("out at {feet:.1}, looks {angles:.1}, the boat drifted {drift:.1}");
    assert!(!canals.scene.vehicles.occupied());
    assert!(feet.distance(canals.boat().origin) < 200.);
    let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));
    let stands = canals.physics.trace_hull(feet, feet, mins, maxs);
    assert!(!stands.start_solid);
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_airboat_is_entered_driven_and_left_on_d1_canals_06() {
    let mut canals = Canals::new();
    canals.new_game();
    canals.run(4.);
    canals.report("rests");
    let rest = canals.boat();
    assert!(rest.up().z > 0.95 && rest.velocity.length() < 15.);

    assert!(canals.walk_to_boat());
    canals
        .scene
        .use_entity_at(&canals.world, canals.boat, canals.feet);
    assert!(matches!(canals.tick(), Some(Ride::Seated { .. })));
    canals.report("gets in");
    canals.run(3.);
    canals.report("sits");
    assert!(canals.vehicle().seat.drives());
    the_gun_fires_where_he_looks(&mut canals);

    canals.scene.vehicles.keys.forward = true;
    let start = canals.boat().origin;
    let mut fastest = 0f32;
    for second in 1..=8 {
        canals.run(1.);
        fastest = fastest.max(canals.boat().speed());
        canals.report(&format!("second {second}"));
        if second == 3 {
            drives_on_in_the_next_map(&canals);
        }
    }
    let way = canals.boat().origin.distance(start);
    println!("{way:.0} units, at most {fastest:.0} units/s");
    assert!(way > 3000. && (590. ..700.).contains(&fastest));
    gets_out(&mut canals);

    // Neither the canal's poison nor what hits the boat hurts him in it, but its own crashes.
    let hits = canals.scene.player_damage.iter();
    let damage: Vec<_> = hits.map(|hit| (hit.amount, hit.kind)).collect();
    println!("damage {damage:?}");
    assert!(damage.iter().all(|(_, kind)| kind & DMG_VEHICLE != 0));
}

/// The packaged replay `bevy-airboat`: its keys at its ticks, and the marks its check asks for.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_airboat_replay_reaches_its_marks() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-inputs/bevy-airboat.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let steps: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    let mut canals = Canals::new();
    let mut player = Player::new(canals.world.spawn().0);
    let (mut yaw, mut pitch, mut forward) = (0f32, 0f32, 0f32);
    let mut marks = BTreeMap::new();
    for tick in 1..=800u64 {
        let step = steps.iter().find(|step| step["tick"] == tick);
        let number = |key: &str| Some(step?[key].as_f64()? as f32);
        if step.is_some() {
            (yaw, pitch) = (
                number("yaw").unwrap_or(yaw),
                number("pitch").unwrap_or(pitch),
            );
            forward = number("forward").unwrap_or(0.);
        }
        canals.scene.vehicles.keys = Keys {
            forward: forward > 0.,
            back: forward < 0.,
            ..Default::default()
        };
        if !canals.scene.vehicles.occupied() {
            canals.player.angles = Vec3::new(-pitch, yaw, 0.);
            (canals.player.eye, canals.feet) = (player.eye(), player.feet);
        }
        if step.is_some_and(|step| step["actions"].is_array())
            && !canals.scene.vehicles.use_from_seat()
        {
            let ahead = crate::physics::angles(canals.player.angles) * Vec3::X;
            let view = UseView::new(player.eye(), ahead, player.feet, false);
            let found = canals.scene.find_use(&canals.world, &canals.physics, &view);
            let found = found.map(|found| found.entity);
            assert_eq!(found, Some(canals.boat), "+USE from {:.1}", player.feet);
            (canals.scene).use_entity_at(&canals.world, canals.boat, player.feet);
        }
        match canals.tick() {
            Some(Ride::Left { feet, .. }) => player = Player::new(feet + Vec3::Z * 64.),
            Some(Ride::Seated { .. }) => {}
            None => {
                let input = Input {
                    forward,
                    yaw: yaw.to_radians(),
                    ..Default::default()
                };
                player.step(input, &canals.physics, TICK);
            }
        }
        canals.make_copies();
        if let Some(label) = step.and_then(|step| step["label"].as_str()) {
            let ride = canals.scene.vehicles.report(&canals.physics);
            println!("{tick} {label}: feet {:.1}, {ride:?}", player.feet);
            marks.insert(label, (ride, player.feet));
        }
    }
    let ride = |label: &str| marks[label].0.clone();
    assert!(ride("at-the-boat").is_none() && ride("out").is_none());
    assert!(ride("seated").unwrap().drives);
    let (fast, braked) = (ride("fast").unwrap(), ride("braked").unwrap());
    assert!((570. ..=640.).contains(&fast.speed));
    let at = |ride: &Report| Vec3::from_array(ride.origin);
    assert!(at(&fast).distance(at(&ride("seated").unwrap())) >= 1000.);
    assert!(braked.speed.abs() < 176., "{braked:?}");
    let off = (marks["out"].1 - at(&braked)).truncate().length();
    assert!(off <= 250., "{off}");
}
